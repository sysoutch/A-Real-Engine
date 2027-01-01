//! Photographs objects as recipes say.

use std::collections::{HashMap, HashSet, VecDeque};

use image::{Rgba, RgbaImage};
use real_animation::{find_clip, AnimationPlayer, Playback, SpriteClip};
use real_engine::glam::Vec3Swizzles;
use real_engine::prelude::*;
use real_engine::render::Renderer;
use real_scene::{spawn_one, SceneEntity};

use crate::cutout::{cut_out, depth, normals};
use crate::recipe::Shot;
use crate::shrink::{bleed, Area, Sheet};
use crate::source::{AHEAD, AHEAD_TAKES, WAITING, WAITING_TAKES};
use crate::{pixels, Color, Looks, Show, Source, SpriteRecipe};

/// Phones and older computers cannot show larger images.
const LARGEST: u32 = 4096;
/// Paler than this counts as nothing, from 0 to 255.
const FAINT: u8 = 24;
/// Photographs have this many times the pixels of what is made from them.
const FINER: f32 = 2.0;
/// Pixel art comes out better from more.
const FINER_FOR_PIXELS: f32 = 6.0;
/// Where nothing is, a normal map looks straight at the viewer.
const FLAT: [u8; 3] = [128, 128, 255];

/// The camera is this many times as far away as a picture is large. What shines
/// is seen from where the camera is, so this has to be far, but ground and grass
/// show less from very far.
const AWAY: f32 = 8.0;

/// How fast things move for [`AHEAD`], in meters per second. The wheels of a
/// usual car turn once in that time.
const SPEED: f32 = 4.2;
/// Nothing is quite at the end of what depth can say.
const ROOM_IN_DEPTH: f32 = 1.06;
/// Pictures from all around are as wide and as high as a multiple of this, because
/// graphics cards keep images in blocks of so many pixels, in a quarter of the memory.
/// So no block has parts of two pictures.
const BLOCK: u32 = 4;
/// Seconds of one step of the game while something moves by itself.
const STEP: f32 = 1.0 / 60.0;

/// Makes pictures. It keeps the graphics card and the last object, so the next
/// ones are made faster.
pub struct Studio {
    renderer: Renderer,
    subject: Option<(u64, Subject)>,
}

/// What came out.
#[derive(Debug, Clone)]
pub struct Pictures {
    pub smooth: Option<Look>,
    pub pixel_art: Option<Look>,
    pub columns: u32,
    pub rows: u32,
    pub count: u32,
    /// How large one picture is in the game, in meters.
    pub size: Vec2,
    /// Where the object itself was, from the middle of a picture, in meters. For
    /// most this is between their feet.
    pub origin: Vec2,
    /// How tall the object was made, in meters.
    pub own_height: f32,
    /// What a `SpriteAnimation` plays. Empty for a single picture.
    pub clips: Vec<SpriteClip>,
    /// What chooses between views from all around, if there are some.
    pub views: Option<SpriteViews>,
}

#[derive(Debug, Clone)]
pub struct Look {
    pub colors: RgbaImage,
    /// Which way everything faces, for 2D lights.
    pub normals: RgbaImage,
}

impl Pictures {
    /// The files for the project. `stem` is what [`SpriteRecipe::images_of`]
    /// gives.
    pub fn files(&self, stem: &str) -> Result<Vec<(String, Vec<u8>)>, String> {
        let looks = [(&self.smooth, ""), (&self.pixel_art, "_pixel")];
        let mut files = Vec::new();
        for (look, more) in looks {
            let Some(look) = look else {
                continue;
            };
            files.push((format!("{stem}{more}.png"), png(&look.colors)?));
            // The direction needs no transparency, but depth is kept there.
            let normals = image::DynamicImage::ImageRgba8(look.normals.clone());
            let normals = match self.views {
                Some(_) => normals,
                None => image::DynamicImage::ImageRgb8(normals.to_rgb8()),
            };
            files.push((format!("{stem}{more}_normal.png"), encode(&normals)?));
        }
        Ok(files)
    }
}

fn png(picture: &RgbaImage) -> Result<Vec<u8>, String> {
    encode(&image::DynamicImage::ImageRgba8(picture.clone()))
}

fn encode(picture: &image::DynamicImage) -> Result<Vec<u8>, String> {
    use image::codecs::png::{CompressionType, FilterType, PngEncoder};
    let mut bytes = Vec::new();
    let encoder =
        PngEncoder::new_with_quality(&mut bytes, CompressionType::Default, FilterType::Adaptive);
    let written = picture.write_with_encoder(encoder);
    written.map_err(|error| error.to_string())?;
    Ok(bytes)
}

/// The object in a world of its own.
struct Subject {
    app: App,
    /// What is turned and made larger. The object on it keeps its own turn and
    /// size.
    stand: Entity,
    object: SceneEntity,
    camera: Entity,
    sun: Entity,
    /// What can play animations, with those it stands in.
    players: Vec<(Entity, AnimationPlayer)>,
    can_move: bool,
    /// The game went on for the last picture, so it has to begin again.
    moved: bool,
}

/// Corners of a box.
type Extent = (Vec3, Vec3);

const NOTHING: Extent = (Vec3::INFINITY, Vec3::NEG_INFINITY);

fn both(a: Extent, b: Extent) -> Extent {
    (a.0.min(b.0), a.1.max(b.1))
}

/// Where the camera stands, and how the pictures are divided.
struct Frame {
    /// Pixels of the pixel art, or of the smooth picture if there is no other.
    grid: f32,
    /// How many of these a picture has.
    size: (u32, u32),
    /// The middle of the lower edge.
    foot: Vec2,
    /// Pixels in one meter of a photograph.
    sharpness: f32,
    /// Between the nearest and the furthest of all pictures, in meters. The object is in
    /// the middle.
    deep: f32,
}

struct Photo {
    colors: RgbaImage,
    normals: RgbaImage,
    /// Only for views from all around.
    depth: Option<image::GrayImage>,
}

impl Studio {
    /// Whether the graphics card was taken away. Another studio has to be opened
    /// then.
    pub fn is_lost(&self) -> bool {
        self.renderer.is_lost()
    }

    /// Fails if there is no graphics card.
    pub fn open() -> Result<Self, String> {
        let renderer = pollster::block_on(Renderer::headless(false))
            .map_err(|error| format!("The graphics card cannot be used: {error}"))?;
        Ok(Self {
            renderer,
            subject: None,
        })
    }

    /// `source` is what the recipe names. `progress` hears how many
    /// of the photographs are done, and ends the work by returning false. There
    /// are no pictures then.
    pub fn make(
        &mut self,
        recipe: &SpriteRecipe,
        source: &Source,
        progress: &mut dyn FnMut(u32, u32) -> bool,
    ) -> Result<Option<Pictures>, String> {
        recipe.check()?;
        let colors = source.colors(recipe)?;
        let known = source.object();
        if self.subject.as_ref().is_none_or(|(id, _)| *id != known) {
            self.subject = None;
            self.subject = Some((known, Subject::new(source)?));
        }
        let Self { renderer, subject } = self;
        let (_, subject) = subject.as_mut().expect("it was just set");
        let own_height = subject.place(recipe)?;
        let shots = recipe.shots();
        let frame = subject.frame(recipe, &shots)?;
        let stands = recipe
            .views
            .is_some()
            .then(|| subject.stands(recipe, &shots));
        let stands = stands.transpose()?;
        let count = shots.len() as u32;
        if !progress(0, count) {
            return Ok(None);
        }
        let mut photos = Vec::new();
        for (index, shot) in shots.iter().enumerate() {
            subject.pose(recipe, shot)?;
            photos.push(subject.photograph(renderer, recipe, &frame, shot.tilt)?);
            if !progress(index as u32 + 1, count) {
                return Ok(None);
            }
        }
        let length = |name: &str| subject.length(name).unwrap_or(0.0);
        let clips = recipe.clips(length);
        let mut pictures = develop(recipe, &frame, photos, clips, colors.as_deref())?;
        pictures.own_height = own_height;
        if let (Some(views), Some((low, high))) = (&recipe.views, stands) {
            pictures.views = Some(SpriteViews {
                columns: pictures.columns,
                rows: pictures.rows,
                sides: views.sides,
                heights: views.heights,
                lowest: recipe.tilt,
                highest: views.highest.max(recipe.tilt),
                mirrored: views.mirrored,
                origin: pictures.origin,
                reach: low.abs().max(high.abs()).xz(),
                below: (-low.y).max(0.0),
                depth: frame.deep,
                ..Default::default()
            });
        }
        Ok(Some(pictures))
    }
}

impl Subject {
    fn new(source: &Source) -> Result<Self, String> {
        let mut app = source.world()?;
        let world = &mut app.world;
        let object = SceneEntity {
            prefab: Some(source.name.clone()),
            ..Default::default()
        };
        let stand = world.spawn(Transform::default()).id();
        let sun = DirectionalLight {
            shadows: false,
            ..Default::default()
        };
        let sun = world.spawn((sun, Transform::default())).id();
        let camera = (Camera::orthographic(1.0), Transform::default());
        let camera = world.spawn(camera).id();
        world.resource_mut::<Environment>().fog_density = 0.0;
        // Meshes with fewer triangles arrive at some moment from another thread. Pictures
        // from before and after that would not belong together.
        world.insert_resource(Culling {
            steps: false,
            ..Default::default()
        });
        let mut quality = world.resource_mut::<Quality>();
        quality.level = QualityLevel::Ultra;
        // The parts of a character stay crisp.
        quality.set_part(QualityPart::SoftEdges, Some(Detail::Off));
        let mut subject = Self {
            app,
            stand,
            object,
            camera,
            sun,
            players: Vec::new(),
            can_move: source.can_move(),
            moved: false,
        };
        subject.put_up()?;
        Ok(subject)
    }

    /// Puts the object on its stand, as new.
    fn put_up(&mut self) -> Result<(), String> {
        let world = &mut self.app.world;
        let old = world.get::<Children>(self.stand);
        let old: Vec<Entity> = old.into_iter().flatten().copied().collect();
        for old in old {
            world.despawn(old);
        }
        world.resource_mut::<Time>().elapsed = 0.0;
        let object = spawn_one(world, &self.object).map_err(|error| error.to_string())?;
        let mut entity = world.entity_mut(object);
        entity.insert(ChildOf(self.stand));
        // Its place in a scene says nothing here, but its turn and size do.
        let mut place = entity.get::<Transform>().copied().unwrap_or_default();
        place.translation = Vec3::ZERO;
        entity.insert(place);
        let mut open = vec![object];
        self.players.clear();
        while let Some(entity) = open.pop() {
            if let Some(player) = world.get::<AnimationPlayer>(entity) {
                let mut player = player.clone();
                if player.clip.is_empty() {
                    player.clip = standing(world, &player.model).unwrap_or_default();
                }
                self.players.push((entity, player));
            }
            open.extend(world.get::<Children>(entity).into_iter().flatten());
        }
        self.moved = false;
        self.refresh();
        Ok(())
    }

    /// Makes what other parts of the engine only make while a game runs.
    fn refresh(&mut self) {
        let world = &mut self.app.world;
        // Two times, because light in caves comes a little later.
        for _ in 0..2 {
            while real_terrain::refresh(world, None) {}
        }
        real_paths::refresh(world);
        real_tiles::refresh(world);
        real_animation::preview(world, None);
        self.app.update_transforms();
    }

    /// The animation with this name that a part of the object can play.
    fn clip(&self, player: &AnimationPlayer, name: &str) -> Option<Handle<AnimationClip>> {
        let clips = self.app.world.resource::<Assets<AnimationClip>>();
        match self.players.len() {
            1 => find_clip(clips, &player.model, name),
            _ => clips.find(&format!("{}#{name}", player.model)),
        }
    }

    fn length(&self, animation: &str) -> Option<f32> {
        let clips = self.app.world.resource::<Assets<AnimationClip>>();
        let mut players = self.players.iter();
        let clip = players.find_map(|(_, player)| self.clip(player, animation));
        match clip.and_then(|clip| clips.get(clip)) {
            Some(clip) => Some(clip.duration),
            None => self.moving(animation),
        }
    }

    /// How long something takes that is no animation of a model.
    fn moving(&self, name: &str) -> Option<f32> {
        let seconds = match name {
            AHEAD => AHEAD_TAKES,
            WAITING => WAITING_TAKES,
            _ => return None,
        };
        self.can_move.then_some(seconds)
    }

    /// Gives the object its size.
    /// Returns how tall it was before.
    fn place(&mut self, recipe: &SpriteRecipe) -> Result<f32, String> {
        if self.moved {
            self.put_up()?;
        }
        self.turn(0.0, 1.0);
        self.animate("", 0.0, false);
        let (low, high) = self.extent(Quat::IDENTITY);
        let own = high.y - low.y;
        if own.is_nan() || own <= 0.0 {
            // A flat thing on the ground has a size, but no height.
            let wide = (high - low).max_element();
            if !wide.is_finite() || wide <= 0.0 {
                return Err("There is nothing to see of it.".into());
            }
        }
        let scale = match recipe.height {
            height if height > 0.0 && own > 1e-5 => height / own,
            _ => 1.0,
        };
        self.turn(recipe.turn, scale);
        Ok(own.max(0.0))
    }

    /// Lets the light come from where it always does, as seen by the camera.
    fn shine(&mut self, look: Quat) {
        let world = &mut self.app.world;
        // From the upper left, a little from the front.
        let light = look * Vec3::new(-1.2, 1.8, 2.2);
        let place = Transform::from_translation(light).looking_at(Vec3::ZERO, look * Vec3::Y);
        *world.get_mut::<Transform>(self.sun).unwrap() = place;
    }

    fn turn(&mut self, degrees: f32, scale: f32) {
        let mut place = self.app.world.get_mut::<Transform>(self.stand).unwrap();
        place.rotation = Quat::from_rotation_y(degrees.to_radians());
        place.scale = Vec3::splat(scale);
    }

    /// Shows a moment of an animation, or how the object stands without a name.
    /// Parts without this animation go on standing.
    fn animate(&mut self, name: &str, part: f32, looping: bool) {
        let players = self.players.iter().map(|(entity, player)| {
            let clips = self.app.world.resource::<Assets<AnimationClip>>();
            let seconds = |clip: Option<Handle<AnimationClip>>| {
                let clip = clip.and_then(|clip| clips.get(clip));
                clip.map(|clip| clip.duration)
            };
            let own = match name {
                "" => None,
                name => seconds(self.clip(player, name)).map(|length| (name, part * length)),
            };
            let (clip, moment) = own.unwrap_or((&player.clip, 0.0));
            let shown = AnimationPlayer {
                clip: clip.into(),
                model: player.model.clone(),
                fade: 0.0,
                looping,
                ..Default::default()
            };
            (*entity, shown, moment)
        });
        let players: Vec<_> = players.collect();
        let world = &mut self.app.world;
        for (entity, shown, moment) in players {
            if let Some(mut player) = world.get_mut::<AnimationPlayer>(entity) {
                *player = shown;
            }
            if let Some(mut playback) = world.get_mut::<Playback>(entity) {
                playback.show_moment(moment);
            }
        }
        if !self.players.is_empty() {
            real_animation::preview(world, Some(0.0));
        }
        self.app.update_transforms();
    }

    /// Lets the game go on for the object, until `part` of what moves by itself
    /// is over. It begins anew each time, so the same moment always looks the
    /// same.
    fn go_on(&mut self, name: &str, seconds: f32, part: f32, looping: bool) -> Result<(), String> {
        let place = *self.app.world.get::<Transform>(self.stand).unwrap();
        self.put_up()?;
        self.moved = true;
        self.animate("", 0.0, false);
        let part = match name == WAITING && looping {
            // There and back again, so that the end meets the start.
            true => 0.5 - 0.5 * (part * std::f32::consts::TAU).cos(),
            false => part,
        };
        // Things made in this engine look to negative Z.
        let ahead = place.rotation * Vec3::NEG_Z;
        let steps = (seconds * part / STEP).round() as u32;
        // One more, to know where it was before.
        for step in 0..=steps {
            if name == AHEAD {
                let mut stand = self.app.world.get_mut::<Transform>(self.stand).unwrap();
                stand.translation = ahead * SPEED * STEP * step as f32;
            }
            self.app.tick(STEP);
        }
        *self.app.world.get_mut::<Transform>(self.stand).unwrap() = place;
        self.app.update_transforms();
        Ok(())
    }

    fn pose(&mut self, recipe: &SpriteRecipe, shot: &Shot) -> Result<(), String> {
        let take = shot.take.map(|index| match &recipe.show {
            Show::Animations(takes) => &takes[index],
            _ => unreachable!("only animations have takes"),
        });
        let scale = self.app.world.get::<Transform>(self.stand).unwrap().scale.x;
        self.turn(recipe.turn + shot.turn, scale);
        let Some(take) = take else {
            self.animate("", 0.0, false);
            return Ok(());
        };
        let name = &take.animation;
        let Some(seconds) = self.length(name) else {
            return Err(format!("The object has no animation called {name}."));
        };
        let mut players = self.players.iter();
        if players.any(|(_, player)| self.clip(player, name).is_some()) {
            if self.moved {
                self.put_up()?;
            }
            self.animate(name, shot.at, take.looping);
            Ok(())
        } else {
            self.go_on(name, seconds, shot.at, take.looping)
        }
    }

    /// The box around everything that is shown, as seen by a camera that is
    /// turned like this.
    fn extent(&mut self, seen: Quat) -> Extent {
        let world = &self.app.world;
        let mut open = vec![self.stand];
        let back = Mat4::from_quat(seen.inverse());
        let meshes = world.resource::<Assets<Mesh>>();
        let mut extent = NOTHING;
        let mut include = |point: Vec3| extent = both(extent, (point, point));
        while let Some(entity) = open.pop() {
            open.extend(world.get::<Children>(entity).into_iter().flatten());
            let Some(place) = world.get::<GlobalTransform>(entity) else {
                continue;
            };
            let place = back * place.0;
            if let Some(sprite) = world.get::<Sprite>(entity) {
                let half = sprite.size * 0.5;
                for corner in [half, -half, half.with_x(-half.x), half.with_y(-half.y)] {
                    include(place.transform_point3(corner.extend(0.0)));
                }
            }
            if let Some(tiles) = world.get::<TileBlock>(entity) {
                let (low, high) = (tiles.low.as_vec2(), tiles.high.as_vec2());
                for corner in [low, high, low.with_x(high.x), low.with_y(high.y)] {
                    include(place.transform_point3((corner * tiles.size).extend(0.0)));
                }
            }
            let shown = world.get::<MeshRenderer>(entity);
            let Some(mesh) = shown.and_then(|shown| meshes.get(shown.mesh)) else {
                continue;
            };
            let Some(skin) = &mesh.skin else {
                for vertex in &mesh.vertices {
                    include(place.transform_point3(vertex.position.into()));
                }
                continue;
            };
            let first = skin.bones.first().map_or("", |bone| &bone.name);
            let bones = bones_of(world, entity, first);
            let moved = skin.bones.iter().map(|bone| match bones.get(&bone.name) {
                Some(at) => back * *at * bone.bind,
                None => place,
            });
            let moved: Vec<Mat4> = moved.collect();
            for (vertex, held) in mesh.vertices.iter().zip(&skin.weights) {
                let all: f32 = held.weights.iter().map(|weight| *weight as f32).sum();
                let mut point = Vec3::ZERO;
                for (bone, weight) in held.bones.iter().zip(held.weights) {
                    if weight > 0 && (*bone as usize) < moved.len() {
                        let at = moved[*bone as usize].transform_point3(vertex.position.into());
                        point += at * (weight as f32 / all.max(1.0));
                    }
                }
                include(point);
            }
        }
        extent
    }

    /// The box around the object as it stands before it is turned, in all its poses.
    fn stands(&mut self, recipe: &SpriteRecipe, shots: &[Shot]) -> Result<Extent, String> {
        let mut all = NOTHING;
        for shot in shots {
            if shot.turn == 0.0 && shot.tilt == recipe.tilt {
                self.pose(recipe, shot)?;
                all = both(all, self.extent(Quat::IDENTITY));
            }
        }
        Ok(all)
    }

    /// Chooses what the camera sees, so that everything fits into each picture
    /// and nobody jumps around when the pictures follow each other.
    fn frame(&mut self, recipe: &SpriteRecipe, shots: &[Shot]) -> Result<Frame, String> {
        let mut all = NOTHING;
        for shot in shots {
            self.pose(recipe, shot)?;
            all = both(all, self.extent(seen_from(shot.tilt)));
        }
        let (mut low, high) = all;
        // Cut from how it stands, or a raised arm would raise the cut.
        if recipe.cut > 0.0 {
            self.pose(recipe, &shots[0])?;
            let (bottom, top) = self.extent(seen_from(shots[0].tilt));
            low.y = bottom.y + (top.y - bottom.y) * recipe.cut;
        }
        let pixel_art = recipe.pixel_art.pixels_per_meter as f32;
        let smooth = recipe.pixels_per_meter as f32;
        let (grid, sharpest) = match recipe.looks {
            Looks::Smooth => (smooth, smooth * FINER),
            Looks::PixelArt => (pixel_art, pixel_art * FINER_FOR_PIXELS),
            Looks::Both => {
                let sharpest = (smooth * FINER).max(pixel_art * FINER_FOR_PIXELS);
                (pixel_art, sharpest)
            }
        };
        // Moving things keep their middle, so that they turn and run on the
        // spot. Everything gets an empty edge, which keeps neighbors apart.
        let moves = recipe.moves();
        let (middle, across) = match moves {
            true => (0.0, low.x.abs().max(high.x.abs())),
            false => ((low.x + high.x) * 0.5, (high.x - low.x) * 0.5),
        };
        let whole = |meters: f32| (meters * grid - 0.01).ceil().max(1.0);
        let columns = match moves {
            true => whole(across) * 2.0 + 2.0,
            false => whole(across * 2.0) + 2.0,
        };
        let rows = whole(high.y - low.y) + 1.0;
        let largest = columns.max(rows) / grid;
        let most = LARGEST as f32;
        if largest * sharpest / FINER > most * 1.01 {
            return Err(format!(
                "A picture would be {:.0} pixels large, and {LARGEST} is the most. Choose fewer \
                 pixels per meter, or a smaller height.",
                largest * sharpest / FINER
            ));
        }
        Ok(Frame {
            grid,
            size: (columns as u32, rows as u32),
            foot: Vec2::new(middle, low.y),
            sharpness: sharpest.min(most / largest),
            deep: (low.z.abs().max(high.z.abs()) * 2.0 * ROOM_IN_DEPTH).max(0.01),
        })
    }

    fn photograph(
        &mut self,
        renderer: &mut Renderer,
        recipe: &SpriteRecipe,
        frame: &Frame,
        tilt: f32,
    ) -> Result<Photo, String> {
        let meters = Vec2::new(frame.size.0 as f32, frame.size.1 as f32) / frame.grid;
        // Even, because normal maps have half of the size.
        let side = |meters: f32| {
            let pixels = (meters * frame.sharpness - 0.01).ceil() as u32;
            pixels.next_multiple_of(2).clamp(2, LARGEST)
        };
        let size = (side(meters.x), side(meters.y));
        let height = size.1 as f32 / frame.sharpness;
        let seen = seen_from(tilt);
        self.shine(seen);
        // The lower edges of the photograph and of the picture are the same.
        let away = meters.max_element().max(0.1) * AWAY;
        let center = Vec3::new(frame.foot.x, frame.foot.y + height * 0.5, away);
        let world = &mut self.app.world;
        let place = Transform::from_translation(seen * center).with_rotation(seen);
        *world.get_mut::<Transform>(self.camera).unwrap() = place;
        *world.get_mut::<Camera>(self.camera).unwrap() = Camera::orthographic(height);
        self.app.update_transforms();
        let world = &mut self.app.world;
        // However far away, nothing is shown in its simple shape.
        for mut simple in world.query::<&mut LowPoly>().iter_mut(world) {
            simple.distance = 0.0;
        }
        let mut colors = match recipe.shade {
            shade if shade > 0.0 => cut_out(renderer, world, self.camera, size),
            _ => RgbaImage::new(size.0, size.1),
        };
        if recipe.shade < 1.0 {
            let plain = plain(renderer, world, self.camera, size);
            for (pixel, plain) in colors.pixels_mut().zip(plain.pixels()) {
                if recipe.shade <= 0.0 {
                    *pixel = *plain;
                    continue;
                }
                for part in 0..3 {
                    let (lit, plain) = (pixel.0[part] as f32, plain.0[part] as f32);
                    pixel.0[part] = (plain + (lit - plain) * recipe.shade).round() as u8;
                }
            }
        }
        if recipe.tint != Vec3::ONE {
            let tint = recipe.tint.to_array();
            for pixel in colors.pixels_mut() {
                for (part, tint) in pixel.0.iter_mut().zip(tint) {
                    *part = (*part as f32 * tint).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
        let normals = normals(renderer, world, self.camera, size);
        let depth = recipe
            .views
            .map(|_| depth(renderer, world, self.camera, size, frame.deep));
        Ok(Photo {
            colors,
            normals,
            depth,
        })
    }
}

/// Where the bones of a mesh are, by their names, as when it is drawn: they are
/// below its closest parent that has them.
fn bones_of(world: &World, mesh: Entity, first: &str) -> HashMap<String, Mat4> {
    let above = |entity: &Entity| world.get::<ChildOf>(*entity).map(ChildOf::parent);
    let mut bones: HashMap<String, Mat4> = HashMap::new();
    for parent in std::iter::successors(above(&mesh), above) {
        bones.clear();
        let mut open = VecDeque::from([parent]);
        while let Some(next) = open.pop_front() {
            for child in world.get::<Children>(next).into_iter().flatten() {
                let place = world.get::<GlobalTransform>(*child);
                if let (Some(name), Some(place)) = (world.get::<Name>(*child), place) {
                    let name = name.as_str().to_string();
                    bones.entry(name).or_insert_with(|| place.0);
                }
                open.push_back(*child);
            }
        }
        if bones.contains_key(first) {
            break;
        }
    }
    bones
}

/// How a model stands when nobody said it: idle, if it knows that.
fn standing(world: &World, model: &str) -> Option<String> {
    let clips = world.resource::<Assets<AnimationClip>>();
    let start = format!("{model}#");
    let names = clips.names().into_iter();
    let mut own = names.filter_map(|name| name.strip_prefix(&start));
    own.find(|name| name.to_lowercase().contains("idle"))
        .map(String::from)
}

/// How a camera is turned that looks from this far above, in degrees.
fn seen_from(tilt: f32) -> Quat {
    Quat::from_rotation_x(-tilt.to_radians())
}

/// The colors alone, without light.
fn plain(
    renderer: &mut Renderer,
    world: &mut World,
    camera: Entity,
    size: (u32, u32),
) -> RgbaImage {
    let mut parts = world.query::<&MeshRenderer>();
    let used: HashSet<_> = parts.iter(world).map(|part| part.material).collect();
    let mut all = world.resource_mut::<Assets<Material>>();
    let mut kept = Vec::new();
    for handle in used {
        if let Some(material) = all.get_mut(handle) {
            kept.push((handle, material.unlit));
            material.unlit = true;
        }
    }
    let picture = cut_out(renderer, world, camera, size);
    let mut all = world.resource_mut::<Assets<Material>>();
    for (handle, unlit) in kept {
        all.get_mut(handle).expect("it was there before").unlit = unlit;
    }
    picture
}

/// Finds how much of the pictures stays empty, and puts them together.
fn develop(
    recipe: &SpriteRecipe,
    frame: &Frame,
    photos: Vec<Photo>,
    clips: Vec<SpriteClip>,
    palette: Option<&[Color]>,
) -> Result<Pictures, String> {
    let step = frame.sharpness / frame.grid;
    let (mut left, mut right, mut top) = (frame.size.0, 0, 0);
    let moves = recipe.moves();
    for photo in &photos {
        let (width, height) = photo.colors.dimensions();
        // The picture lies in the middle of the photograph.
        let start = width as f32 * 0.5 - frame.size.0 as f32 * step * 0.5;
        for (x, y, pixel) in photo.colors.enumerate_pixels() {
            if pixel.0[3] > FAINT {
                let column = ((x as f32 + 0.5 - start) / step).max(0.0) as u32;
                (left, right) = (left.min(column), right.max(column));
                top = top.max(((height - y) as f32 / step - 0.01).ceil() as u32);
            }
        }
    }
    if left > right {
        return Err("Nothing can be seen of it from here.".into());
    }
    let last = frame.size.0 - 1;
    let right = right.min(last);
    let spare = match moves {
        true => [left.min(last - right); 2],
        false => [left, last - right],
    };
    // One empty column stays on each side, and one row above.
    let [spare_left, spare_right] = spare.map(|spare| spare.saturating_sub(1));
    let columns = frame.size.0 - spare_left - spare_right;
    let rows = (top + 1).min(frame.size.1);
    let size = Vec2::new(columns as f32, rows as f32) / frame.grid;
    let aside = (spare_left as f32 - spare_right as f32) * 0.5 / frame.grid;
    let middle = frame.foot + Vec2::new(aside, size.y * 0.5);

    let scale = frame.sharpness / frame.grid;
    let area = |photo: &RgbaImage, half: f32| {
        let middle = photo.width() as f32 * 0.5;
        let from = -(frame.size.0 as f32) * 0.5 + spare_left as f32;
        Area {
            left: middle + from * scale * half,
            top: photo.height() as f32 - rows as f32 * scale * half,
            right: middle + (from + columns as f32) * scale * half,
            bottom: photo.height() as f32,
        }
    };
    let count = photos.len() as u32;
    let sharp = |pixels: u32| {
        let side = |meters: f32| ((meters * pixels as f32).round() as u32).max(1);
        (side(size.x), side(size.y))
    };
    let fits = |(width, height): (u32, u32)| {
        width <= LARGEST && count.div_ceil((LARGEST / width).clamp(1, count)) * height <= LARGEST
    };
    let fine = sharp(recipe.pixels_per_meter);
    let in_blocks = (
        fine.0.next_multiple_of(BLOCK),
        fine.1.next_multiple_of(BLOCK),
    );
    let fine = match recipe.views.is_some() && fits(in_blocks) {
        true => in_blocks,
        false => fine,
    };
    let coarse = match recipe.looks {
        Looks::Smooth => fine,
        _ => (columns, rows),
    };
    let widest = match recipe.looks {
        Looks::PixelArt => coarse,
        _ => fine,
    };
    let across = (LARGEST / widest.0).clamp(1, count);
    let down = count.div_ceil(across);
    if !fits(widest) {
        return Err(format!(
            "The pictures do not fit into an image of {LARGEST} pixels. Choose fewer pictures, \
             fewer pixels per meter, or a smaller height."
        ));
    }

    let deep = photos.iter().map(|photo| {
        let depth = photo.depth.as_ref()?;
        let picture = RgbaImage::from_fn(depth.width(), depth.height(), |x, y| {
            let near = depth.get_pixel(x, y).0[0];
            Rgba([near, near, near, if near > 0 { 255 } else { 0 }])
        });
        let size = half(widest, recipe.looks);
        Some(Sheet::read(&picture).shrink(area(&picture, 0.5), size))
    });
    let deep: Vec<Option<Sheet>> = deep.collect();
    let shrunk: Vec<(Sheet, Sheet)> = photos
        .into_iter()
        .map(|photo| {
            let colors = Sheet::read(&photo.colors);
            // What is not there should not count for the direction of the rest.
            let (width, height) = photo.normals.dimensions();
            let whole = Area {
                left: 0.0,
                top: 0.0,
                right: photo.colors.width() as f32,
                bottom: photo.colors.height() as f32,
            };
            let solid = colors.shrink(whole, (width, height));
            let mut bumps = Sheet::read(&photo.normals);
            for (pixel, solid) in bumps.pixels.iter_mut().zip(&solid.pixels) {
                *pixel = pixel.map(|part| part * solid[3]);
            }
            let bumps = bumps.shrink(area(&photo.normals, 0.5), half(widest, recipe.looks));
            (colors.shrink(area(&photo.colors, 1.0), widest), bumps)
        })
        .collect();
    let put_together = |cells: Vec<RgbaImage>| {
        let (width, height) = cells[0].dimensions();
        let mut sheet = RgbaImage::new(width * across, height * down);
        for (index, cell) in cells.iter().enumerate() {
            let index = index as u32;
            let place = (index % across * width, index / across * height);
            image::imageops::replace(&mut sheet, cell, place.0 as i64, place.1 as i64);
        }
        sheet
    };
    let whole = |sheet: &Sheet| Area {
        left: 0.0,
        top: 0.0,
        right: sheet.width as f32,
        bottom: sheet.height as f32,
    };
    let smooth = (recipe.looks != Looks::PixelArt).then(|| Look {
        colors: put_together(
            shrunk
                .iter()
                .map(|(colors, _)| {
                    let mut cell = colors.picture();
                    bleed(&mut cell);
                    // The graphics card blends the top of a picture with what
                    // is above it, or with the bottom on the other side.
                    let last = cell.height() - 1;
                    for x in 0..cell.width() {
                        cell.get_pixel_mut(x, last).0[3] = 0;
                    }
                    cell
                })
                .collect(),
        ),
        normals: put_together(
            shrunk
                .iter()
                .zip(&deep)
                .map(|((_, bumps), deep)| {
                    let mut cell = directions(bumps, true);
                    if let Some(deep) = deep {
                        with_depth(&mut cell, deep);
                    }
                    cell
                })
                .collect(),
        ),
    });
    let pixel_art = (recipe.looks != Looks::Smooth).then(|| {
        let small = |sheet: &Sheet| sheet.shrink(whole(sheet), coarse);
        let colors: Vec<Sheet> = shrunk.iter().map(|(colors, _)| small(colors)).collect();
        // What is cut off goes on below, so there is no line.
        let lines = [true, true, true, recipe.cut <= 0.0];
        let colors = pixels::draw(&colors, &recipe.pixel_art, palette, lines);
        let bumps = shrunk.iter().zip(&deep).map(|((_, bumps), deep)| {
            let mut cell = directions(&small(bumps), false);
            if let Some(deep) = deep {
                with_depth(&mut cell, &small(deep));
            }
            cell
        });
        Look {
            colors: put_together(colors),
            normals: put_together(bumps.collect()),
        }
    });
    Ok(Pictures {
        smooth,
        pixel_art,
        columns: across,
        rows: down,
        count,
        size,
        origin: -middle,
        own_height: 0.0,
        clips,
        views: None,
    })
}

/// Puts the depth into the alpha of a normal map. 0 is where nothing is.
fn with_depth(directions: &mut RgbaImage, depth: &Sheet) {
    let mut depth = depth.picture();
    // As far as neighbors mix, or the edge would fall away.
    bleed(&mut depth);
    for (pixel, near) in directions.pixels_mut().zip(depth.pixels()) {
        pixel.0[3] = near.0[0];
    }
}

/// The size of a normal map. Pixel art needs one direction for each pixel.
fn half((width, height): (u32, u32), looks: Looks) -> (u32, u32) {
    match looks {
        Looks::PixelArt => (width, height),
        _ => ((width / 2).max(1), (height / 2).max(1)),
    }
}

/// `soft` is for pictures whose pixels are blended with their neighbors.
fn directions(bumps: &Sheet, soft: bool) -> RgbaImage {
    let mut picture = bumps.picture();
    if soft {
        bleed(&mut picture);
    }
    for pixel in picture.pixels_mut() {
        if pixel.0[..3] == [0; 3] {
            let [red, green, blue] = FLAT;
            *pixel = Rgba([red, green, blue, 255]);
        }
        pixel.0[3] = 255;
    }
    picture
}
