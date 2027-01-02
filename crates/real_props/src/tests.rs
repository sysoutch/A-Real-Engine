use super::*;

fn corners(model: &Model) -> Vec<Vec3> {
    let places = real_engine::model::Model::clone(model);
    let mut all = Vec::new();
    for node in places.nodes.iter().filter(|node| node.mesh.is_some()) {
        let parent = node.parent.map(|parent| places.nodes[parent].transform);
        let place = parent.unwrap_or_default().matrix() * node.transform.matrix();
        let mesh = &places.meshes[node.mesh.unwrap()].1;
        assert!(!mesh.indices.is_empty(), "{}", node.name);
        assert!(mesh
            .indices
            .iter()
            .all(|index| (*index as usize) < mesh.vertices.len()));
        for vertex in &mesh.vertices {
            let normal = Vec3::from(vertex.normal);
            assert!(
                (normal.length() - 1.0).abs() < 0.02,
                "{} {normal}",
                node.name
            );
            all.push(place.transform_point3(vertex.position.into()));
        }
    }
    all
}

/// Both looks, usual and as odd as it gets: finite, about as large as asked for,
/// and with the same parts, because files are put together by them.
#[test]
fn every_thing_is_as_large_as_asked_for() {
    std::thread::scope(|scope| {
        for kinds in PropKind::ALL.chunks(5) {
            scope.spawn(|| kinds.iter().for_each(|kind| check(*kind)));
        }
    });
}

fn check(kind: PropKind) {
    let usual = Prop::of(kind);
    let covered = Prop {
        size: usual.size * Vec3::new(3.0, 1.0, 0.7),
        join_left: true,
        litter: Litter::Icicles,
        ..usual.topped(Topping::Leaves)
    };
    let old = Prop {
        broken: 1.0,
        wear: 1.0,
        moss: 1.0,
        filled: true,
        seed: 90,
        metal: false,
        ..usual
    };
    let odd = Prop {
        parts: 0,
        bands: 0,
        size: usual.size * Vec3::new(2.0, 0.5, 1.0),
        seed: u32::MAX,
        ..usual
    };
    let many = Prop {
        parts: 999,
        bands: 999,
        size: Vec3::splat(f32::NAN),
        open: 9.0,
        ..usual
    };
    let bodies = Body::ALL.map(|body| usual.bodied(body));
    let bodies = bodies.into_iter().filter(|_| kind == PropKind::Block);
    for prop in [usual, old, odd, many, covered].into_iter().chain(bodies) {
        let [full, low] = [false, true].map(|low| prop.model(low));
        let names = |model: &Model| -> Vec<String> {
            model.nodes.iter().map(|node| node.name.clone()).collect()
        };
        assert_eq!(names(&full), names(&low), "{kind:?}");
        for model in [&full, &low] {
            let points = corners(model);
            assert!(points.iter().all(|at| at.is_finite()), "{kind:?}");
            if prop != usual || Prop::opens(kind) {
                continue;
            }
            let low = points.iter().copied().fold(Vec3::MAX, Vec3::min);
            let high = points.iter().copied().fold(Vec3::MIN, Vec3::max);
            let most = (prop.size * 0.2).max(Vec3::splat(prop.size.max_element() * 0.06));
            let off = (high - low - prop.size).abs() / most;
            assert!(off.max_element() < 1.0, "{kind:?} {low} {high}");
        }
        // The simple shape is one. Walls and floors are flat in both looks, and only their
        // topping differs much.
        let count = |model: &Model| {
            model
                .meshes
                .iter()
                .map(|(_, mesh)| mesh.indices.len())
                .sum::<usize>()
        };
        let flat = matches!(kind, PropKind::Block | PropKind::Spikes);
        let most = if flat {
            count(&full) * 2
        } else {
            count(&full) / 2
        };
        assert!(count(&low) < most, "{kind:?} {:?}", prop.body);
    }
}

#[test]
fn hair_has_four_looks_and_stays_below_hats() {
    let usual = Figure::of(FigureKind::Person);
    let all = [
        Hair::Short,
        Hair::Long,
        Hair::Tail,
        Hair::Curly,
        Hair::Bob,
        Hair::Bun,
        Hair::Quiff,
    ];
    let count = |model: &Model| {
        model
            .meshes
            .iter()
            .map(|(_, mesh)| mesh.indices.len() / 3)
            .sum()
    };
    for hair in all {
        for hair_look in [
            HairLook::Cartoon,
            HairLook::Stylized,
            HairLook::Realistic,
            HairLook::LowPoly,
        ] {
            let figure = Figure {
                hair,
                hair_look,
                ..usual
            };
            let [full, low] = [false, true].map(|low| figure.model(low));
            let [many, few]: [usize; 2] = [&full, &low].map(count);
            println!("{hair:?} {hair_look:?}: {many} and {few} triangles");
            assert!(
                few < 11_000 && many < 90_000,
                "{hair:?} {hair_look:?} {many} {few}"
            );
            assert!(corners(&full).iter().all(|at| at.is_finite()));
        }
        // Nothing comes out at the top of a hat.
        let [bare, covered] = [Hair::None, hair].map(|hair| {
            let hat = Hat::Cap;
            let model = Figure { hair, hat, ..usual }.model(false);
            corners(&model)
                .iter()
                .fold(0.0f32, |high, at| high.max(at.y))
        });
        assert!((bare - covered).abs() < 0.01, "{hair:?} {bare} {covered}");
    }
}

#[test]
fn figures_have_bones_and_movements() {
    let hats = [Hat::Goggles, Hat::Cap, Hat::Straw, Hat::Pointed, Hat::None];
    let hair = [Hair::None, Hair::Short, Hair::Long, Hair::Tail, Hair::Curly];
    let beards = [
        Beard::Full,
        Beard::Long,
        Beard::Braided,
        Beard::Goatee,
        Beard::Sideburns,
    ];
    let person = Figure::of(FigureKind::Person);
    let people = hats
        .into_iter()
        .zip(hair)
        .enumerate()
        .map(|(index, (hat, hair))| Figure {
            hat,
            hair,
            beard: beards[index],
            width: 0.7 + index as f32 * 0.25,
            bag: [Bag::Backpack, Bag::Satchel, Bag::None][index % 3],
            boots: index % 2 == 0,
            vest: index % 3 != 1,
            scarf: index % 2 == 1,
            freckles: index % 2 == 1,
            sleeves: index % 2 == 1,
            ..person
        });
    let others = [FigureKind::Crab, FigureKind::Chaser, FigureKind::Horse].map(Figure::of);
    for figure in people.chain(others) {
        let [full, low] = [false, true].map(|low| figure.model(low));
        assert_eq!(full.meshes.len(), low.meshes.len());
        for model in [&full, &low] {
            let points = corners(model);
            assert!(points.iter().all(|at| at.is_finite()));
            let high = points.iter().fold(0.0f32, |high, at| high.max(at.y));
            assert!(
                high > figure.height * 0.85 && high < figure.height * 1.4,
                "{figure:?} {high}"
            );
            for (_, mesh) in &model.meshes {
                let skin = mesh.skin.as_ref().expect("bones");
                assert_eq!(skin.weights.len(), mesh.vertices.len());
                let sum = |weights: &real_engine::render::BoneWeights| {
                    weights.weights.iter().map(|part| *part as u32).sum::<u32>()
                };
                assert!(skin.weights.iter().all(|one| sum(one).abs_diff(65535) < 8));
            }
        }
        let names: Vec<&str> = full
            .animations
            .iter()
            .map(|(name, _)| name.as_str())
            .collect();
        let wanted: &[&str] = match figure.kind {
            FigureKind::Person => &[
                "Idle", "Walk", "Run", "Jump", "Cheer", "Sit", "Wave", "Swim", "Float", "Climb",
                "Ride",
            ],
            FigureKind::Crab => &["Idle", "Walk", "Snap"],
            FigureKind::Chaser => &[],
            FigureKind::Horse => &["Idle", "Walk", "Trot", "Gallop", "Graze", "Jump"],
        };
        assert!(wanted.iter().all(|name| names.contains(name)), "{names:?}");
    }
    let ball = Figure::of(FigureKind::Chaser);
    for part in ["Ball", "Face"] {
        assert!(!corners(&ball.part(part, false)).is_empty(), "{part}");
        for low in [false, true] {
            let file = ball.part(part, low).to_bytes().unwrap();
            assert!(Model::from_bytes(&file).is_ok(), "{part}");
        }
    }
}

fn app() -> App {
    let mut app = App::new();
    app.add_plugin(plugin);
    app
}

fn lid(app: &mut App) -> Vec<Quat> {
    let mut parts = app.world.query::<(&PropPart, &Transform)>();
    let moved = parts
        .iter(&app.world)
        .filter(|(part, _)| part.motion != Motion::Still);
    moved.map(|(_, place)| place.rotation).collect()
}

#[test]
fn a_lid_opens_at_once_in_the_editor_and_slowly_in_a_game() {
    let mut app = app();
    let chest = Prop::of(PropKind::Chest);
    let entity = app.world.spawn(chest).id();
    app.world.flush();
    let before = app.world.get::<Children>(entity).unwrap().to_vec();
    app.world
        .entity_mut(entity)
        .insert(Prop { open: 1.0, ..chest });
    app.world.flush();
    let open = lid(&mut app);
    assert!(open[0].angle_between(Quat::IDENTITY) > 1.0);
    // Only its lid moved, nothing was built anew.
    assert_eq!(app.world.get::<Children>(entity).unwrap().to_vec(), before);
    app.tick(0.1);
    app.world.entity_mut(entity).insert(chest);
    app.tick(0.1);
    let part = lid(&mut app)[0].angle_between(Quat::IDENTITY);
    assert!(part > 0.5, "{part}");
    (0..20).for_each(|_| app.tick(0.1));
    assert!(lid(&mut app)[0].angle_between(Quat::IDENTITY) < 1e-3);
}

/// Pulling at a slider makes a new thing with every step.
#[test]
fn meshes_are_used_again() {
    let mut app = app();
    let entity = app.world.spawn(Prop::of(PropKind::Coin)).id();
    for step in 0..90 {
        let size = Vec3::splat(0.5 + step as f32 * 0.01);
        app.world.entity_mut(entity).insert(Prop {
            size,
            ..Prop::of(PropKind::Coin)
        });
        app.world.flush();
    }
    let store = app.world.resource::<Store>();
    assert!(store.known.len() <= SPARE, "{}", store.known.len());
    let shown = app.world.query::<&MeshRenderer>().iter(&app.world).count();
    assert_eq!(shown, 1);
}

/// How much of the surface has each color, without how light it is.
fn shares(mesh: &Mesh, indices: &[u32]) -> std::collections::BTreeMap<[u8; 3], f32> {
    let mut shares = std::collections::BTreeMap::new();
    let mut whole = 0.0;
    for three in indices.as_chunks::<3>().0 {
        let three = [0, 1, 2].map(|at| mesh.vertices[three[at] as usize]);
        let [a, b, c] = three.map(|one| Vec3::from(one.position));
        let area = (b - a).cross(c - a).length();
        let color = three
            .iter()
            .map(|one| Vec3::from([0, 1, 2].map(|part| one.color[part] as f32)))
            .sum::<Vec3>();
        let color = (color / color.max_element().max(1.0) * 4.0).round();
        *shares
            .entry(color.to_array().map(|part| part as u8))
            .or_insert(0.0) += area;
        whole += area;
    }
    shares.values_mut().for_each(|share| *share /= whole);
    shares
}

/// The stripe of a drum is there from near and far: in the simple shape, and in the
/// versions that the renderer makes of the fine one.
#[test]
fn a_drum_keeps_its_stripe_from_afar() {
    let drum = Prop::of(PropKind::Drum);
    // Stripe or not, without how light it is: the paint is blue, and the stripe is not.
    let stripe = |mesh: &Mesh, indices: &[u32]| -> f32 {
        let shares = shares(mesh, indices).into_iter();
        let striped = shares.filter(|(color, _)| color[0] >= color[2]);
        striped.map(|(_, share)| share).sum()
    };
    for (bands, parts) in [(2, 1), (0, 1), (4, 1), (2, 0)] {
        let pieces = build::pieces(&Prop {
            bands,
            parts,
            ..drum
        });
        let paint = shape::Skin::Paint as usize;
        let (full, plain) = (&pieces[0].meshes[paint], &pieces[0].plain[paint]);
        let own = stripe(full, &full.indices);
        assert_eq!(own > 0.05, parts > 0, "{own}");
        let steps = real_engine::render::simpler_versions(full);
        assert!(steps.len() > 1, "{bands} ribs");
        for (indices, _) in &steps {
            let now = stripe(full, indices);
            assert!((now - own).abs() <= own * 0.1, "{bands} ribs: {own} {now}");
        }
        let now = stripe(plain, &plain.indices);
        assert!((now - own).abs() < 0.06, "{bands} ribs, plain: {own} {now}");
        assert!(plain.indices.len() * 4 < full.indices.len());
        assert!(steps[1].0.len() * 8 < full.indices.len());
    }
}

#[test]
fn a_domino_keeps_its_dots_from_afar() {
    let pieces = build::pieces(&Prop::of(PropKind::Domino));
    let paint = &pieces[0].meshes[Skin::Paint as usize];
    let own = shares(paint, &paint.indices);
    let steps = real_engine::render::simpler_versions(paint);
    for (indices, _) in &steps[..2] {
        let now = shares(paint, indices);
        for (color, share) in &own {
            let now = now.get(color).copied().unwrap_or(0.0);
            assert!((now - share).abs() < 0.03, "{color:?}: {share} {now}");
        }
    }
}

/// Prints the triangles of all kinds in every version, and how many percent of their
/// surface have another color than up close.
/// `cargo quick -p real_props versions_of_all_kinds -- --ignored --nocapture`
#[test]
#[ignore = "only prints"]
fn versions_of_all_kinds() {
    for kind in PropKind::ALL {
        let prop = Prop::of(kind);
        for piece in build::pieces(&prop) {
            for (skin, (full, plain)) in piece.meshes.iter().zip(&piece.plain).enumerate() {
                if full.indices.is_empty() {
                    continue;
                }
                let own = shares(full, &full.indices);
                let off = |mesh: &Mesh, indices: &[u32]| {
                    let other = shares(mesh, indices);
                    let keys = own.keys().chain(other.keys());
                    let keys: std::collections::BTreeSet<_> = keys.collect();
                    let share = |of: &std::collections::BTreeMap<[u8; 3], f32>, key| {
                        of.get(key).copied().unwrap_or(0.0)
                    };
                    let sum: f32 = keys
                        .into_iter()
                        .map(|key| (share(&own, key) - share(&other, key)).abs())
                        .sum();
                    sum * 50.0
                };
                let steps: Vec<String> = real_engine::render::simpler_versions(full)
                    .iter()
                    .map(|(indices, error)| {
                        format!(
                            "{} ({:.0}%, {error:.4})",
                            indices.len() / 3,
                            off(full, indices)
                        )
                    })
                    .collect();
                println!(
                    "{kind:?} {} {:?} | {} | {} | {} ({:.0}%)",
                    piece.name,
                    shape::ALL[skin],
                    full.indices.len() / 3,
                    steps.join(", "),
                    plain.indices.len() / 3,
                    off(plain, &plain.indices),
                );
            }
        }
    }
}
