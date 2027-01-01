//! What scenes and scripts say about cameras that draw into images, and about layers.

use real_engine::prelude::*;
use real_scene::{Hint, Registry, CAMERA_IMAGE};
use serde::{Deserialize, Serialize};

/// A camera that draws into an image instead of onto the screen. Sprites, materials and
/// the interface show it under the name `camera:` and [`Self::name`].
#[derive(Component, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[require(Transform)]
#[serde(default)]
pub struct CameraPicture {
    pub name: String,
    /// Across and up, in pixels.
    pub size: (u32, u32),
    /// Draws one time, and again when a script asks for it. Costs nothing after that.
    pub once: bool,
    /// How often it draws. 0 is every time the screen does.
    pub times_per_second: f32,
    pub projection: Projection,
    /// Behind everything, if there is no sky. See-through if the last number is 0.
    pub clear: Vec4,
    pub sky: bool,
}

impl Default for CameraPicture {
    fn default() -> Self {
        Self {
            name: "Picture".into(),
            size: (640, 360),
            once: false,
            times_per_second: 0.0,
            projection: Camera::perspective().projection,
            clear: Vec4::new(0.0, 0.0, 0.0, 1.0),
            sky: true,
        }
    }
}

impl CameraPicture {
    fn camera(&self) -> Camera {
        Camera {
            projection: self.projection,
            order: 0,
            clear: Some(self.clear),
            sky: self.sky,
            near_plane: None,
            on_window: false,
            pixels_per_meter: 0.0,
        }
    }
}

/// What a [`PictureCamera`] was made from, and when it is due again.
#[derive(Component)]
struct Made {
    from: CameraPicture,
    wait: f32,
}

/// The layers of an object and of everything inside of it that has none of its own.
/// Cameras see what is on one of theirs, and lights shine for cameras that share one.
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[require(Transform)]
#[serde(default)]
pub struct OnLayers {
    /// From 1 to 16. Without any, things are on layer 1.
    pub numbers: Vec<u32>,
}

impl Default for OnLayers {
    fn default() -> Self {
        Self { numbers: vec![1] }
    }
}

impl OnLayers {
    pub const MOST: u32 = 16;
    /// All of them, for cameras of tools.
    pub const ALL: u32 = (1 << Self::MOST) - 1;

    fn bits(&self) -> u32 {
        let known = self
            .numbers
            .iter()
            .filter(|&&n| (1..=Self::MOST).contains(&n));
        known.fold(0, |bits, number| bits | 1 << (number - 1))
    }
}

/// Got its [`Layers`] from [`OnLayers`].
#[derive(Component)]
struct Given;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct DrawOrderFile {
    order: i32,
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct OwnLightFile {
    above: Vec3,
    below: Vec3,
    film: bool,
}

impl Default for OwnLightFile {
    fn default() -> Self {
        Self {
            above: Vec3::splat(0.8),
            below: Vec3::splat(0.35),
            film: true,
        }
    }
}

pub(crate) fn plugin(app: &mut App) {
    let mut registry = app.world.resource_mut::<Registry>();
    registry
        .hint("CameraPicture.clear", Hint::Color)
        .hint("CameraPicture.projection.fov_y", Hint::Angle)
        .hint("Layers.numbers", Hint::Numbers(OnLayers::MOST))
        .hint("OwnLight.above", Hint::Color)
        .hint("OwnLight.below", Hint::Color)
        .register::<CameraPicture>("CameraPicture")
        .register::<OnLayers>("Layers")
        .register_as::<DrawOrder, DrawOrderFile>(
            "DrawOrder",
            |_, order| Ok(DrawOrderFile { order: order.0 }),
            |_, file| Ok(DrawOrder(file.order)),
        )
        .register_as::<OwnLight, OwnLightFile>(
            "OwnLight",
            |_, light| {
                Ok(OwnLightFile {
                    above: light.0.above,
                    below: light.0.below,
                    film: light.0.film,
                })
            },
            |_, file| {
                Ok(OwnLight(PlainLight {
                    above: file.above,
                    below: file.below,
                    film: file.film,
                    fog: FogShape::Usual,
                    mirrored: None,
                }))
            },
        );
    app.add_systems(Stage::PostUpdate, update.after(EngineSet::Transforms));
}

fn update(world: &mut World) {
    let delta = world.resource::<Time>().real_delta;
    refresh_pictures(world, delta);
}

/// Brings cameras that draw into images, layers and the shadows of objects up to date. Games do it by themselves,
/// tools that show a scene without playing it call this. `delta` is the time since the
/// last call in seconds. Says whether there is a new image.
pub fn refresh_pictures(world: &mut World, delta: f32) -> bool {
    give_layers(world);
    crate::shadows::give_shadows(world);
    let mut gone = world.query_filtered::<Entity, (With<Made>, Without<CameraPicture>)>();
    let gone: Vec<Entity> = gone.iter(world).collect();
    for entity in gone {
        world.entity_mut(entity).remove::<(Made, PictureCamera)>();
    }
    let mut all = world.query::<(
        Entity,
        &CameraPicture,
        Option<&mut Made>,
        Option<&mut PictureCamera>,
    )>();
    let mut changed = Vec::new();
    for (entity, wanted, made, picture) in all.iter_mut(world) {
        let (Some(mut made), Some(mut picture)) = (made, picture) else {
            changed.push((entity, wanted.clone()));
            continue;
        };
        if made.from != *wanted {
            changed.push((entity, wanted.clone()));
        } else if !wanted.once && wanted.times_per_second > 0.0 {
            made.wait -= delta;
            if made.wait <= 0.0 {
                let every = 1.0 / wanted.times_per_second;
                made.wait = (made.wait + every).max(0.0);
                picture.drawing = Drawing::Once;
            }
        }
    }
    let mut is_new = false;
    for (entity, wanted) in changed {
        let name = format!("{CAMERA_IMAGE}{}", wanted.name);
        is_new |= world.resource::<Assets<Image>>().find(&name).is_none();
        let Some(image) = real_scene::camera_image(world, &name) else {
            continue;
        };
        let once = wanted.once || wanted.times_per_second > 0.0;
        let picture = PictureCamera {
            camera: wanted.camera(),
            image,
            size: (wanted.size.0.clamp(1, 4096), wanted.size.1.clamp(1, 4096)),
            drawing: if once { Drawing::Once } else { Drawing::Always },
            surroundings: None,
            lines: Vec::new(),
        };
        let made = Made {
            from: wanted,
            wait: 0.0,
        };
        world.entity_mut(entity).insert((picture, made));
    }
    is_new
}

/// Lets the camera with this picture draw it again. Says whether there is one.
pub(crate) fn draw_again(world: &mut World, name: &str) -> bool {
    let mut all = world.query::<(&CameraPicture, &mut PictureCamera)>();
    let mut found = false;
    for (wanted, mut picture) in all.iter_mut(world) {
        if wanted.name == name {
            found = true;
            if picture.drawing == Drawing::Done {
                picture.drawing = Drawing::Once;
            }
        }
    }
    found
}

fn give_layers(world: &mut World) {
    let mut chosen = world.query::<(Entity, &OnLayers)>();
    let mut open: Vec<(Entity, u32)> = chosen
        .iter(world)
        .map(|(entity, layers)| (entity, layers.bits()))
        .collect();
    let mut given = world.query_filtered::<Entity, With<Given>>();
    let mut old: std::collections::HashSet<Entity> = given.iter(world).collect();
    if open.is_empty() && old.is_empty() {
        return;
    }
    while let Some((entity, bits)) = open.pop() {
        old.remove(&entity);
        if world.get::<Layers>(entity) != Some(&Layers(bits)) {
            world.entity_mut(entity).insert((Layers(bits), Given));
        }
        let Some(children) = world.get::<Children>(entity) else {
            continue;
        };
        let children = children
            .iter()
            .filter(|child| world.get::<OnLayers>(*child).is_none());
        open.extend(children.map(|child| (child, bits)));
    }
    for entity in old {
        world.entity_mut(entity).remove::<(Layers, Given)>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugin(crate::plugin);
        app
    }

    #[test]
    fn a_camera_in_a_scene_draws_into_an_image_that_sprites_find_first() {
        let mut app = app();
        // What shows the image comes before the camera.
        let scene = r#"(version: 1, entities: [
            (name: Some("Screen"), components: {
                "Sprite": (image: Some("camera:Gate")),
            }),
            (name: Some("Eye"), components: {
                "CameraPicture": (name: "Gate", size: (64, 32), once: true),
            }),
        ])"#;
        let scene = real_scene::Scene::from_ron(scene).unwrap();
        real_scene::spawn(&mut app.world, &scene).unwrap();
        app.tick(1.0 / 60.0);
        let mut sprites = app.world.query::<&Sprite>();
        let shown = sprites.single(&app.world).unwrap().image.unwrap();
        let mut cameras = app.world.query::<&mut PictureCamera>();
        let mut camera = cameras.single_mut(&mut app.world).unwrap();
        assert_eq!((camera.image, camera.size), (shown, (64, 32)));
        assert_eq!(camera.drawing, Drawing::Once);
        camera.drawing = Drawing::Done;
        app.tick(1.0 / 60.0);
        let mut drawing = |app: &mut App| cameras.single(&app.world).unwrap().drawing;
        assert_eq!(drawing(&mut app), Drawing::Done);
        assert!(draw_again(&mut app.world, "Gate"));
        assert!(!draw_again(&mut app.world, "Door"));
        assert_eq!(drawing(&mut app), Drawing::Once);
    }

    #[test]
    fn some_pictures_a_second_are_drawn() {
        let mut app = app();
        let about = CameraPicture {
            times_per_second: 10.0,
            ..Default::default()
        };
        app.world.spawn(about);
        let mut drawn = 0;
        for _ in 0..60 {
            app.tick(1.0 / 60.0);
            let mut cameras = app.world.query::<&mut PictureCamera>();
            let mut camera = cameras.single_mut(&mut app.world).unwrap();
            if camera.drawing == Drawing::Once {
                camera.drawing = Drawing::Done;
                drawn += 1;
            }
        }
        assert!((10..=12).contains(&drawn), "{drawn}");
    }

    #[test]
    fn layers_reach_what_is_inside_and_can_be_taken_away() {
        let mut app = app();
        let held = app
            .world
            .spawn(OnLayers {
                numbers: vec![2, 40],
            })
            .id();
        let inside = app.world.spawn((Transform::default(), ChildOf(held))).id();
        let own = app.world.spawn((
            OnLayers {
                numbers: vec![1, 3],
            },
            ChildOf(held),
        ));
        let own = own.id();
        app.tick(1.0 / 60.0);
        let of = |app: &App, entity| app.world.get::<Layers>(entity).map(|layers| layers.0);
        assert_eq!(of(&app, held), Some(0b10));
        assert_eq!(of(&app, inside), Some(0b10));
        assert_eq!(of(&app, own), Some(0b101));
        app.world.entity_mut(held).remove::<OnLayers>();
        app.tick(1.0 / 60.0);
        assert_eq!(of(&app, inside), None);
        assert_eq!(of(&app, own), Some(0b101));
    }
}
