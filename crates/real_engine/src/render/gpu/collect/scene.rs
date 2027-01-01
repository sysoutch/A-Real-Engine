//! What is in the world for a picture, read once for all of its cameras.

use super::*;
use crate::render::joined::{Joined, Whole};
use crate::render::views::From as ViewFrom;
use bevy_ecs::change_detection::Tick;

/// A camera with its place, its own light, and which layers it sees.
pub(super) type Seer = (Camera, Mat4, Option<PlainLight>, u32);

pub(super) struct Scene {
    pub cameras: Vec<Seer>,
    /// Lights with the layers that they shine for.
    pub suns: Vec<((DirectionalLight, Mat4), u32)>,
    pub lamps: Vec<(Lamp, u32)>,
    pub models: Vec<Model>,
    /// Parts of joined meshes, which are not drawn but hide what is behind them.
    pub hiding: Vec<Hiding>,
    /// The bones of some of the models.
    skinned: Skinned,
    /// How many of the models are in the world. The rest are sprites that face this camera.
    plain: usize,
    of: (WorldId, Tick, u32),
    /// What plants and water react to, with a radius each.
    pub presences: Vec<Vec4>,
    /// Sprites with how far back they stand, their place and their layers.
    pub sprites: Vec<(Sprite, f32, Mat4, u32)>,
    pub tiles: Vec<(TileBlock, Mat4, u32)>,
    pub flat: Lights2d,
}

pub(super) struct Hiding {
    pub renderer: MeshRenderer,
    pub low_poly: Option<LowPoly>,
    pub matrix: Mat4,
}

fn read_hiding(world: &mut World) -> Vec<Hiding> {
    let mut parts = world.query::<(&Joined, &MeshRenderer, Option<&LowPoly>, &GlobalTransform)>();
    let parts = parts.iter(world).filter(|(joined, ..)| joined.hides);
    let hiding = parts.map(|(_, renderer, low_poly, place)| Hiding {
        renderer: *renderer,
        low_poly: low_poly.copied(),
        matrix: place.0,
    });
    hiding.collect()
}

/// The bones of models, by the numbers of those, and where the models are without them.
type Skinned = Vec<(usize, Mat4, Vec<Option<Entity>>)>;

/// The models of a world, kept from the mirror images to the picture that shows them: reading
/// them takes long when there are many.
pub(in crate::render::gpu) struct ReadModels {
    models: Vec<Model>,
    skinned: Skinned,
    /// For which layers of which world, and when.
    of: (WorldId, Tick, u32),
}

impl ReadModels {
    /// The kept ones if nothing could have changed since.
    fn again(kept: Option<Self>, world: &mut World, seen_layers: u32) -> Self {
        let of = (world.id(), world.read_change_tick(), seen_layers);
        kept.filter(|kept| kept.of == of).unwrap_or_else(|| {
            let (models, skinned) = read_models(world, seen_layers);
            Self {
                models,
                skinned,
                of,
            }
        })
    }
}

fn read_models(world: &mut World, seen_layers: u32) -> (Vec<Model>, Skinned) {
    let blends = world.query::<&EdgeBlend>().iter(world).next().is_some();
    let mut skinned = Vec::new();
    let mut models: Vec<Model> = Vec::new();
    type Shown<'a> = (
        Entity,
        &'a MeshRenderer,
        Option<&'a LowPoly>,
        &'a GlobalTransform,
        Option<&'a BoneEntities>,
        Option<&'a ShaderValues>,
        Option<&'a Tint>,
        (
            Option<&'a NoShadow>,
            Option<&'a OnlyShadow>,
            Option<&'a FullShadow>,
            Option<&'a AllTriangles>,
            Option<&'a AlwaysDrawn>,
            (Has<Whole>, Has<Generated>),
        ),
        Option<&'a Layers>,
        (Option<&'a DrawOrder>, Option<&'a DrawTurn>),
    );
    for (
        entity,
        renderer,
        low_poly,
        transform,
        bones,
        values,
        tint,
        (no_shadow, only_shadow, full_shadow, exact, always, (joined, generated)),
        layers,
        (order, turn),
    ) in world
        .query_filtered::<Shown, (Without<Joined>, Without<Unshown>)>()
        .iter(world)
    {
        if layers_of(layers) & seen_layers == 0 {
            continue;
        }
        if let Some(bones) = bones {
            skinned.push((models.len(), transform.0, bones.entities.clone()));
        }
        models.push(Model {
            renderer: *renderer,
            low_poly: low_poly.copied(),
            values: values.cloned(),
            variants: [0; 2],
            matrix: transform.0,
            tint: tint.map_or(Vec4::ONE, |tint| tint.0),
            shades: no_shadow.is_none(),
            solid_shadow: full_shadow.is_some(),
            unseen: only_shadow.is_some(),
            exact: exact.is_some(),
            always: always.is_some(),
            joined,
            bones: None,
            layers: layers_of(layers),
            order: (
                order.map_or(0, |order| order.0),
                turn.map_or(0, |turn| turn.0),
            ),
            // Looking through everything above it is slow, and only these can find something.
            object: match blends || generated {
                true => object_of(world, entity, bones.is_some()),
                false => object_numbers(entity, own_blend(bones.is_some())),
            },
            picked: None,
        });
    }
    (models, skinned)
}

/// Sprites that stand in a 3D scene are drawn like models, and turn to the camera.
fn add_standing(
    world: &mut World,
    (camera, eye): (&Camera, Mat4),
    to_sun: Option<Vec3>,
    seen_layers: u32,
    models: &mut Vec<Model>,
) {
    let up = eye.y_axis.truncate();
    let eye_at = match camera.projection {
        Projection::Perspective { .. } => ViewFrom::Place(eye.w_axis.truncate()),
        _ => ViewFrom::Way(eye.z_axis.truncate()),
    };
    type Shown<'a> = (
        Entity,
        &'a Sprite,
        &'a Standing,
        Option<&'a SpriteViews>,
        &'a StandingLook,
        &'a GlobalTransform,
        Option<&'a Tint>,
        (Option<&'a NoShadow>, Option<&'a OnlyShadow>),
        Option<&'a Layers>,
    );
    for (
        entity,
        sprite,
        standing,
        views,
        look,
        transform,
        tint,
        (no_shadow, only_shadow),
        layers,
    ) in world.query::<Shown>().iter(world)
    {
        if layers_of(layers) & seen_layers == 0 {
            continue;
        }
        let mut model = Model {
            renderer: look.0,
            low_poly: None,
            values: None,
            variants: [0; 2],
            matrix: Mat4::IDENTITY,
            tint: sprite.color * tint.map_or(Vec4::ONE, |tint| tint.0),
            shades: no_shadow.is_none(),
            solid_shadow: false,
            unseen: only_shadow.is_some(),
            exact: true,
            always: false,
            joined: false,
            bones: None,
            layers: layers_of(layers),
            order: (0, 0),
            object: object_of(world, entity, false),
            picked: None,
        };
        let Some(views) = views else {
            model.matrix = standing.matrix(transform.0, sprite.size, camera, eye);
            models.push(model);
            continue;
        };
        // The sun sees another side of it than the camera, so its shadow is another
        // picture.
        if let (true, Some(to_sun)) = (model.shades, to_sun) {
            let seen = match standing.turns {
                true => views.seen(transform.0, sprite.size, ViewFrom::Way(to_sun), Vec3::Y),
                false => views.fixed(transform.0, ViewFrom::Way(to_sun)),
            };
            models.push(Model {
                renderer: model.renderer,
                values: None,
                matrix: seen.matrix,
                unseen: true,
                picked: Some(seen.picked),
                ..model
            });
        }
        if !model.unseen {
            let seen = match standing.turns {
                true => views.seen(transform.0, sprite.size, eye_at, up),
                false => views.fixed(transform.0, eye_at),
            };
            model.matrix = seen.matrix;
            model.picked = Some(seen.picked);
            model.shades = false;
            models.push(model);
        }
    }
}

impl Scene {
    pub fn read(
        world: &mut World,
        kept: Option<ReadModels>,
        eye: Option<&Eye>,
        grid: Option<PixelGrid>,
    ) -> Self {
        // With its own light, and which layers it sees.
        let mut cameras: Vec<(Camera, Mat4, Option<PlainLight>, u32)> = match eye {
            Some(eye) => vec![(eye.camera, eye.transform, None, eye.layers)],
            None => world
                .query::<(
                    &Camera,
                    &GlobalTransform,
                    Option<&OwnLight>,
                    Option<&Layers>,
                )>()
                .iter(world)
                .map(|(camera, transform, light, layers)| {
                    (
                        *camera,
                        transform.0,
                        light.map(|light| light.0),
                        layers_of(layers),
                    )
                })
                .collect(),
        };
        cameras.sort_by_key(|(camera, ..)| camera.order);
        if let (Some(grid), Some((camera, place, ..))) = (&grid, cameras.first_mut()) {
            (*camera, *place) = camera.on_grid(grid, *place);
        }
        let seen_layers = cameras.iter().fold(0, |all, (.., layers)| all | layers);
        // Lights without layers shine for every camera.
        let shines_for = |layers: Option<&Layers>| layers.map_or(!0, |layers| layers.0);
        let suns: Vec<_> = world
            .query::<(&DirectionalLight, &GlobalTransform, Option<&Layers>)>()
            .iter(world)
            .map(|(light, transform, layers)| ((*light, transform.0), shines_for(layers)))
            .collect();
        let lamps: Vec<(Lamp, u32)> = world
            .query::<(
                &PointLight,
                &GlobalTransform,
                Option<&SpotCone>,
                Option<&Layers>,
            )>()
            .iter(world)
            .map(|(light, transform, cone, layers)| {
                let ahead = -transform.0.z_axis.truncate().normalize_or(Vec3::Z);
                let cone = cone.map(|cone| (ahead, *cone));
                let lamp = (*light, transform.translation(), cone);
                (lamp, shines_for(layers))
            })
            .collect();
        let ReadModels {
            mut models,
            skinned,
            of,
        } = ReadModels::again(kept, world, seen_layers);
        let plain = models.len();
        if let Some((camera, eye, ..)) = cameras.first() {
            let sun = suns
                .first()
                .map(|((_, sun), _): &((_, Mat4), _)| sun.z_axis.truncate());
            add_standing(world, (camera, *eye), sun, seen_layers, &mut models);
        }
        let presences: Vec<Vec4> = world
            .query::<(&Presence, &GlobalTransform)>()
            .iter(world)
            .map(|(presence, transform)| transform.translation().extend(presence.radius.max(0.01)))
            .collect();
        let mut sprites: Vec<(Sprite, f32, Mat4, u32)> = world
            .query_filtered::<(
                &Sprite,
                Option<&SpriteFoot>,
                &GlobalTransform,
                Option<&Layers>,
            ), Without<Standing>>()
            .iter(world)
            .map(|(sprite, foot, transform, layers)| {
                let back = foot.map_or(0.0, |foot| foot.back(transform.translation().y));
                (*sprite, back, transform.0, layers_of(layers))
            })
            .filter(|(.., layers)| layers & seen_layers != 0)
            .collect();
        let mut tiles: Vec<(TileBlock, Mat4, u32)> = world
            .query::<(&TileBlock, &GlobalTransform, Option<&Layers>)>()
            .iter(world)
            .map(|(block, transform, layers)| {
                (*block, block.matrix(transform.0), layers_of(layers))
            })
            .filter(|(.., layers)| layers & seen_layers != 0)
            .collect();
        if world.get_resource::<ArtStyle>() == Some(&ArtStyle::PixelArt) {
            if let Some(pixels) = world.get_resource::<PixelImages>() {
                for (sprite, ..) in &mut sprites {
                    let other = sprite.image.and_then(|image| pixels.get(image));
                    sprite.image = other.or(sprite.image);
                }
                for (block, ..) in &mut tiles {
                    let other = pixels.get(block.pictures);
                    block.pictures = other.unwrap_or(block.pictures);
                }
            }
        }

        Self {
            cameras,
            suns,
            lamps,
            models,
            hiding: read_hiding(world),
            skinned,
            plain,
            of,
            presences,
            sprites,
            tiles,
            flat: Lights2d::collect(world),
        }
    }

    /// Puts the matrices of all bones into one list.
    pub fn place_bones(&mut self, world: &World, bones: &mut Vec<Vec4>) {
        for (index, place, entities) in &self.skinned {
            let model = &mut self.models[*index];
            (model.matrix, model.bones) = (*place, None);
            place_bones(world, model, entities, bones);
        }
    }

    /// What the next view of the same picture does not have to read again.
    pub fn keep(mut self) -> ReadModels {
        self.models.truncate(self.plain);
        ReadModels {
            models: self.models,
            skinned: self.skinned,
            of: self.of,
        }
    }
}

pub(in crate::render::gpu) fn layers_of(layers: Option<&Layers>) -> u32 {
    layers.copied().unwrap_or_default().0
}

/// Whether this is one of the blocks that show a rock while it melts.
pub(super) fn is_block(world: &World, entity: Entity) -> bool {
    let renderer = world
        .get::<Generated>(entity)
        .and(world.get::<MeshRenderer>(entity));
    renderer.is_some_and(|renderer| {
        let material = world.resource::<Assets<Material>>().get(renderer.material);
        material.is_some_and(|material| material.surface == Surface::Melt)
    })
}

/// The number of the thing that `entity` is a part of, as two bytes from 0 to
/// 1, and how much it blends into others.
pub(super) fn object_of(world: &World, entity: Entity, has_bones: bool) -> Vec3 {
    let mut next = Some(entity);
    let (mut root, mut amount) = (entity, own_blend(has_bones));
    while let Some(above) = next {
        if let Some(blend) = world.get::<EdgeBlend>(above) {
            (root, amount) = (above, blend.amount.clamp(0.0, 1.0));
            break;
        }
        next = world.get::<ChildOf>(above).map(ChildOf::parent);
        // The blocks of a rock that melts are one thing, without seams.
        if let (true, Some(parent)) = (above == entity && is_block(world, entity), next) {
            root = parent;
        }
    }
    object_numbers(root, amount)
}

/// How much something blends into others if nobody says.
fn own_blend(has_bones: bool) -> f32 {
    match has_bones {
        true => 0.0,
        false => 1.0,
    }
}

fn object_numbers(root: Entity, amount: f32) -> Vec3 {
    // Zero means nothing is there. Two things would need to be 65535 apart to
    // be taken for one.
    let number = root.index_u32() % 0xFFFF + 1;
    let byte = |value: u32| (value & 0xFF) as f32 / 255.0;
    Vec3::new(byte(number >> 8), byte(number), amount)
}

/// How much the largest of a matrix's three scales stretches things.
pub(super) fn largest_scale(matrix: &Mat4) -> f32 {
    [matrix.x_axis, matrix.y_axis, matrix.z_axis]
        .map(|axis| axis.truncate().length())
        .into_iter()
        .fold(0.0, f32::max)
}
