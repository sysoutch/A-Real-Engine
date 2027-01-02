use glam::{Mat4, Quat, Vec3};

use super::*;

fn block(size: Vec3, at: Vec3) -> Part {
    Part::new(Mesh::cuboid(size), 0).at(Mat4::from_translation(at))
}

fn volume(mesh: &Mesh) -> f32 {
    let corner = |index: u32| Vec3::from(mesh.vertices[index as usize].position);
    let all = mesh.indices.as_chunks::<3>().0.iter().map(|three| {
        let [a, b, c] = [three[0], three[1], three[2]].map(corner);
        a.dot(b.cross(c)) / 6.0
    });
    all.sum()
}

fn area(mesh: &Mesh) -> f32 {
    let corner = |index: u32| Vec3::from(mesh.vertices[index as usize].position);
    let all = mesh.indices.as_chunks::<3>().0.iter().map(|three| {
        let [a, b, c] = [three[0], three[1], three[2]].map(corner);
        (b - a).cross(c - a).length() * 0.5
    });
    all.sum()
}

fn is_close(a: f32, b: f32) -> bool {
    (a / b - 1.0).abs() < 1e-3
}

#[test]
fn crossing_boxes_become_one_closed_shape() {
    let long = block(Vec3::new(3.0, 1.0, 1.0), Vec3::ZERO);
    let tall = block(Vec3::new(1.0, 3.0, 0.8), Vec3::ZERO);
    let parts = [long.clone(), tall];
    let (meshes, report) = clean_up(&parts, &CleanUp::exact());
    assert_eq!((meshes.len(), report.before.draws), (1, 2));
    assert_eq!(report.open_edges, 0, "{report:?}");
    let mesh = &meshes[0].mesh;
    assert!(is_close(volume(mesh), 3.0 + 1.6), "{}", volume(mesh));
    // The long one lost two patches, the tall one has only its ends left.
    let outside = 14.0 - 2.0 * 0.8 + 2.0 * (0.8 + 3.6);
    assert!(is_close(area(mesh), outside), "{} {outside}", area(mesh));
    // The same once more, to the last digit.
    let (again, _) = clean_up(&parts, &CleanUp::exact());
    assert_eq!(again[0].mesh.indices, mesh.indices);
    let bytes = |mesh: &Mesh| bytemuck::cast_slice::<_, u8>(&mesh.vertices).to_vec();
    assert_eq!(bytes(&again[0].mesh), bytes(mesh));

    // Slanted, so that no line fits a grid.
    let turn = Quat::from_euler(glam::EulerRot::XYZ, 0.4, 0.7, 0.3);
    let slanted = Part::new(Mesh::cuboid(Vec3::splat(1.3)), 0).at(Mat4::from_rotation_translation(
        turn,
        Vec3::new(0.9, 0.4, 0.2),
    ));
    let (meshes, report) = clean_up(&[long, slanted], &CleanUp::exact());
    assert_eq!(report.open_edges, 0, "{report:?}");
    let sum = volume(&meshes[0].mesh);
    assert!(sum > 3.0 && sum < 3.0 + 1.3f32.powi(3) - 0.3, "{sum}");
}

#[test]
fn round_things_that_cross_stay_closed() {
    let ball = Part::new(Mesh::icosphere(1.0, 3), 0);
    let post = Part::new(Mesh::cylinder(0.4, 4.0), 0)
        .at(Mat4::from_rotation_z(0.3) * Mat4::from_translation(Vec3::X * 0.2));
    let whole = volume(&ball.mesh) + volume(&post.mesh);
    let (meshes, report) = clean_up(&[ball, post], &CleanUp::exact());
    assert_eq!(report.open_edges, 0, "{report:?}");
    let sum = volume(&meshes[0].mesh);
    // About two meters of the post are inside of the ball.
    let gone = whole - sum;
    assert!(gone > 0.8 && gone < 1.05, "{gone} {report:?}");
}

#[test]
fn a_box_inside_of_another_goes_but_not_behind_glass() {
    let small = block(Vec3::ONE, Vec3::ZERO);
    let mut large = block(Vec3::splat(2.0), Vec3::ZERO);
    large.material = 1;
    for options in [CleanUp::light(), CleanUp::exact()] {
        let (meshes, report) = clean_up(&[small.clone(), large.clone()], &options);
        assert_eq!((meshes.len(), report.buried), (1, 12));
        assert_eq!(meshes[0].material, 1);
        assert_eq!(report.after.triangles, 12);
        large.see_through = true;
        let (meshes, report) = clean_up(&[small.clone(), large.clone()], &options);
        assert_eq!((meshes.len(), report.buried), (2, 0));
        large.see_through = false;
    }
}

#[test]
fn an_open_plane_and_a_room_stay() {
    let plane = Part::new(Mesh::plane(2.0, 1), 0);
    // Seen from inside, as rooms are.
    let mut room = Mesh::cuboid(Vec3::splat(3.0));
    for three in room.indices.as_chunks_mut::<3>().0 {
        three.swap(1, 2);
    }
    let room = Part::new(room, 1);
    for options in [CleanUp::light(), CleanUp::exact()] {
        let (_, report) = clean_up(&[plane.clone(), room.clone()], &options);
        assert_eq!(report.after.triangles, 14, "{report:?}");
    }
}

#[test]
fn an_inside_out_box_is_turned_around() {
    let long = block(Vec3::new(3.0, 1.0, 1.0), Vec3::ZERO);
    let mut tall = block(Vec3::new(1.0, 3.0, 0.8), Vec3::ZERO);
    for three in tall.mesh.indices.as_chunks_mut::<3>().0 {
        three.swap(1, 2);
    }
    let options = CleanUp {
        turn: true,
        ..CleanUp::exact()
    };
    let (meshes, report) = clean_up(&[long, tall], &options);
    assert_eq!((report.turned, report.open_edges), (1, 0));
    assert!(is_close(volume(&meshes[0].mesh), 4.6));
}

#[test]
fn corners_on_an_edge_are_put_into_it() {
    // One large square beside two small ones.
    let square = |size: [f32; 2], at: [f32; 2]| {
        let mut mesh = Mesh::plane(1.0, 1);
        for vertex in &mut mesh.vertices {
            vertex.position[0] = vertex.position[0] * size[0] + at[0];
            vertex.position[2] = vertex.position[2] * size[1] + at[1];
        }
        Part::new(mesh, 0)
    };
    let parts = [
        square([1.0, 2.0], [0.0, 0.0]),
        square([1.0, 1.0], [1.0, 0.5]),
        square([1.0, 1.0], [1.0, -0.5]),
    ];
    let options = CleanUp {
        edges: true,
        inner: false,
        ..CleanUp::light()
    };
    let (meshes, report) = clean_up(&parts, &options);
    assert_eq!(report.joints, 1);
    assert_eq!(report.after.triangles, 7);
    // Around the outside: 2 + 1, and 1 + 1 + 1 + 1 on the other side.
    assert_eq!(report.open_edges, 7);
    assert!(is_close(area(&meshes[0].mesh), 4.0));
}

#[test]
fn what_is_there_twice_or_has_no_size_goes() {
    let mut mesh = Mesh::cuboid(Vec3::ONE);
    let first = mesh.indices.clone();
    mesh.indices.extend(first);
    mesh.indices.extend([0, 0, 1, 2, 2, 2]);
    let (mesh, report) = clean_mesh(mesh, &CleanUp::light());
    assert_eq!((report.useless, mesh.indices.len()), (14, 36));
    // Hard edges stay hard.
    assert_eq!(mesh.vertices.len(), 24);
}

#[test]
fn boxes_that_touch_lose_the_wall_between_them() {
    let left = block(Vec3::ONE, Vec3::ZERO);
    let right = block(Vec3::new(1.0, 0.5, 0.5), Vec3::X);
    let (meshes, report) = clean_up(&[left, right], &CleanUp::exact());
    assert_eq!(report.open_edges, 0, "{report:?}");
    assert!(is_close(volume(&meshes[0].mesh), 1.25));
    assert!(is_close(area(&meshes[0].mesh), 6.0 + 2.0));
}

#[test]
fn a_cut_closes_both_halves() {
    let pipe = Mesh::ring(1.0, 0.3, [32, 16]);
    let whole = volume(&pipe);
    // Through the ring lengthwise: two rings as caps, each with a hole.
    for (normal, share) in [
        (Vec3::Z, 0.5),
        (Vec3::X, 0.5),
        (Vec3::new(0.3, 1.0, 0.2), 0.5),
    ] {
        let halves = split(&pipe, Vec3::ZERO, normal);
        for half in halves {
            assert!(!half.is_open);
            let mesh = half.whole();
            let shape = clean_mesh(
                mesh.clone(),
                &CleanUp {
                    inner: false,
                    edges: true,
                    ..CleanUp::light()
                },
            );
            assert_eq!(shape.1.open_edges, 0, "{normal}");
            assert!((volume(&mesh) / whole - share).abs() < 0.01, "{normal}");
        }
    }
    let [above, below] = split(&Mesh::cuboid(Vec3::ONE), Vec3::Y * 0.25, Vec3::Y);
    assert!(is_close(volume(&above.whole()), 0.25));
    assert!(is_close(volume(&below.whole()), 0.75));
    // An open plane has nothing to close.
    let [left, _] = split(&Mesh::plane(1.0, 1), Vec3::ZERO, Vec3::X);
    assert!(left.cap.indices.is_empty() && left.is_open);
}

/// Parts thrown together, as a generator might do it.
fn heap(seed: u32, count: u32) -> Vec<Part> {
    let mut state = seed.wrapping_mul(0x9E37_79B9) | 1;
    let mut roll = move || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        (state >> 8) as f32 / (1 << 24) as f32
    };
    let parts = (0..count).map(|index| {
        let mesh = match index % 3 {
            0 => Mesh::cuboid(Vec3::new(1.0 + roll(), 0.4 + roll(), 0.3 + roll())),
            1 => Mesh::cylinder(0.2 + roll() * 0.4, 1.0 + roll() * 2.0),
            _ => Mesh::icosphere(0.5 + roll() * 0.4, 2),
        };
        let turn = Quat::from_euler(
            glam::EulerRot::XYZ,
            roll() * 6.0,
            roll() * 6.0,
            roll() * 6.0,
        );
        let at = (Vec3::new(roll(), roll(), roll()) - 0.5) * 1.6;
        Part::new(mesh, index % 2).at(Mat4::from_rotation_translation(turn, at))
    });
    parts.collect()
}

/// Says for places whether they are inside of closed parts.
fn inside(parts: &[Part]) -> impl Fn(Vec3) -> bool {
    let mut shape = shape::Shape::new(parts, true, true);
    weld::corners(&mut shape, 1e-4);
    shape.remove_useless(1e-9);
    let tree = tree::Tree::new(&shape, &vec![true; shape.faces.len()]);
    move |place| tree.is_inside(place.as_dvec3())
}

#[test]
fn any_heap_of_parts_gets_closed_and_keeps_its_shape() {
    for seed in 1..=40 {
        let parts = heap(seed, 5);
        let (meshes, report) = clean_up(&parts, &CleanUp::exact());
        assert_eq!(report.open_edges, 0, "{seed}: {report:?}");
        assert_eq!(report.after.draws, 2);
        let cleaned = meshes.into_iter().map(|cleaned| Part::new(cleaned.mesh, 0));
        let cleaned: Vec<Part> = cleaned.collect();
        let (old, new) = (inside(&parts), inside(&cleaned));
        let mut wrong = 0;
        for step in 0..3000 {
            let share = |by: f32| (step as f32 * by).fract() * 3.0 - 1.5;
            let place = Vec3::new(share(0.819_172_5), share(0.671_043_6), share(0.549_700_5));
            wrong += (old(place) != new(place)) as u32;
        }
        // Places on the surface itself can be either.
        assert!(wrong <= 2, "{seed}: {wrong}");
    }
}

/// How far it is to the first triangle that is looked at from the front, and
/// where the light thinks that it looks to.
fn first_hit(parts: &[&Mesh], from: Vec3, way: Vec3) -> (f32, Vec3) {
    let mut nearest = (f32::INFINITY, Vec3::ZERO);
    for mesh in parts {
        for three in mesh.indices.as_chunks::<3>().0 {
            let [a, b, c] = [three[0], three[1], three[2]]
                .map(|index| Vec3::from(mesh.vertices[index as usize].position));
            let (right, up) = (b - a, c - a);
            let across = way.cross(up);
            let front = right.dot(across);
            if front < 1e-9 {
                continue;
            }
            let x = (from - a).dot(across) / front;
            let turned = (from - a).cross(right);
            let y = way.dot(turned) / front;
            let far = up.dot(turned) / front;
            if x >= 0.0 && y >= 0.0 && x + y <= 1.0 && far > 0.0 && far < nearest.0 {
                let [a, b, c] = [three[0], three[1], three[2]]
                    .map(|index| Vec3::from(mesh.vertices[index as usize].normal));
                let normal = a * (1.0 - x - y) + b * x + c * y;
                nearest = (far, normal.normalize_or_zero());
            }
        }
    }
    nearest
}

#[test]
fn corners_are_shared_where_no_picture_needs_them_apart() {
    let mut ball = Part::new(Mesh::sphere(1.0), 0);
    let count = |part: &Part| clean_up(std::slice::from_ref(part), &CleanUp::light()).1;
    let pictured = count(&ball).after;
    ball = ball.covered_with(&Material::lit(glam::Vec4::ONE));
    let (meshes, report) = clean_up(&[ball], &CleanUp::light());
    let plain = report.after;
    assert_eq!(plain.triangles, pictured.triangles);
    // Not one place is there twice.
    let places = meshes[0].mesh.vertices.iter();
    let places = places.map(|vertex| vertex.position.map(f32::to_bits));
    let places: std::collections::HashSet<_> = places.collect();
    assert_eq!(plain.vertices, places.len());
    assert!(pictured.vertices > plain.vertices);
}

#[test]
fn a_mast_ends_just_below_the_deck() {
    let hull = block(Vec3::new(4.0, 2.0, 4.0), Vec3::ZERO);
    let mast = Part::new(Mesh::cylinder(0.2, 5.0), 1).at(Mat4::from_translation(Vec3::Y * 1.8));
    let whole = CleanUp {
        cut: false,
        edges: false,
        ..CleanUp::light()
    };
    let (meshes, report) = clean_up(&[hull.clone(), mast.clone()], &whole);
    assert!(report.shortened > 10, "{report:?}");
    assert!(report.after.triangles < report.before.triangles);
    let lowest = meshes[1]
        .mesh
        .vertices
        .iter()
        .map(|vertex| vertex.position[1]);
    let lowest = lowest.fold(f32::INFINITY, f32::min);
    assert!(lowest < 1.0 && lowest > 0.98, "{lowest}");

    // With cuts, the deck gets a hole that has the same corners as the mast.
    let (meshes, report) = work(&[hull, mast], &CleanUp::light());
    assert_eq!(report.open_edges, 0, "{report:?}");
    let ring = |mesh: &Mesh| {
        let places = mesh.vertices.iter().map(|vertex| vertex.position);
        let ring = places.filter(|at| at[1] == 1.0 && at[0].hypot(at[2]) < 0.3);
        let ring: std::collections::BTreeSet<_> = ring.map(|at| at.map(f32::to_bits)).collect();
        ring
    };
    let (deck, mast) = (ring(&meshes[0].mesh), ring(&meshes[1].mesh));
    assert!(mast.len() > 10 && deck == mast, "{deck:?} {mast:?}");
}

#[test]
fn needless_corners_go_again() {
    // The cut goes through many triangles that lie in one plane.
    let floor = Part::new(Mesh::plane(4.0, 1), 0);
    let wall = block(Vec3::new(3.0, 1.0, 0.1), Vec3::ZERO);
    let (_, report) = clean_up(&[floor, wall], &CleanUp::exact());
    // A hole with four corners in a square of four, and the upper and lower
    // half of a box around it.
    assert!(report.after.triangles <= 8 + 10 + 10, "{report:?}");
}

#[test]
fn a_heap_looks_the_same_from_everywhere() {
    let whole = CleanUp {
        cut: false,
        edges: false,
        ..CleanUp::light()
    };
    for options in [whole, CleanUp::light()] {
        looks_the_same(&options);
    }
}

fn looks_the_same(options: &CleanUp) {
    let mut shortened = 0;
    for seed in 1..=20 {
        let parts = heap(seed, 5);
        let old: Vec<Mesh> = (parts.iter())
            .flat_map(|part| {
                clean_up(
                    std::slice::from_ref(part),
                    &CleanUp {
                        inner: false,
                        cut: false,
                        edges: false,
                        ..CleanUp::light()
                    },
                )
                .0
            })
            .map(|cleaned| cleaned.mesh)
            .collect();
        let (new, report) = work(&parts, options);
        shortened += report.shortened;
        let old: Vec<&Mesh> = old.iter().collect();
        let new: Vec<&Mesh> = new.iter().map(|cleaned| &cleaned.mesh).collect();
        let (mut wrong, mut dark) = (0, 0);
        for step in 1..=600 {
            let share = |by: f32| (step as f32 * by).fract() * 2.0 - 1.0;
            let (turn, up) = (share(0.819_172_5) * 3.2, share(0.671_043_6));
            let side = (1.0 - up * up).sqrt();
            let from = Vec3::new(turn.cos() * side, up, turn.sin() * side) * 6.0;
            let to = Vec3::new(share(0.549_700_5), share(0.324_7), share(0.713_9));
            let way = (to - from).normalize();
            let ((old, there), (new, here)) =
                (first_hit(&old, from, way), first_hit(&new, from, way));
            wrong += (old != new && (old - new).abs() > 2e-3) as u32;
            dark += (there.dot(here) < 0.98 && there != here) as u32;
        }
        assert_eq!(wrong, 0, "{seed}: {report:?}");
        // Right at an edge it can be either side.
        assert!(dark <= 2, "{seed}: {dark}");
    }
    assert!(shortened > 200 || options.cut, "{shortened}");
}

#[test]
fn a_closed_room_loses_what_is_in_it() {
    let mut parts: Vec<Part> = Vec::new();
    for out in [Vec3::X, Vec3::Y, Vec3::Z] {
        for side in [-1.0, 1.0] {
            parts.push(block(Vec3::splat(4.4) - out * 4.0, out * side * 2.0));
        }
    }
    parts.push(Part::new(Mesh::icosphere(0.5, 1), 0));
    for options in [CleanUp::exact(), CleanUp::light()] {
        let (meshes, report) = clean_up(&parts, &options);
        assert!(is_close(
            volume(&clean_mesh(meshes[0].mesh.clone(), &CleanUp::exact()).0),
            4.4f32.powi(3)
        ));
        assert!(report.buried > 80, "{report:?}");
    }
    // A door in one wall, and everything stays.
    parts[1] = block(Vec3::new(0.4, 4.4, 1.4), Vec3::new(2.0, 0.0, 1.5));
    let (_, report) = clean_up(&parts, &CleanUp::light());
    assert!(report.after.triangles > 80, "{report:?}");
}

#[test]
fn spokes_stay_flat_where_they_meet_a_round_hub() {
    let hub = Mat4::from_scale(Vec3::new(0.6, 1.0, 1.0));
    for step in 0..40 {
        let mut parts = vec![Part::new(Mesh::icosphere(0.045, 2), 0).at(hub)];
        for spoke in 0..5 {
            let turn = Quat::from_rotation_x(step as f32 * 0.07 + spoke as f32 * 1.2566);
            let place = Mat4::from_rotation_translation(turn, turn * (Vec3::Y * 0.09));
            parts.push(Part::new(Mesh::cuboid(Vec3::new(0.02, 0.18, 0.04)), 0).at(place));
        }
        let mesh = &work(&parts, &CleanUp::light()).0[0].mesh;
        for three in mesh.indices.as_chunks::<3>().0 {
            let [a, b, c] = [three[0], three[1], three[2]].map(|i| mesh.vertices[i as usize]);
            let [x, y, z] = [a, b, c].map(|corner| Vec3::from(corner.position));
            let across = (y - x).cross(z - x);
            let longest = x.distance(y).max(y.distance(z)).max(z.distance(x));
            if across.length() < longest * 1e-3 {
                continue;
            }
            for corner in [a, b, c] {
                let light = across.normalize().dot(corner.normal.into());
                assert!(light > 0.8, "{step}: {light} {x} {y} {z}");
            }
        }
    }
}

#[test]
fn a_game_gets_no_cuts_that_cost_too_much() {
    // A grid of rods, which all go through each other.
    let mut parts = Vec::new();
    for rod in 0..14 {
        let at = rod as f32 * 0.15 - 1.0;
        parts.push(block(Vec3::new(2.2, 0.05, 0.05), Vec3::Z * at));
        parts.push(block(Vec3::new(0.05, 0.06, 2.2), Vec3::X * at));
    }
    let (_, game) = clean_up(&parts, &CleanUp::light());
    let (_, exact) = clean_up(&parts, &CleanUp::exact());
    assert!(game.left_whole && !exact.left_whole);
    assert!(game.after.triangles <= game.before.triangles);
    assert!(
        exact.after.triangles as f32 > game.before.triangles as f32 * MOST_FOR_CUTS + FREE_FOR_CUTS
    );
}
