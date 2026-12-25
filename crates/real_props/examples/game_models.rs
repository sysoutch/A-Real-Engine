//! Writes the things and figures of the games as models, into each game that
//! uses them and with their simple versions, `<name>_low.glb`:
//!
//! `cargo run -p real_props --example game_models -- [name]...`
//!
//! Change a thing here, never its file.

use std::path::Path;

use real_engine::model::{Model, ModelNode};
use real_engine::prelude::*;
use real_props::{Figure, FigureKind, Prop, PropKind};

const COIN_RUSH: &str = "games/coin_rush/models";
const COPIES: [&str; 3] = [
    COIN_RUSH,
    "games/coin_rush_csharp/models",
    "games/coin_rush_javascript/models",
];
const THREE: &str = "games/three_js/models";
const GEMS: &str = "games/gem_digger/models";
const LIGHTHOUSE: &str = "games/lighthouse/project/models";

/// From its lowest to its highest corner.
type Room = [[f32; 3]; 2];

enum Made {
    Prop(Prop),
    Figure(Figure),
    /// What hangs on one bone of a figure.
    Part(Figure, &'static str),
}

struct Thing {
    name: &'static str,
    made: Made,
    /// The room it fills in its games. Figures keep their shape and stand on its
    /// ground.
    room: Room,
    places: Vec<&'static str>,
}

fn prop(kind: PropKind, change: impl FnOnce(&mut Prop)) -> Made {
    let mut prop = Prop::of(kind);
    change(&mut prop);
    Made::Prop(prop)
}

fn centered(x: f32, y: f32, z: f32) -> Room {
    [[-x, -y, -z], [x, y, z]]
}

fn things() -> Vec<Thing> {
    let thing = |name, made, room, places: &[&'static str]| Thing {
        name,
        made,
        room,
        places: places.to_vec(),
    };
    let usual = |kind| prop(kind, |_| ());
    let coins: Vec<_> = COPIES.into_iter().chain([THREE]).collect();
    let rocks: Vec<_> = COPIES.into_iter().chain([GEMS, LIGHTHOUSE]).collect();
    let chaser = Figure::of(FigureKind::Chaser);
    vec![
        thing(
            "coin",
            usual(PropKind::Coin),
            centered(0.44, 0.44, 0.07),
            &coins,
        ),
        thing(
            "rock",
            prop(PropKind::Rock, |rock| rock.moss = 0.6),
            [[-0.53, -0.34, -0.52], [0.52, 0.58, 0.52]],
            &rocks,
        ),
        thing(
            "block_flat",
            prop(PropKind::Block, |block| block.parts = 3),
            [[-1.6, 0.0, -1.6], [1.6, 1.56, 1.6]],
            &COPIES,
        ),
        thing(
            "block_tall",
            prop(PropKind::Block, |block| {
                block.parts = 5;
                block.seed = 2;
            }),
            [[-1.6, 0.0, -1.6], [1.6, 2.56, 1.6]],
            &COPIES,
        ),
        thing(
            "chaser",
            Made::Part(chaser, "Ball"),
            centered(0.56, 0.56, 0.56),
            &COPIES,
        ),
        thing(
            "chaser_face",
            Made::Part(chaser, "Face"),
            [[-0.31, 0.0, -0.60], [0.31, 0.44, -0.28]],
            &COPIES,
        ),
        thing(
            "jetty",
            usual(PropKind::Jetty),
            [[0.0, -2.6, -0.96], [6.13, 0.04, 0.96]],
            &COPIES,
        ),
        thing(
            "crate",
            usual(PropKind::Crate),
            centered(0.35, 0.35, 0.35),
            &[COIN_RUSH, LIGHTHOUSE],
        ),
        thing(
            "chest",
            usual(PropKind::Chest),
            centered(0.3, 0.25, 0.25),
            &[COIN_RUSH],
        ),
        thing(
            "brazier",
            usual(PropKind::Brazier),
            [[-0.67, -1.0, -0.69], [0.65, 0.97, 0.70]],
            &[COIN_RUSH, GEMS],
        ),
        thing(
            "ruin",
            usual(PropKind::Ruin),
            [[-0.52, -1.0, -0.58], [0.50, 0.97, 0.56]],
            &[COIN_RUSH],
        ),
        thing(
            "hero",
            Made::Figure(Figure {
                height: 1.97,
                backpack: true,
                ..Figure::default()
            }),
            [[-1.0, 0.0, -1.0], [1.0, 1.97, 1.0]],
            &coins,
        ),
    ]
}

/// Where the corners of everything in a model are.
fn bounds(model: &Model) -> (Vec3, Vec3) {
    let mut places: Vec<Mat4> = Vec::new();
    let (mut low, mut high) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
    for node in &model.nodes {
        let own = node.transform.matrix();
        let place = node.parent.map_or(own, |parent| places[parent] * own);
        places.push(place);
        let Some(mesh) = node.mesh else {
            continue;
        };
        for vertex in &model.meshes[mesh].1.vertices {
            let at = place.transform_point3(vertex.position.into());
            (low, high) = (low.min(at), high.max(at));
        }
    }
    (low, high)
}

impl Thing {
    /// Its model, moved and stretched to where `usual` fills the room. The simple
    /// version gets the place of the fine one.
    fn fit(&self, mut model: Model, usual: (Vec3, Vec3)) -> Model {
        let [low, high] = self.room.map(Vec3::from);
        // The scenes have the locks of their chests at positive Z.
        let turn = match self.name {
            "chest" => std::f32::consts::PI,
            _ => 0.0,
        };
        let rotation = Quat::from_rotation_y(turn);
        let (scale, shift) = match self.made {
            Made::Figure(_) => (Vec3::ONE, Vec3::Y * low.y),
            _ => {
                let scale = (high - low) / (usual.1 - usual.0);
                let middle = (usual.0 + usual.1) * 0.5 * scale;
                (scale, (low + high) * 0.5 - rotation * middle)
            }
        };
        if turn == 0.0 && shift.length() < 1e-4 && (scale - 1.0).length() < 1e-4 {
            return model;
        }
        for node in &mut model.nodes {
            node.parent = Some(node.parent.map_or(0, |parent| parent + 1));
        }
        let place = Transform {
            translation: shift,
            rotation,
            scale,
        };
        let root = ModelNode {
            name: "Place".into(),
            parent: None,
            transform: place,
            mesh: None,
            material: None,
        };
        model.nodes.insert(0, root);
        model
    }

    fn model(&self, low: bool) -> Model {
        match &self.made {
            Made::Prop(prop) => {
                let [least, most] = self.room.map(Vec3::from);
                let size = most - least;
                Prop { size, ..*prop }.model(low)
            }
            Made::Figure(figure) => figure.model(low),
            Made::Part(figure, bone) => figure.part(bone, low),
        }
    }
}

fn main() {
    let wanted: Vec<String> = std::env::args().skip(1).collect();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for thing in things() {
        if !wanted.is_empty() && !wanted.iter().any(|name| name == thing.name) {
            continue;
        }
        let full = thing.model(false);
        let usual = bounds(&full);
        for (model, end) in [(full, ""), (thing.model(true), "_low")] {
            let model = thing.fit(model, usual);
            let corners: usize = model
                .meshes
                .iter()
                .map(|(_, mesh)| mesh.indices.len())
                .sum();
            let (low, high) = bounds(&model);
            let bytes = model.to_bytes().expect("a model");
            println!(
                "{}{end}: {} triangles, {} KB, {low:.2} to {high:.2}",
                thing.name,
                corners / 3,
                bytes.len() / 1000
            );
            for place in &thing.places {
                let file = root.join(place).join(format!("{}{end}.glb", thing.name));
                std::fs::write(file, &bytes).expect("a file");
            }
        }
    }
}
