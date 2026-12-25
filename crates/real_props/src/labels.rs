//! What the numbers of a thing mean, which depends on its kind.

use crate::{Figure, FigureKind, Prop, PropKind};

impl Prop {
    /// What people read beside a field of a thing of this kind, or `None` if the
    /// field changes nothing there.
    pub fn label(kind: PropKind, field: &str) -> Option<&'static str> {
        use PropKind::*;
        Some(match (field, kind) {
            ("kind", _) => "Kind",
            ("seed", _) => "Seed",
            ("size", _) => "Size",
            ("solid", _) => "Solid",

            ("color", Crate) => "Frame color",
            ("color", Chest | Barrel | Torch | Door | Window | Spikes) => "Wood color",
            ("color", Drum) => "Paint color",
            ("color", Raft) => "Log color",
            ("color", Jetty) => "Board color",
            ("color", Trunk) => "Bark color",
            ("color", Rock | Block | Ruin | Brazier) => "Stone color",
            ("color", IceBlock) => "Ice color",
            ("color", Domino | Coin) => "Color",

            ("accent", Crate | Raft) => "Board color",
            ("accent", Chest | Brazier | Spikes) => "Metal color",
            ("accent", Barrel) => "Hoop color",
            ("accent", Drum) => "Stripe color",
            ("accent", Jetty) => "Post color",
            ("accent", Trunk | Rock | Ruin) => "Moss color",
            ("accent", Block) => "Topping color",
            ("accent", IceBlock) => "Frost color",
            ("accent", Torch) => "Rope color",
            ("accent", Door) => "Stone color",
            ("accent", Window) => "Shutter color",
            ("accent", Domino) => "Dot color",
            ("accent", Coin) => "Star color",

            ("parts", Crate | Chest | Jetty | Door) => "Boards",
            ("parts", Barrel) => "Staves",
            ("parts", Drum) => "Stripe",
            ("parts", Raft) => "Logs",
            ("parts", Trunk) => "Branches",
            ("parts", Rock) => "Faces",
            ("parts", Block | Brazier) => "Brick rows",
            ("parts", Ruin) => "Column parts",
            ("parts", Torch) => "Prongs",
            ("parts", Window) => "Panes across",
            ("parts", Spikes) => "Spikes",
            ("parts", Domino) => "Upper dots",
            ("parts", Coin) => "Star points",

            ("bands", Crate) => "Crossbars",
            ("bands", Chest) => "Metal strips",
            ("bands", Barrel) => "Hoops",
            ("bands", Drum) => "Ribs",
            ("bands", Raft) => "Crossbars",
            ("bands", Jetty) => "Posts",
            ("bands", Block | Brazier) => "Bricks per row",
            ("bands", Ruin) => "Fallen stones",
            ("bands", Torch) => "Metal rings",
            ("bands", Door) => "Arch stones",
            ("bands", Window) => "Panes up",
            ("bands", Spikes) => "Plates",
            ("bands", Domino) => "Lower dots",

            ("metal", Crate | Chest | Door | Spikes) => "Metal fittings",
            ("metal", Jetty) => "Nails",
            ("metal", Torch) => "Wall holder",

            ("wear", Trunk | IceBlock | Coin | Domino) => return None,
            ("wear", _) => "Wear",
            ("moss", Trunk | Rock | Block | Ruin | Brazier | Door) => "Moss",
            ("broken", Crate | Chest | Barrel | Jetty | Ruin) => "Broken",

            ("open", _) if !Self::opens(kind) => return None,
            ("open", Window) => "Shutters open",
            ("open", Door) => "Open",
            ("open", Spikes) => "Lowered",
            ("open", _) => "Lid open",

            ("top", Block) => "Topping",
            ("thick", Block) => "Thickness",
            ("hang", Block) => "Overhang",
            ("tufts", Block) => "Tufts and stones",
            ("join_left", Block) => "Goes on left",
            ("join_right", Block) => "Goes on right",
            ("join_front", Block) => "Goes on in front",
            ("join_back", Block) => "Goes on behind",

            ("filled", Chest) => "Gold",
            ("filled", Barrel) => "Water",
            ("filled", Brazier | Torch) => "Embers",
            ("filled", Window) => "Flowers",
            _ => return None,
        })
    }

    /// From which to which number `parts` or `bands` make sense for this kind.
    pub fn range(kind: PropKind, field: &str) -> Option<[u32; 2]> {
        use PropKind::*;
        Some(match (field, kind) {
            ("parts", Crate | Ruin | Brazier | Trunk) => [1, 12],
            ("parts", Chest | Window) => [1, 8],
            ("parts", Barrel) => [6, 32],
            ("parts", Drum) => [0, 1],
            ("parts", Raft) => [2, 16],
            ("parts", Jetty) => [2, 60],
            ("parts", Rock) => [5, 60],
            ("parts", Block) => [0, 40],
            ("parts", Torch) => [0, 12],
            ("parts", Door) => [1, 16],
            ("parts", Spikes) => [1, 40],
            ("parts", Domino) => [0, 6],
            ("parts", Coin) => [3, 12],

            ("bands", Crate | Torch) => [0, 2],
            ("bands", Chest) => [2, 6],
            ("bands", Barrel | Domino) => [0, 6],
            ("bands", Drum) => [0, 8],
            ("bands", Raft) => [1, 6],
            ("bands", Jetty) => [2, 20],
            ("bands", Block) => [0, 60],
            ("bands", Ruin) => [0, 16],
            ("bands", Brazier | Window) => [1, 8],
            ("bands", Door) => [3, 40],
            ("bands", Spikes) => [0, 1],
            _ => return None,
        })
    }
}

impl Figure {
    /// What people read beside a field of a figure of this kind, or `None` if the
    /// field changes nothing there.
    pub fn label(kind: FigureKind, field: &str) -> Option<&'static str> {
        use FigureKind::*;
        Some(match (field, kind) {
            ("kind", _) => "Kind",
            ("seed", _) => "Seed",
            ("height", _) => "Height",
            ("color", Person) => "Skin color",
            ("color", Crab) => "Shell color",
            ("color", Chaser) => "Ball color",
            ("accent", Crab) => "Belly color",
            ("accent", Chaser) => "Spike color",
            ("head", Crab) => "Claw size",
            ("width", Person) => "Width",
            ("head", Person) => "Head size",
            ("hair", Person) => "Hair",
            ("hair_color", Person) => "Hair color",
            ("hat", Person) => "Hat",
            ("hat_color", Person) => "Hat color",
            ("shirt", Person) => "Shirt color",
            ("sleeves", Person) => "Long sleeves",
            ("trousers", Person) => "Trouser color",
            ("shoes", Person) => "Shoe color",
            ("backpack", Person) => "Backpack",
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::hash::{DefaultHasher, Hash, Hasher};

    use real_engine::prelude::*;

    use super::*;

    fn shape(model: &real_engine::model::Model) -> u64 {
        let mut hash = DefaultHasher::new();
        for (_, mesh) in &model.meshes {
            mesh.indices.hash(&mut hash);
            for vertex in &mesh.vertices {
                vertex.position.map(f32::to_bits).hash(&mut hash);
                format!("{:?}", vertex.color).hash(&mut hash);
            }
        }
        for node in &model.nodes {
            format!("{:?}", node.transform).hash(&mut hash);
        }
        hash.finish()
    }

    /// Fields with a label change the thing, and the others do not.
    #[test]
    fn labels_tell_the_truth() {
        let wrong = std::thread::scope(|scope| {
            let kinds = PropKind::ALL.map(|kind| scope.spawn(move || wrong_labels(kind)));
            let found = kinds.map(|kind| kind.join().unwrap());
            found.concat()
        });
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    fn wrong_labels(kind: PropKind) -> Vec<String> {
        let usual = Prop {
            moss: 0.5,
            wear: 0.4,
            ..Prop::of(kind)
        };
        let before = shape(&usual.model(true));
        let most = Prop::range(kind, "bands").map_or(9, |[_, most]| most);
        let other_bands = match usual.bands {
            bands if bands < most => bands + 1,
            bands => bands.saturating_sub(1),
        };
        let mut changed = Vec::new();
        for (field, prop) in [
            (
                "color",
                Prop {
                    color: Vec3::splat(0.3),
                    ..usual
                },
            ),
            (
                "accent",
                Prop {
                    accent: Vec3::splat(0.3),
                    ..usual
                },
            ),
            (
                "parts",
                Prop {
                    parts: if usual.parts == 1 { 0 } else { usual.parts + 2 },
                    ..usual
                },
            ),
            (
                "bands",
                Prop {
                    bands: other_bands,
                    ..usual
                },
            ),
            (
                "metal",
                Prop {
                    metal: !usual.metal,
                    ..usual
                },
            ),
            ("hang", Prop { hang: 1.0, ..usual }),
            (
                "thick",
                Prop {
                    thick: 0.4,
                    ..usual
                },
            ),
            (
                "tufts",
                Prop {
                    tufts: 0.1,
                    ..usual
                },
            ),
            (
                "top",
                Prop {
                    top: crate::Topping::Slabs,
                    ..usual
                },
            ),
            (
                "join_left",
                Prop {
                    join_left: true,
                    ..usual
                },
            ),
            ("wear", Prop { wear: 1.0, ..usual }),
            ("moss", Prop { moss: 1.0, ..usual }),
            (
                "broken",
                Prop {
                    broken: 0.9,
                    ..usual
                },
            ),
            (
                "open",
                Prop {
                    open: 1.0 - usual.open,
                    ..usual
                },
            ),
            (
                "filled",
                Prop {
                    filled: !usual.filled,
                    ..usual
                },
            ),
        ] {
            // Some details are only on the fine shapes.
            let differs = shape(&prop.model(true)) != before
                || shape(&prop.model(false)) != shape(&usual.model(false));
            if differs != Prop::label(kind, field).is_some() {
                changed.push(format!("{kind:?}.{field}: changes something is {differs}"));
            }
        }
        changed
    }
}
