//! Scripts written for three.js, without a window.

use real_engine::prelude::*;

use crate::tests::{add, app, notes, write};

/// Shows what scripts complain about when a test fails.
struct Said;

impl log::Log for Said {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }

    fn log(&self, record: &log::Record) {
        println!("{}: {}", record.level(), record.args());
    }

    fn flush(&self) {}
}

fn run(text: &str, frames: usize) -> (App, Vec<String>) {
    if log::set_logger(&Said).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
    let mut app = app(&[("scripts/page.js", text)]);
    app.world.insert_resource(Assets::<Image>::default());
    add(&mut app, "Page", "scripts/page.js");
    let mut all = Vec::new();
    for _ in 0..frames {
        app.tick(0.1);
        all.extend(notes(&mut app));
    }
    (app, all)
}

const CUBE: &str = r#"
    import * as THREE from "three";
    const scene = new THREE.Scene();
    const camera = new THREE.PerspectiveCamera(60, innerWidth / innerHeight, 0.1, 100);
    camera.position.z = 5;
    const renderer = new THREE.WebGLRenderer({ antialias: true });
    renderer.setSize(window.innerWidth, window.innerHeight);
    document.body.appendChild(renderer.domElement);
    const cube = new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial({ color: "red" }));
    scene.add(cube, new THREE.DirectionalLight(0xffffff, 2), new THREE.AmbientLight());
    let frame = 0;
    function animate(time) {
      requestAnimationFrame(animate);
      cube.position.x = ++frame;
      if (frame === 4) cube.visible = false;
      renderer.render(scene, camera);
    }
    animate();
"#;

#[test]
fn a_cube_of_three_js_becomes_an_object() {
    let (mut app, _) = run(CUBE, 2);
    let mut cubes = app.world.query::<(&MeshRenderer, &FixedMatrix)>();
    let [(renderer, place)] = cubes.iter(&app.world).collect::<Vec<_>>()[..] else {
        panic!("there should be one cube");
    };
    assert!(place.0.w_axis.x >= 2.0, "it moves: {place:?}");
    let mesh = app.world.resource::<Assets<Mesh>>().get(renderer.mesh);
    assert_eq!(mesh.unwrap().vertices.len(), 24);
    let materials = app.world.resource::<Assets<Material>>();
    let color = materials.get(renderer.material).unwrap().color;
    assert_eq!(color, Vec4::new(1.0, 0.0, 0.0, 1.0));
    let mut lights = app.world.query::<&DirectionalLight>();
    assert_eq!(lights.iter(&app.world).count(), 1);
    let mut cameras = app.world.query::<(&Camera, &FixedMatrix)>();
    let (_, place) = cameras.iter(&app.world).next().unwrap();
    assert_eq!(place.0.w_axis.z, 5.0);
    app.tick(0.1);
    app.tick(0.1);
    let mut cubes = app.world.query::<&MeshRenderer>();
    assert_eq!(cubes.iter(&app.world).count(), 0, "it is not visible now");
}

#[test]
fn a_page_is_gone_with_its_object() {
    let (mut app, _) = run(CUBE, 2);
    let mut scripts = app.world.query_filtered::<Entity, With<crate::Scripts>>();
    let page = scripts.iter(&app.world).next().unwrap();
    app.world.despawn(page);
    app.tick(0.1);
    app.tick(0.1);
    let mut left = app.world.query::<&FixedMatrix>();
    assert_eq!(left.iter(&app.world).count(), 0);
}

#[test]
fn pages_wait_and_listen() {
    let (_, notes) = run(
        r#"
        import * as THREE from "three";
        import { OrbitControls } from "three/addons/controls/OrbitControls.js";
        import Stats from "three/addons/libs/stats.module.js";
        const after = (ms) => new Promise((done) => setTimeout(done, ms));
        // The engine does not listen to what follows an `await`, but to timers.
        const say = (text) => setTimeout(() => note(text));
        note("begins");
        await after(150);
        say("waited");
        const loader = new THREE.TextureLoader();
        try { await loader.loadAsync("nothing.png"); } catch (problem) { say(problem.message); }
        const controls = new OrbitControls(new THREE.PerspectiveCamera(), document.body);
        say(`${typeof controls.update} ${typeof new Stats().begin}`);
        document.addEventListener("click", () => say("clicked"), { once: true });
        document.body.click();
        document.body.click();
        "#,
        12,
    );
    assert_eq!(
        notes,
        [
            "begins",
            "waited",
            "there is no file named `nothing.png` in the project",
            "function function",
            "clicked"
        ]
    );
}

#[test]
fn a_page_begins_anew_when_a_file_changes() {
    // What a page imports knows the window too, also without three.js in it.
    let helper = |count: u32| {
        format!(
            "let started = 0; export const count = {count}; \
             export function start() {{ addEventListener('resize', () => {{}}); \
             note(`start ${{++started}} of ${{count}}`); }}"
        )
    };
    let page = r#"
        import * as THREE from "three";
        import { count, start } from "./helper.js";
        start();
        const scene = new THREE.Scene();
        const [box, blue] = [new THREE.BoxGeometry(), new THREE.MeshBasicMaterial({ color: "blue" })];
        for (let i = 0; i < count; i++) scene.add(new THREE.Mesh(box, blue));
        const renderer = new THREE.WebGLRenderer();
        let frame = 0;
        renderer.setAnimationLoop(() => {
          // Things of which only the material, the shape or the place is new.
          if (++frame === 3) scene.children[0].material = new THREE.MeshBasicMaterial({ color: "red" });
          if (frame === 3) scene.children[1].geometry = new THREE.PlaneGeometry();
          if (frame === 3) scene.children[1].position.y = 4;
          if (frame === 5) scene.remove(scene.children[0]);
          renderer.render(scene, new THREE.PerspectiveCamera());
        });
    "#;
    let mut app = app(&[("scripts/page.js", page), ("scripts/helper.js", &helper(2))]);
    app.world.insert_resource(Assets::<Image>::default());
    add(&mut app, "Page", "scripts/page.js");
    let looks = |app: &mut App| {
        let mut things = app.world.query::<(&MeshRenderer, &FixedMatrix)>();
        let (meshes, materials) = (
            app.world.resource::<Assets<Mesh>>(),
            app.world.resource::<Assets<Material>>(),
        );
        let mut all: Vec<_> = things
            .iter(&app.world)
            .map(|(renderer, place)| {
                let corners = meshes.get(renderer.mesh).unwrap().vertices.len();
                let red = materials.get(renderer.material).unwrap().color.x;
                (corners, red as u32, place.0.w_axis.y as u32)
            })
            .collect();
        all.sort();
        all
    };
    for _ in 0..2 {
        app.tick(0.1);
    }
    assert_eq!(notes(&mut app), ["start 1 of 2"]);
    assert_eq!(looks(&mut app), [(24, 0, 0), (24, 0, 0)]);
    for _ in 0..2 {
        app.tick(0.1);
    }
    assert_eq!(looks(&mut app), [(4, 0, 4), (24, 1, 0)]);
    for _ in 0..3 {
        app.tick(0.1);
    }
    assert_eq!(looks(&mut app), [(4, 0, 4)]);
    write(&mut app, "scripts/helper.js", &helper(3));
    for _ in 0..2 {
        app.tick(0.1);
    }
    assert_eq!(notes(&mut app), ["start 1 of 3"]);
    assert_eq!(looks(&mut app), [(24, 0, 0); 3]);
}
