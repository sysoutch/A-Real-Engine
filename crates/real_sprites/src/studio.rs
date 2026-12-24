//! Photographs models as recipes say.

use std::collections::{HashMap, HashSet, VecDeque};

use image::{Rgba, RgbaImage};
use real_animation::{find_clip, AnimationPlayer, Playback, SpriteClip};
use real_engine::prelude::*;
use real_engine::render::Renderer;
use real_scene::{spawn_one, SceneEntity};

use crate::cutout::{cut_out, normals};
use crate::recipe::Shot;
use crate::shrink::{bleed, Area, Sheet};
use crate::{fingerprint, pixels, Looks, Show, SpriteRecipe};

/// Phones and older computers cannot show larger images.
const LARGEST: u32 = 4096;
/// Paler than this counts as nothing, from 0 to 255.
const FAINT: u8 = 24;
/// Photographs have this many times the pixels of what is made from them.
const FINER: f32 = 2.0;
/// Pixel art comes out better from more.
const FINER_FOR_PIXELS: f32 = 6.0;
const MODEL: &str = "model";
/// Where nothing is, a normal map looks straight at the viewer.
const FLAT: [u8; 3] = [128, 128, 255];

/// Makes pictures. It keeps the graphics card and the last model, so the next
/// ones are made faster.
pub struct Studio {
    renderer: Renderer,
    model: Option<(u64, Subject)>,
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
    /// How tall the model was made, in meters.
    pub own_height: f32,
    /// What a `SpriteAnimation` plays. Empty for a single picture.
    pub clips: Vec<SpriteClip>,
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
            // The direction needs no transparency.
            let normals = image::DynamicImage::ImageRgba8(look.normals.clone()).to_rgb8();
            let normals = image::DynamicImage::ImageRgb8(normals);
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

/// The model in a world of its own.
struct Subject {
    app: App,
    root: Entity,
    camera: Entity,
    sun: Entity,
    /// The animation it stands in.
    standing: String,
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
}

struct Photo {
    colors: RgbaImage,
    normals: RgbaImage,
}

impl Studio {
    /// Fails if there is no graphics card.
    pub fn open() -> Result<Self, String> {
        let renderer = pollster::block_on(Renderer::headless(false))
            .map_err(|error| format!("The graphics card cannot be used: {error}"))?;
        Ok(Self {
            renderer,
            model: None,
        })
    }

    /// `model` is the content of the model's file. `progress` hears how many
    /// of the photographs are done, and ends the work by returning false. There
    /// are no pictures then.
    pub fn make(
        &mut self,
        recipe: &SpriteRecipe,
        model: &[u8],
        progress: &mut dyn FnMut(u32, u32) -> bool,
    ) -> Result<Option<Pictures>, String> {
        recipe.check()?;
        let known = fingerprint(&[model]);
        if self.model.as_ref().is_none_or(|(id, _)| *id != known) {
            self.model = None;
            self.model = Some((known, Subject::new(model)?));
        }
        let Self { renderer, model } = self;
        let (_, subject) = model.as_mut().expect("it was just set");
        let own_height = subject.place(recipe)?;
        let shots = recipe.shots();
        let frame = subject.frame(recipe, &shots)?;
        let count = shots.len() as u32;
        if !progress(0, count) {
            return Ok(None);
        }
        let mut photos = Vec::new();
        for (index, shot) in shots.iter().enumerate() {
            subject.pose(recipe, shot)?;
            photos.push(subject.photograph(renderer, recipe, &frame)?);
            if !progress(index as u32 + 1, count) {
                return Ok(None);
            }
        }
        let length = |name: &str| subject.length(name).unwrap_or(0.0);
        let mut pictures = develop(recipe, &frame, photos, recipe.clips(length))?;
        pictures.own_height = own_height;
        Ok(Some(pictures))
    }
}

impl Subject {
    fn new(bytes: &[u8]) -> Result<Self, String> {
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        app.add_plugin(real_runtime::plugin);
        let world = &mut app.world;
        real_runtime::add_model(world, MODEL, bytes)?;
        let description = SceneEntity {
            prefab: Some(MODEL.into()),
            ..Default::default()
        };
        let root = spawn_one(world, &description).map_err(|error| error.to_string())?;
        let standing = world.get::<AnimationPlayer>(root);
        let standing = standing.map_or(String::new(), |player| player.clip.clone());
        let sun = DirectionalLight {
            shadows: false,
            ..Default::default()
        };
        let sun = world.spawn((sun, Transform::default())).id();
        let camera = (Camera::orthographic(1.0), Transform::default());
        let camera = world.spawn(camera).id();
        world.resource_mut::<Environment>().fog_density = 0.0;
        let mut quality = world.resource_mut::<Quality>();
        quality.level = QualityLevel::Ultra;
        // The parts of a character stay crisp.
        quality.set_part(QualityPart::SoftEdges, Some(Detail::Off));
        app.update_transforms();
        Ok(Self {
            app,
            root,
            camera,
            sun,
            standing,
        })
    }

    fn length(&self, animation: &str) -> Option<f32> {
        let clips = self.app.world.resource::<Assets<AnimationClip>>();
        let clip = clips.get(find_clip(clips, MODEL, animation)?)?;
        Some(clip.duration)
    }

    /// Gives the model its size, and the camera and the light their direction.
    /// Returns how tall it was before.
    fn place(&mut self, recipe: &SpriteRecipe) -> Result<f32, String> {
        self.turn(0.0, 1.0);
        self.animate("", 0.0, false);
        let (low, high) = self.extent(Quat::IDENTITY);
        let own = high.y - low.y;
        if own.is_nan() || own <= 0.0 {
            // A flat thing on the ground has a size, but no height.
            let wide = (high - low).max_element();
            if !wide.is_finite() || wide <= 0.0 {
                return Err("The model has nothing to show.".into());
            }
        }
        let scale = match recipe.height {
            height if height > 0.0 && own > 1e-5 => height / own,
            _ => 1.0,
        };
        self.turn(recipe.turn, scale);
        let look = seen_from(recipe);
        let world = &mut self.app.world;
        world.get_mut::<Transform>(self.camera).unwrap().rotation = look;
        // From the upper left, a little from the front.
        let light = look * Vec3::new(-1.2, 1.8, 2.2);
        let place = Transform::from_translation(light).looking_at(Vec3::ZERO, look * Vec3::Y);
        *world.get_mut::<Transform>(self.sun).unwrap() = place;
        Ok(own.max(0.0))
    }

    fn turn(&mut self, degrees: f32, scale: f32) {
        let mut place = self.app.world.get_mut::<Transform>(self.root).unwrap();
        place.rotation = Quat::from_rotation_y(degrees.to_radians());
        place.scale = Vec3::splat(scale);
    }

    /// Shows a moment of an animation, or how the model stands without a name.
    fn animate(&mut self, name: &str, part: f32, looping: bool) {
        let name = match name {
            "" => self.standing.clone(),
            name => name.to_string(),
        };
        let length = self.length(&name);
        let world = &mut self.app.world;
        if let Some(mut player) = world.get_mut::<AnimationPlayer>(self.root) {
            *player = AnimationPlayer {
                clip: name,
                model: MODEL.into(),
                fade: 0.0,
                looping,
                ..Default::default()
            };
            if let Some(mut playback) = world.get_mut::<Playback>(self.root) {
                playback.show_moment(part * length.unwrap_or(0.0));
            }
            real_animation::preview(world, Some(0.0));
        }
        self.app.update_transforms();
    }

    fn pose(&mut self, recipe: &SpriteRecipe, shot: &Shot) -> Result<(), String> {
        let take = shot.take.map(|index| match &recipe.show {
            Show::Animations(takes) => &takes[index],
            _ => unreachable!("only animations have takes"),
        });
        match take {
            Some(take) => {
                if self.length(&take.animation).is_none() {
                    return Err(format!(
                        "The model has no animation called {}.",
                        take.animation
                    ));
                }
                self.animate(&take.animation, shot.at, take.looping);
            }
            None => {
                let scale = self.app.world.get::<Transform>(self.root).unwrap().scale.x;
                self.turn(recipe.turn + shot.at * 360.0, scale);
                self.animate("", 0.0, false);
            }
        }
        Ok(())
    }

    /// The box around everything that is shown, as seen by a camera that is
    /// turned like this.
    fn extent(&mut self, seen: Quat) -> Extent {
        let world = &mut self.app.world;
        // The bones of a mesh are found by their names, as when it is drawn.
        let mut bones: HashMap<String, Mat4> = HashMap::new();
        let mut open = VecDeque::from([self.root]);
        let mut below = vec![self.root];
        while let Some(next) = open.pop_front() {
            for child in world.get::<Children>(next).into_iter().flatten() {
                let place = world.get::<GlobalTransform>(*child);
                if let (Some(name), Some(place)) = (world.get::<Name>(*child), place) {
                    let name = name.as_str().to_string();
                    bones.entry(name).or_insert_with(|| place.0);
                }
                open.push_back(*child);
                below.push(*child);
            }
        }
        let back = Mat4::from_quat(seen.inverse());
        let meshes = world.resource::<Assets<Mesh>>();
        let mut extent = NOTHING;
        let mut include = |point: Vec3| extent = both(extent, (point, point));
        for entity in below {
            let shown = world.get::<MeshRenderer>(entity);
            let (Some(shown), Some(place)) = (shown, world.get::<GlobalTransform>(entity)) else {
                continue;
            };
            let Some(mesh) = meshes.get(shown.mesh) else {
                continue;
            };
            let place = back * place.0;
            let Some(skin) = &mesh.skin else {
                for vertex in &mesh.vertices {
                    include(place.transform_point3(vertex.position.into()));
                }
                continue;
            };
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

    /// Chooses what the camera sees, so that everything fits into each picture
    /// and nobody jumps around when the pictures follow each other.
    fn frame(&mut self, recipe: &SpriteRecipe, shots: &[Shot]) -> Result<Frame, String> {
        let seen = seen_from(recipe);
        let mut all = NOTHING;
        for shot in shots {
            self.pose(recipe, shot)?;
            all = both(all, self.extent(seen));
        }
        let (mut low, high) = all;
        // Cut from how it stands, or a raised arm would raise the cut.
        if recipe.cut > 0.0 {
            self.pose(recipe, &shots[0])?;
            let (bottom, top) = self.extent(seen);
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
        let moves = !matches!(recipe.show, Show::Still);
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
        })
    }

    fn photograph(
        &mut self,
        renderer: &mut Renderer,
        recipe: &SpriteRecipe,
        frame: &Frame,
    ) -> Result<Photo, String> {
        let meters = Vec2::new(frame.size.0 as f32, frame.size.1 as f32) / frame.grid;
        // Even, because normal maps have half of the size.
        let side = |meters: f32| {
            let pixels = (meters * frame.sharpness - 0.01).ceil() as u32;
            pixels.next_multiple_of(2).clamp(2, LARGEST)
        };
        let size = (side(meters.x), side(meters.y));
        let height = size.1 as f32 / frame.sharpness;
        let seen = seen_from(recipe);
        // The lower edges of the photograph and of the picture are the same.
        let center = Vec3::new(frame.foot.x, frame.foot.y + height * 0.5, 0.0);
        let world = &mut self.app.world;
        let place = Transform::from_translation(seen * center).with_rotation(seen);
        *world.get_mut::<Transform>(self.camera).unwrap() = place;
        *world.get_mut::<Camera>(self.camera).unwrap() = Camera::orthographic(height);
        self.app.update_transforms();
        let world = &mut self.app.world;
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
        Ok(Photo { colors, normals })
    }
}

fn seen_from(recipe: &SpriteRecipe) -> Quat {
    Quat::from_rotation_x(-recipe.tilt.to_radians())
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
) -> Result<Pictures, String> {
    let step = frame.sharpness / frame.grid;
    let (mut left, mut right, mut top) = (frame.size.0, 0, 0);
    let moves = !matches!(recipe.show, Show::Still);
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
        return Err("Nothing can be seen of the model from here.".into());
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
    let fine = sharp(recipe.pixels_per_meter);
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
    if widest.0 > LARGEST || down * widest.1 > LARGEST {
        return Err(format!(
            "The pictures do not fit into an image of {LARGEST} pixels. Choose fewer pictures, \
             fewer pixels per meter, or a smaller height."
        ));
    }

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
                .map(|(_, bumps)| directions(bumps, true))
                .collect(),
        ),
    });
    let pixel_art = (recipe.looks != Looks::Smooth).then(|| {
        let small = |sheet: &Sheet| sheet.shrink(whole(sheet), coarse);
        let colors: Vec<Sheet> = shrunk.iter().map(|(colors, _)| small(colors)).collect();
        // What is cut off goes on below, so there is no line.
        let lines = [true, true, true, recipe.cut <= 0.0];
        let colors = pixels::draw(&colors, &recipe.pixel_art, lines);
        let bumps = shrunk
            .iter()
            .map(|(_, bumps)| directions(&small(bumps), false));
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
        own_height: 0.0,
        clips,
    })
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
