//! Small pictures of models, prefabs, materials and images, for the assets.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::time::SystemTime;

use egui::{ColorImage, Context, TextureHandle, TextureId};
use real_engine::prelude::*;
use real_engine::render::{Eye, Overlay, Renderer};
use real_runtime::{AssetKind, MaterialFile, ThemeFile};
use real_scene::RawValue;

use crate::document::{Document, Node};
use crate::live::Live;
use crate::overlay::{Bounds, Picker};
use crate::theme::INPUT;
use crate::workspace::Workspace;

/// Pixels from side to side.
pub const SIZE: u32 = 224;
/// Pictures of interface parts, which are wider than high.
pub const PART: (u32, u32) = (448, 280);
const FOV: f32 = 0.5;
/// How often a picture is made. Making one takes a few milliseconds.
const EVERY: u32 = 2;

/// What a picture was made from. Another one makes it out of date.
#[derive(Clone)]
enum Source {
    File(Option<crate::workspace::Stamp>),
    Material(Arc<MaterialFile>),
    /// An interface part, in this theme.
    Theme(Box<ThemeFile>),
    /// A level made of tiles that is open here.
    Level(Arc<real_tiles::TileMap>),
}

/// What there should be a picture of.
enum Wanted {
    Asset(AssetKind, String),
    Part(&'static str),
    /// A few parts in one of the ready-made themes.
    Theme(&'static str),
}

impl Source {
    fn is(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::File(a), Self::File(b)) => a == b,
            (Self::Material(a), Self::Material(b)) => Arc::ptr_eq(a, b),
            (Self::Theme(a), Self::Theme(b)) => a == b,
            (Self::Level(a), Self::Level(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

struct Thumb {
    source: Source,
    /// `None` if there is nothing to see.
    texture: Option<TextureId>,
}

#[derive(Default)]
pub struct Thumbs {
    done: HashMap<String, Thumb>,
    /// Pictures of image files are made without the renderer.
    images: HashMap<String, (Option<u64>, TextureHandle)>,
    /// What was on screen without a picture in the last frame.
    wanted: Vec<Wanted>,
    /// A small world of its own, with the project's assets.
    world: Option<Live>,
    picker: Picker,
    frame: u32,
}

impl Thumbs {
    /// The renderer that made the pictures is gone, and they went with it.
    pub fn forget(&mut self) {
        self.done.clear();
    }

    /// Makes the pictures of these files again, and shows the old ones until
    /// then.
    pub fn outdated(&mut self, names: &[String]) {
        for name in names {
            if let Some(thumb) = self.done.get_mut(name) {
                thumb.source = Source::File(None);
            }
        }
    }
}

/// A picture that the renderer has to make.
/// On the ball that shows a material.
const MOST_REPEATS: Vec2 = Vec2::new(4.0, 2.0);

pub struct Job {
    name: String,
    source: Source,
    /// The picture it takes the place of.
    pub before: Option<TextureId>,
}

impl Workspace {
    fn thumb_source(&self, kind: AssetKind, name: &str) -> Source {
        match (kind, self.document.materials.get(name)) {
            (AssetKind::Material, Some(file)) => {
                // What repeats very often on a floor would only be noise on a small ball.
                let mut file = file.clone();
                if file.repeat.max_element() > MOST_REPEATS.x {
                    std::sync::Arc::make_mut(&mut file).repeat = MOST_REPEATS;
                }
                Source::Material(file)
            }
            _ if kind == AssetKind::Tilemap && self.document.levels.maps.contains_key(name) => {
                Source::Level(self.document.levels.maps[name].clone())
            }
            _ => Source::File(self.stamps.get(name).copied()),
        }
    }

    /// The picture of an asset, or `None` as long as there is none.
    pub fn thumb(&mut self, context: &Context, kind: AssetKind, name: &str) -> Option<TextureId> {
        match kind {
            AssetKind::Image => return self.image_thumb(context, name),
            AssetKind::Sprite => {
                // Its first picture, or the model as long as there is none.
                let prefab = crate::sprites::prefab_of(name);
                if self.stamps.contains_key(&prefab) {
                    return self.thumb(context, AssetKind::Prefab, &prefab);
                }
                let model = self.model_of_sprite(name)?;
                return self.thumb(context, AssetKind::of(&model)?, &model);
            }
            AssetKind::Texture => {
                let material = crate::textures::material_of(name);
                return self.thumb(context, AssetKind::Material, &material);
            }
            AssetKind::Tileset => {
                let image = self.document.levels.sets.get(name)?.image.clone();
                return self.image_thumb(context, &image);
            }
            AssetKind::Model
            | AssetKind::Prefab
            | AssetKind::Material
            | AssetKind::Geometry
            | AssetKind::Terrain
            | AssetKind::Tilemap => {}
            _ => return None,
        }
        let source = self.thumb_source(kind, name);
        let known = self.thumbs.done.get(name);
        if !known.is_some_and(|known| known.source.is(&source)) {
            self.thumbs.wanted.push(Wanted::Asset(kind, name.into()));
        }
        // An old picture is better than none while the new one is made.
        self.thumbs.done.get(name).and_then(|known| known.texture)
    }

    fn image_thumb(&mut self, context: &Context, name: &str) -> Option<TextureId> {
        let images = self.live.app.world.resource::<Assets<Image>>();
        let handle = images.find(name)?;
        let version = images.version(handle);
        if let Some((known, texture)) = self.thumbs.images.get(name) {
            if *known == version {
                return Some(texture.id());
            }
        }
        let picture = shrink(images.get(handle)?);
        let options = egui::TextureOptions::LINEAR;
        let texture = context.load_texture(format!("thumb {name}"), picture, options);
        let id = texture.id();
        self.thumbs.images.insert(name.into(), (version, texture));
        Some(id)
    }

    /// Forgets the small world, because its assets are out of date.
    pub fn renew_thumbs(&mut self) {
        self.thumbs.world = None;
        self.nodes.preview.renew();
    }

    /// Makes the pictures of everything that can have a shader file again.
    pub fn forget_thumbs(&mut self) {
        for thumb in self.thumbs.done.values_mut() {
            // No file is that old, and an old picture stays until then.
            thumb.source = Source::File(Some((SystemTime::UNIX_EPOCH, 0)));
        }
    }

    /// Makes one of the pictures that are missing. `target` makes the texture.
    pub fn draw_thumb(
        &mut self,
        renderer: &mut Renderer,
        target: fn(&Renderer, (u32, u32)) -> wgpu::TextureView,
    ) -> Option<(Job, wgpu::TextureView)> {
        self.thumbs.frame = self.thumbs.frame.wrapping_add(1);
        let wanted = std::mem::take(&mut self.thumbs.wanted);
        // A running game needs the time for itself.
        if self.play.is_some() || !self.thumbs.frame.is_multiple_of(EVERY) {
            return None;
        }
        let (kind, name) = match wanted.into_iter().next()? {
            Wanted::Asset(kind, name) => (kind, name),
            Wanted::Part(name) => {
                let objects = real_runtime::find_part(name)?.objects.clone();
                let theme = self.project.settings.theme.clone();
                return self.draw_part(renderer, target, part_key(name), objects, theme);
            }
            Wanted::Theme(name) => {
                let theme = ThemeFile::ready_made(name)?;
                let objects = real_runtime::theme_sample(name);
                return self.draw_part(renderer, target, theme_key(name), objects, theme);
            }
        };
        let source = self.thumb_source(kind, &name);
        let before = self.thumbs.done.get(&name).and_then(|done| done.texture);
        let job = Job {
            name,
            source,
            before,
        };
        let mut node = Node::default();
        if kind == AssetKind::Material {
            // Blades and waves need a shape that is made for them.
            let file = self.document.materials.get(&job.name);
            let mesh = match file.map(|file| file.surface) {
                Some(Surface::Grass) => "grass patch",
                Some(Surface::Water) => "water plane",
                _ => "sphere",
            };
            let mesh = format!("(mesh: {mesh:?}, material: {:?})", job.name);
            node.components.insert(
                "MeshRenderer".into(),
                RawValue::from_ron(&mesh).ok()?.to_owned(),
            );
        } else if kind == AssetKind::Geometry {
            let nodes = format!("(file: {:?})", job.name);
            let nodes = RawValue::from_ron(&nodes).ok()?.to_owned();
            node.components.insert("GeometryNodes".into(), nodes);
        } else if kind == AssetKind::Terrain {
            let ground = format!("(ground: {:?})", job.name);
            let ground = RawValue::from_ron(&ground).ok()?.to_owned();
            node.components.insert("Terrain".into(), ground);
        } else if kind == AssetKind::Tilemap {
            let level = format!("(map: {:?})", job.name);
            let level = RawValue::from_ron(&level).ok()?.to_owned();
            node.components.insert("Tilemap".into(), level);
        } else {
            node.prefab = Some(job.name.clone());
        }
        let mut document = Document::default();
        if kind == AssetKind::Terrain {
            // Whole landscapes are looked at from far away.
            document.environment = Arc::new(Environment {
                fog_density: 0.0,
                ..Default::default()
            });
        }
        if kind == AssetKind::Tilemap {
            document.levels = self.document.levels.clone();
        }
        document.materials = match kind {
            // The others do not change this picture.
            AssetKind::Material => {
                let file = self.document.materials.get(&job.name);
                file.map(|file| BTreeMap::from([(job.name.clone(), file.clone())]))
                    .unwrap_or_default()
            }
            _ => self.document.materials.clone(),
        };
        let view = target(renderer, (SIZE, SIZE));
        if !self.draw_alone(renderer, &view, (SIZE, SIZE), document, node) {
            // Only sounds or scripts. Its icon has to do.
            job.finish(self, None);
            return None;
        }
        Some((job, view))
    }

    /// Pictures one object in the light of a sun. `false` if there is nothing
    /// to see.
    pub fn draw_alone(
        &mut self,
        renderer: &mut Renderer,
        view: &wgpu::TextureView,
        size: (u32, u32),
        mut document: Document,
        node: Node,
    ) -> bool {
        let mut sun = Node::default();
        for (name, text) in [
            ("DirectionalLight", "()"),
            ("Transform", "(rotation: (-0.42, 0.34, 0.17, 0.82))"),
        ] {
            let text = RawValue::from_ron(text).expect("a sound text").to_owned();
            sun.components.insert(name.into(), text);
        }
        document.add(sun);
        let shown = document.add(node);
        if self.thumbs.world.is_none() {
            self.thumbs.world = Some(self.new_thumb_world());
        }
        let Some(world) = self.thumbs.world.as_mut() else {
            return false;
        };
        world.follow(&document);
        // Sprites with pictures in rows show one of them.
        real_animation::preview(&mut world.app.world, None);
        // Two times, because light in caves comes a little later.
        while real_terrain::refresh(&mut world.app.world, None) {}
        real_paths::refresh(&mut world.app.world);
        real_tiles::refresh(&mut world.app.world);
        world.app.update_transforms();
        let entity = world.entity(shown);
        let bounds = entity.and_then(|entity| self.thumbs.picker.whole(&world.app.world, entity));
        let Some(bounds) = bounds else {
            return false;
        };
        let (camera, transform) = look_at(&bounds);
        let eye = Eye {
            camera,
            transform,
            lines: &[],
            overlay: &[],
            surroundings: false,
            layers: Layers::FIRST,
        };
        renderer.render_eye(&mut world.app.world, view, size, &eye);
        true
    }

    /// How large a prefab or a model is, if there is anything to see of it.
    pub fn size_of(&mut self, name: &str) -> Option<Vec3> {
        let mut document = Document::default();
        document.materials = self.document.materials.clone();
        let shown = document.add(Node {
            prefab: Some(name.into()),
            ..Default::default()
        });
        if self.thumbs.world.is_none() {
            self.thumbs.world = Some(self.new_thumb_world());
        }
        let world = self.thumbs.world.as_mut()?;
        world.follow(&document);
        real_paths::refresh(&mut world.app.world);
        world.app.update_transforms();
        let entity = world.entity(shown)?;
        let bounds = self.thumbs.picker.whole(&world.app.world, entity)?;
        Some(bounds.max - bounds.min)
    }

    /// The picture of a ready-made interface part in the project's theme.
    pub fn part_thumb(&mut self, name: &'static str) -> Option<TextureId> {
        let source = Source::Theme(Box::new(self.project.settings.theme.clone()));
        self.interface_thumb(part_key(name), source, Wanted::Part(name))
    }

    /// The picture of a ready-made theme.
    pub fn theme_thumb(&mut self, name: &'static str) -> Option<TextureId> {
        let source = Source::Theme(Box::new(ThemeFile::ready_made(name)?));
        self.interface_thumb(theme_key(name), source, Wanted::Theme(name))
    }

    fn interface_thumb(
        &mut self,
        key: String,
        source: Source,
        wanted: Wanted,
    ) -> Option<TextureId> {
        let known = self.thumbs.done.get(&key);
        if !known.is_some_and(|known| known.source.is(&source)) {
            self.thumbs.wanted.push(wanted);
        }
        known.and_then(|known| known.texture)
    }

    fn draw_part(
        &mut self,
        renderer: &mut Renderer,
        target: fn(&Renderer, (u32, u32)) -> wgpu::TextureView,
        name: String,
        objects: Vec<real_scene::SceneEntity>,
        theme: ThemeFile,
    ) -> Option<(Job, wgpu::TextureView)> {
        let before = self.thumbs.done.get(&name).and_then(|done| done.texture);
        let mut document = Document::default();
        let scene = real_scene::Scene {
            version: real_scene::VERSION,
            environment: None,
            entities: objects,
        };
        let shown = *document.insert(&scene, None).first()?;
        // On the ground it is made for. Windows lie on something darker.
        let ground = theme.surface;
        let camera = format!(
            "(sky: false, clear: Some(({:?}, {:?}, {:?}, 1.0)))",
            ground.x, ground.y, ground.z
        );
        let mut eye = Node::default();
        eye.components.insert(
            "Camera".into(),
            RawValue::from_ron(&camera).ok()?.to_owned(),
        );
        document.add(eye);
        if self.thumbs.world.is_none() {
            self.thumbs.world = Some(self.new_thumb_world());
        }
        let live = self.thumbs.world.as_mut()?;
        real_runtime::use_theme(&mut live.app.world, &theme);
        live.follow(&document);
        live.app.update_transforms();
        let entity = live.entity(shown)?;
        let world = &mut live.app.world;
        // First as large as it is, to see how much it has to shrink.
        let picture = Vec2::new(PART.0 as f32, PART.1 as f32);
        let units = real_ui::UNITS;
        let mut lay_out = |scale: f32| {
            let wide = units * picture.x / picture.y;
            let mut state = world.resource_mut::<WindowState>();
            state.width = (wide * scale).round() as u32;
            state.height = (units * scale).round() as u32;
            state.scale_factor = 1.0;
            real_ui::arrange(world);
            world.resource::<real_ui::UiState>().area(entity)
        };
        let whole = lay_out(1.0)?.size;
        let room = picture * Vec2::new(0.86, 0.8);
        let scale = (room / whole.max(Vec2::ONE)).min_element();
        let scale = scale.clamp(picture.y / units, 1.25);
        let area = lay_out(scale)?;
        let away = (picture * 0.5 - (area.min + area.size * 0.5)).round();
        for quad in &mut world.resource_mut::<Overlay>().0 {
            quad.min += away;
            quad.clip += Vec4::new(away.x, away.y, away.x, away.y);
        }
        let view = target(renderer, PART);
        renderer.render(world, &view, PART);
        // The other pictures have no interface in front of them.
        world.resource_mut::<Overlay>().0.clear();
        let source = Source::Theme(Box::new(theme));
        let job = Job {
            name,
            source,
            before,
        };
        Some((job, view))
    }

    pub fn new_thumb_world(&self) -> Live {
        let mut world = self.live_for(&Document::default());
        let mut environment = world.app.world.resource_mut::<Environment>();
        environment.ambient = 1.1;
        world
    }
}

fn part_key(name: &str) -> String {
    format!("part {name}")
}

fn theme_key(name: &str) -> String {
    format!("theme {name}")
}

impl Job {
    /// The picture is there. Without a texture, there is nothing to show.
    pub fn finish(self, workspace: &mut Workspace, texture: Option<TextureId>) {
        let thumb = Thumb {
            source: self.source,
            texture,
        };
        workspace.thumbs.done.insert(self.name, thumb);
    }
}

fn look_at(bounds: &Bounds) -> (Camera, Mat4) {
    let size = bounds.max - bounds.min;
    // A flat picture is looked at from the front.
    let flat = size.z < 0.01 * size.max_element();
    let (yaw, pitch) = if flat { (0.0, 0.0) } else { (0.6, -0.42) };
    let rotation = Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0);
    let middle = (bounds.min + bounds.max) * 0.5;
    // As near as the corners allow.
    let mut distance = 0.01_f32;
    for corner in bounds.corners(Mat4::IDENTITY) {
        let corner = rotation.inverse() * (corner - middle);
        let side = corner.x.abs().max(corner.y.abs());
        distance = distance.max(corner.z + side / (FOV * 0.5).tan());
    }
    distance *= 1.06;
    let position = middle + rotation * Vec3::Z * distance;
    let [red, green, blue, _] = INPUT.to_array().map(|part| part as f32 / 255.0);
    let camera = Camera {
        projection: Projection::Perspective {
            fov_y: FOV,
            near: distance * 0.01,
            far: distance * 10.0,
        },
        clear: Some(srgb(red, green, blue)),
        sky: false,
        ..Camera::perspective()
    };
    (camera, Mat4::from_rotation_translation(rotation, position))
}

/// A copy that is no larger than a picture here, in the shape of the image.
fn shrink(image: &Image) -> ColorImage {
    let most = image.width.max(image.height).max(1);
    let part = (SIZE as f32 / most as f32).min(1.0);
    let length = |side: u32| ((side as f32 * part).round() as u32).max(1);
    let (width, height) = (length(image.width), length(image.height));
    let mut small = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            // The middle of the pixels it stands for.
            let from =
                |at: u32, all: u32, new: u32| ((at as f32 + 0.5) * all as f32 / new as f32) as u32;
            let x = from(x, image.width, width).min(image.width.saturating_sub(1));
            let y = from(y, image.height, height).min(image.height.saturating_sub(1));
            let start = ((y * image.width + x) * 4) as usize;
            match image.rgba.get(start..start + 4) {
                Some(pixel) => small.extend_from_slice(pixel),
                None => small.extend_from_slice(&[0; 4]),
            }
        }
    }
    ColorImage::from_rgba_unmultiplied([width as usize, height as usize], &small)
}
