//! What the flying game is made of: the plane, rings to fly through, islands
//! to look at, and the gauges.

use std::f32::consts::FRAC_PI_2;

use real_engine::glam::EulerRot;
use real_engine::prelude::*;

use super::build::Build;
use super::looks::Look;
use super::scene::{light, Object};

/// How wide a ring is that a plane fits through.
pub const RING: f32 = 17.0;
/// How far a ring is turned towards the camera in 2D, where one would only see
/// its edge.
const RING_TURN_2D: f32 = 1.05;
/// The body of a 2D plane: its size, and how high its middle is.
const PLANE_2D: [f32; 3] = [6.4, 1.0, 1.1];
/// The rock that islands are made of, as `ROCKS` in `real_runtime` has it.
const HILL: &str = "flat rock";

impl Build<'_> {
    /// The plane of the player. `hangar.lua` changes it.
    pub fn airplane(&mut self, at: [f32; 2]) -> usize {
        let flat = self.flat();
        let sound = "(sound: \"propeller\", looping: true, volume: 0)";
        let plane = Object::new("Player")
            .at(self.spot(at))
            .part("PlanePhysics", "()")
            .part("AudioSource", sound);
        if !flat {
            let plane = plane
                .part("RigidBody", "()")
                .part("Airplane", "()")
                .part("TireMarks", "(width: 0.16)")
                .part("Presence", "(radius: 3)")
                .script("plane", &[])
                .script("hangar", &[]);
            return self.scene.add(plane);
        }
        let [long, tall, middle] = PLANE_2D;
        let plane = plane
            .part("Dimension", "D2")
            .part("RigidBody", "()")
            .part(
                "Collider",
                format!("(shape: Box(size: ({long}, {tall}, 1.0)), offset: (0, {middle}, 0))"),
            )
            .script("plane", &[("two_d", true.into())])
            .script("hangar", &[("two_d", true.into())]);
        let plane = self.scene.add(plane);
        // It flies to the right, and models look to negative Z.
        let shown = Object::new("Airplane")
            .rotation(Quat::from_rotation_y(-FRAC_PI_2))
            .part("Airplane", "(solid: false)")
            .inside(plane);
        self.scene.add(shown);
        // Sprites need no light, but a plane does.
        let sun = Object::new("Sun")
            .rotation(Quat::from_euler(EulerRot::XYZ, -0.9, -0.5, 0.0))
            .part("DirectionalLight", "()");
        self.scene.add(sun);
        plane
    }

    /// A box in the air, between two heights.
    pub fn raised(&mut self, name: &str, look: Look, at: [f32; 2], wide: f32, up: [f32; 2]) {
        let raised = Object::new(name)
            .at(self.spot(at) + Vec3::Y * (up[0] + up[1]) * 0.5)
            .scale(wide, up[1] - up[0], wide);
        let raised = self.mesh(raised, "cube", look).part("Collider", "()");
        self.scene.add(raised);
    }

    /// A plane that only stands there.
    pub fn parked(&mut self, kind: &str, at: [f32; 2], turn: f32) {
        let plane = Object::new("Parked plane")
            .at(self.spot(at))
            .rotation(Quat::from_rotation_y(turn.to_radians()))
            .part("Airplane", format!("(kind: {kind})"));
        self.scene.add(plane);
    }

    /// A ring in the air, `high` above the sea. `turn` is where one flies through
    /// it to, in degrees to the right from straight ahead.
    pub fn ring(&mut self, at: [f32; 2], high: f32, turn: f32) {
        let flat = self.flat();
        let place = match flat {
            true => self.spot([at[0], high]),
            false => self.spot(at) + Vec3::Y * high,
        };
        // Only what is inside of the ring counts, and it is a little generous.
        let size = RING * 0.86;
        let shape = match flat {
            true => format!("(size: (2.0, {size}, 1.0))"),
            false => format!("(size: ({size}, {size}, 3.0))"),
        };
        let ring = Object::new("Ring")
            .at(place)
            .part("Collider", format!("(shape: Box{shape}, sensor: true)"))
            .script("pickup", &[("turn_speed", 0.0.into())]);
        let ring = match flat {
            true => ring.part("Dimension", "D2"),
            false => ring.rotation(Quat::from_rotation_y(-turn.to_radians())),
        };
        let ring = self.scene.add(ring);
        let shown = Object::new("Hoop").scale(RING, RING, RING);
        let shown = match flat {
            true => shown.rotation(Quat::from_rotation_y(RING_TURN_2D)),
            false => shown,
        };
        let shown = self.mesh(shown, "ring", Look::Hoop);
        self.scene.add(shown.inside(ring));
    }

    /// An island with a beach, a hill and firs. `size` is about its radius.
    /// `turn` in degrees lets two of them look different.
    pub fn hill_island(&mut self, at: [f32; 2], size: f32, turn: f32) {
        self.rock_island(self.spot(at), size, turn, true);
    }

    /// The same around a place in the sea. One that is only looked at is not solid.
    pub(super) fn rock_island(&mut self, foot: Vec3, size: f32, turn: f32, solid: bool) {
        let turned = Quat::from_rotation_y(turn.to_radians());
        let rock = real_runtime::ROCKS.iter().find(|rock| rock.0 == HILL);
        let (_, usual, seed) = *rock.expect("the engine has this rock");
        let hill = Mesh::rock(usual, seed, 4);
        // Taller than the rock, and a part of it is below the water.
        let scale = Vec3::new(size, size * 1.25, size);
        let place = foot - Vec3::Y * size * 0.12;
        let beach = Object::new("Beach")
            .at(foot - Vec3::Y * size * 0.1)
            .rotation(turned)
            .scale(size * 2.7, size * 0.24, size * 2.2);
        let beach = self.mesh(beach, "sphere", Look::Sand);
        match solid {
            true => {
                self.scene.add(beach.part("MeshCollider", "()"));
            }
            false => self.decorate(beach),
        }
        let shown = Object::new("Island")
            .at(place)
            .rotation(turned)
            .scale(scale.x, scale.y, scale.z);
        let shown = self.mesh(shown, HILL, Look::Hill);
        match solid {
            true => {
                self.scene.add(shown.part("MeshCollider", "()"));
            }
            false => self.decorate(shown),
        }
        // Firs all over it, where it is not too steep.
        let count = (size * 0.45) as u32 + 4;
        for fir in 0..count {
            // The golden angle never repeats a place.
            let along = (fir as f32 + 0.6) / count as f32;
            let (sin, cos) = (fir as f32 * 2.399_963).sin_cos();
            let on = Vec3::new(cos * usual.x, 0.0, sin * usual.z) * along.sqrt() * 0.42;
            let Some((high, steep)) = height_on(&hill, on) else {
                continue;
            };
            if steep < 0.55 {
                continue;
            }
            let at = place + turned * (on.with_y(high) * scale) - Vec3::Y * 0.3;
            // Not larger than the island can carry.
            let tall = (size * 0.2).min(5.0) + 4.0 * (fir as f32 * 0.618_034).fract();
            let seed = fir % 4 + 1;
            let fir = Object::new("Fir")
                .at(at)
                .rotation(Quat::from_rotation_y(fir as f32))
                .part(
                    "Plant",
                    format!(
                        "(kind: Fir, seed: {seed}, height: {tall:.1}, width: {:.1})",
                        tall * 0.55
                    ),
                );
            self.decorate(fir);
        }
    }

    /// A needle of rock in the sea.
    pub fn sea_stack(&mut self, at: [f32; 2], size: f32, turn: f32) {
        let rock = Object::new("Sea stack")
            .at(self.spot(at) + Vec3::Y * size * 0.55)
            .rotation(Quat::from_rotation_y(turn.to_radians()))
            .scale(size, size, size);
        let rock = self.mesh(rock, "tall rock", Look::Stone);
        let rock = rock.part("MeshCollider", "()");
        self.scene.add(rock);
    }

    /// The water of a 2D world seen from the side, with a brighter line on top.
    pub fn sea_2d(&mut self, from: f32, to: f32) {
        const DEEP: f32 = 40.0;
        const TOP: f32 = -0.6;
        /// In front of the islands, which stand in it.
        const LAYER: f32 = 2.0;
        let (middle, wide) = ((from + to) * 0.5, to - from);
        for (name, looks, tall, layer) in [
            ("Sea", "(0.03, 0.22, 0.38, 0.86)", DEEP, LAYER),
            ("Surf", "(0.75, 0.92, 0.96, 0.7)", 0.22, LAYER + 0.1),
        ] {
            let sea = Object::new(name)
                .at(Vec3::new(middle, TOP - tall * 0.5, layer))
                .part(
                    "Sprite",
                    format!("(size: ({wide}, {tall}), color: {looks})"),
                );
            self.decorate(sea);
        }
    }

    /// A hangar with a tower, beside the runway of the 3D world.
    pub fn airport(&mut self) {
        self.solid("Hangar", Look::White, [-32.0, 14.0], [14.0, 20.0], 7.0);
        self.solid("Door", Look::Dark, [-24.9, 14.0], [0.3, 15.0], 5.4);
        self.solid("Tower", Look::White, [-32.0, 34.0], [5.0, 5.0], 12.0);
        self.raised("Lookout", Look::Glass, [-32.0, 34.0], 6.6, [12.0, 14.6]);
        self.raised("Roof", Look::Target, [-32.0, 34.0], 7.4, [14.6, 15.2]);
        let mut part = |name: &str, look, at: [f32; 3], size: [f32; 3]| {
            self.slab(name, look, at.into(), size.into(), false);
        };
        // The roof of the hangar, and stripes above its door.
        part(
            "Roof",
            Look::Target,
            [-32.0, 7.25, -14.0],
            [15.2, 0.5, 21.2],
        );
        part("Roof", Look::Target, [-32.0, 7.75, -14.0], [9.0, 0.5, 20.6]);
        part(
            "Stripe",
            Look::Gold,
            [-24.9, 6.2, -14.0],
            [0.24, 0.35, 20.0],
        );
        // The leaves of the door, with a row of windows.
        for leaf in 0..5 {
            let along = -14.0 + (leaf as f32 - 2.0) * 3.0;
            part("Leaf", Look::Stone, [-24.75, 2.5, along], [0.2, 4.9, 2.7]);
            part("Window", Look::Glass, [-24.65, 3.7, along], [0.2, 1.1, 2.1]);
        }
        // Up the tower, whose lookout has a rail and an antenna.
        for floor in 0..3 {
            let up = 3.2 + floor as f32 * 3.2;
            part("Window", Look::Glass, [-29.45, up, -34.0], [0.2, 1.3, 1.6]);
        }
        part("Rail", Look::White, [-32.0, 11.9, -34.0], [7.6, 0.4, 7.6]);
        part("Post", Look::White, [-28.7, 13.3, -34.0], [0.1, 2.6, 0.24]);
        part(
            "Antenna",
            Look::Dark,
            [-32.0, 16.8, -34.0],
            [0.14, 3.2, 0.14],
        );
        part("Light", Look::Target, [-32.0, 18.5, -34.0], [0.4, 0.4, 0.4]);
    }

    /// Speed, height and throttle below the status, and what to do next.
    pub fn gauges(&mut self) {
        let interface = self.interface();
        let text = Object::interface("Flight", "(anchor: TopRight, position: (-28, 64))")
            .part(
                "UiText",
                "(text: \"0 km/h\\n0 m high\", size: 26, align: TopRight, outline: 2)",
            )
            .inside(interface);
        self.scene.add(text);
        let gold = light(Look::Gold.color()).replace(')', ", 1)");
        let bar = Object::interface(
            "Throttle",
            "(anchor: TopRight, position: (-28, 140), size: (150, 14))",
        )
        .part("UiPanel", "(color: (0.02, 0.03, 0.05, 0.6), corner: 7)")
        .part("UiBar", format!("(value: 0, color: {gold})"))
        .inside(interface);
        self.scene.add(bar);
        let says = Object::interface(
            "Pilot",
            "(anchor: Top, position: (0, 190), padding: (24, 14), visible: false)",
        )
        .part("UiPanel", "(color: (0.02, 0.03, 0.05, 0.7), corner: 14)")
        .part("UiText", "(text: \"\", size: 28)")
        .script("pilot", &[])
        .inside(interface);
        self.scene.add(says);
    }
}

/// How high the surface of a mesh is above a place, and how level it is there.
fn height_on(mesh: &Mesh, at: Vec3) -> Option<(f32, f32)> {
    let corner = |index: u32| Vec3::from(mesh.vertices[index as usize].position);
    let mut best: Option<(f32, f32)> = None;
    for face in mesh.indices.as_chunks::<3>().0 {
        let [a, b, c] = [corner(face[0]), corner(face[1]), corner(face[2])];
        let normal = (b - a).cross(c - a).normalize_or_zero();
        if normal.y < 0.05 {
            continue;
        }
        // On the inner side of each edge, seen from above.
        let inside = [(a, b), (b, c), (c, a)]
            .iter()
            .all(|(from, to)| (*to - *from).cross(at - *from).y >= 0.0);
        if inside {
            let high = a.y - ((at.x - a.x) * normal.x + (at.z - a.z) * normal.z) / normal.y;
            if best.is_none_or(|(known, _)| high > known) {
                best = Some((high, normal.y));
            }
        }
    }
    best
}
