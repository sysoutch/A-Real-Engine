//! Writes things and figures as `.glb` files, each with its simple version
//! beside it:
//!
//! `cargo run -p real_props --example write -- <folder> [kind]...`
//!
//! Without a kind it writes the usual one of every kind, and `person_1` to
//! `person_6`, which show what else people can wear. `chest_open` and
//! `crate_old` are written when they are asked for, and the same of all kinds.

use std::path::Path;

use real_engine::model::Model;
use real_engine::prelude::Vec3;
use real_props::{Bag, Body, Figure, FigureKind, Hair, Hat, Litter, Prop, PropKind, Topping};

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let folder = Path::new(arguments.first().expect("write <folder> [kind]..."));
    std::fs::create_dir_all(folder).expect("the folder");
    let wanted = &arguments[1..];
    let write = |name: String, make: &dyn Fn(bool) -> Model| {
        let name = name.to_lowercase();
        if !wanted.is_empty() && !wanted.contains(&name) {
            return;
        }
        for (low, end) in [(false, ""), (true, "_low")] {
            let model = make(low);
            let corners: usize = model
                .meshes
                .iter()
                .map(|(_, mesh)| mesh.indices.len())
                .sum();
            let bytes = model.to_bytes().expect("a model");
            println!(
                "{name}{end}: {} triangles, {} KB",
                corners / 3,
                bytes.len() / 1000
            );
            std::fs::write(folder.join(format!("{name}{end}.glb")), bytes).expect("a file");
        }
    };
    for kind in PropKind::ALL {
        write(format!("{kind:?}"), &|low| Prop::of(kind).model(low));
        let usual = Prop::of(kind);
        let turned = Prop {
            open: 1.0 - usual.open.round(),
            ..usual
        };
        let old = Prop {
            broken: 0.8,
            wear: 1.0,
            moss: 0.8,
            seed: 7,
            filled: true,
            ..usual
        };
        for (name, prop) in [("open", turned), ("old", old)] {
            let name = format!("{kind:?}_{name}").to_lowercase();
            if wanted.contains(&name) {
                write(name, &|low| prop.model(low));
            }
        }
    }
    let block = Prop::of(PropKind::Block);
    for top in Topping::ALL {
        let prop = block.topped(top);
        write(format!("top_{top:?}").to_lowercase(), &|low| {
            prop.model(low)
        });
    }
    for body in Body::ALL {
        let prop = block.bodied(body);
        write(format!("body_{body:?}").to_lowercase(), &|low| {
            prop.model(low)
        });
    }
    for litter in Litter::ALL {
        let prop = Prop { litter, ..block };
        write(format!("litter_{litter:?}").to_lowercase(), &|low| {
            prop.model(low)
        });
    }
    // Toppings on other things than blocks.
    for kind in [
        PropKind::Rock,
        PropKind::Jetty,
        PropKind::Raft,
        PropKind::Ruin,
        PropKind::IceBlock,
    ] {
        for top in [
            Topping::Grass,
            Topping::Snow,
            Topping::Sand,
            Topping::Leaves,
        ] {
            let prop = Prop::of(kind).topped(top);
            write(format!("{kind:?}_{top:?}"), &|low| prop.model(low));
        }
    }
    // A long one, a small one, and two that go on in each other.
    let sized = |x: f32, y: f32, z: f32| Prop {
        size: Vec3::new(x, y, z),
        ..block
    };
    let ends = |seed, left: bool| Prop {
        seed,
        join_left: !left,
        join_right: left,
        ..block
    };
    for (name, prop) in [
        ("top_long", sized(14.0, 1.0, 2.0)),
        ("top_small", sized(0.6, 0.5, 0.6)),
        ("top_left", ends(3, true)),
        ("top_right", ends(4, false)),
    ] {
        write(name.into(), &|low| prop.model(low));
    }
    for kind in FigureKind::ALL {
        write(format!("{kind:?}"), &|low| Figure::of(kind).model(low));
    }
    let dark = Vec3::new(0.24, 0.10, 0.055);
    let pale = Vec3::new(0.88, 0.58, 0.44);
    let (green, plum) = (Vec3::new(0.06, 0.26, 0.07), Vec3::new(0.24, 0.05, 0.30));
    let (red, cream) = (Vec3::new(0.60, 0.05, 0.04), Vec3::new(0.80, 0.70, 0.50));
    let (black, blond) = (Vec3::new(0.012, 0.009, 0.010), Vec3::new(0.72, 0.42, 0.10));
    let usual = Figure::of(FigureKind::Person);
    let looks = [
        (Hair::None, Hat::None, dark, black, red, false, 1.35),
        (
            Hair::Short,
            Hat::None,
            usual.color,
            usual.hair_color,
            green,
            true,
            1.0,
        ),
        (Hair::Long, Hat::None, pale, blond, plum, false, 0.9),
        (Hair::Tail, Hat::Straw, dark, black, cream, true, 0.95),
        (Hair::Curly, Hat::None, dark, black, green, false, 1.1),
        (Hair::Long, Hat::Pointed, pale, cream, plum, true, 1.0),
    ];
    let hero = usual.explorer();
    write("hero".into(), &|low| hero.model(low));
    for (index, (hair, hat, color, hair_color, shirt, sleeves, width)) in
        looks.into_iter().enumerate()
    {
        let hat_color = if hat == Hat::Pointed {
            plum
        } else {
            Vec3::new(0.80, 0.56, 0.20)
        };
        let bag = [Bag::None, Bag::Backpack, Bag::Satchel][index % 3];
        let figure = Figure {
            hair,
            hat,
            hat_color,
            color,
            hair_color,
            shirt,
            sleeves,
            width,
            bag,
            boots: index % 2 == 1,
            vest: index % 3 == 2,
            scarf: index == 4,
            eyes: [usual.eyes, green * 1.5, plum][index % 3],
            freckles: index == 2,
            ..usual
        };
        write(format!("person_{}", index + 1), &|low| figure.model(low));
    }
}
