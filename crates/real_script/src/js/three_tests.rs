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

#[test]
fn canvases_draw_text_pictures_and_clips() {
    let page = r##"
        import * as THREE from "three";
        const canvas = document.createElement("canvas");
        [canvas.width, canvas.height] = [64, 64];
        const c = canvas.getContext("2d");
        const at = (x, y) => [...c.getImageData(x, y, 1, 1).data].join();
        const inked = () => c.getImageData(0, 0, 64, 64).data.filter((v, i) => i % 4 === 3 && v > 0).length;

        c.font = "bold 32px sans-serif";
        note(`wide ${c.measureText("WW").width > c.measureText("il").width * 1.5}`);
        c.fillText("H", 10, 40);
        note(`text ${inked() > 100}`);
        c.clearRect(0, 0, 64, 64);
        note(`empty ${inked()}`);

        c.save();
        c.beginPath();
        c.arc(32, 32, 20, 0, 7);
        c.clip();
        c.fillStyle = "#ff0000";
        c.fillRect(0, 0, 64, 64);
        c.restore();
        note(`clip ${at(32, 32)} ${at(2, 2)}`);

        const other = document.createElement("canvas");
        [other.width, other.height] = [8, 8];
        other.getContext("2d").fillStyle = "blue";
        other.getContext("2d").fillRect(0, 0, 8, 4);
        c.translate(32, 32);
        c.rotate(Math.PI);
        c.drawImage(other, -8, -8, 16, 16);
        c.setTransform(1, 0, 0, 1, 0, 0);
        note(`turned ${at(32, 36)} ${at(32, 28)}`);

        c.globalCompositeOperation = "lighter";
        c.fillStyle = "rgb(0, 100, 0)";
        c.fillRect(0, 0, 64, 64);
        note(`lighter ${at(32, 28)}`);
        c.globalCompositeOperation = "destination-out";
        c.fillRect(0, 0, 10, 10);
        note(`out ${at(5, 5)}`);
    "##;
    let (_, notes) = run(page, 1);
    assert_eq!(
        notes,
        [
            "wide true",
            "text true",
            "empty 0",
            "clip 255,0,0,255 0,0,0,0",
            "turned 0,0,255,255 255,0,0,255",
            "lighter 255,100,0,255",
            "out 0,0,0,0",
        ]
    );
}

#[test]
fn pages_draw_into_textures() {
    let page = r#"
        import * as THREE from "three";
        const renderer = new THREE.WebGLRenderer();
        const [scene, other] = [new THREE.Scene(), new THREE.Scene()];
        const camera = new THREE.PerspectiveCamera();
        const target = new THREE.WebGLRenderTarget(32, 16);
        const box = () => new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshBasicMaterial({ map: null }));
        const screen = box();
        screen.material.map = target.texture;
        scene.add(screen);
        const [both, there] = [box(), box()];
        both.position.x = 1;
        there.position.x = 2;
        scene.add(both);
        other.add(there, new THREE.PointLight());
        let frame = 0;
        (function animate() {
          requestAnimationFrame(animate);
          if (frame++ < 2) {
            renderer.setRenderTarget(target);
            renderer.render(other, camera);
            screen.visible = false;
            renderer.autoClear = false;
            renderer.render(scene, camera);
            renderer.autoClear = true;
            screen.visible = true;
            renderer.setRenderTarget(null);
          }
          renderer.render(scene, camera);
          if (frame === 5) target.dispose();
        })();
    "#;
    let (mut app, _) = run(page, 1);
    let seen = |app: &mut App| {
        let mut all: Vec<_> = app
            .world
            .query_filtered::<(&FixedMatrix, Option<&Layers>), With<MeshRenderer>>()
            .iter(&app.world)
            .map(|(place, layers)| {
                (
                    place.0.w_axis.x as i32,
                    layers.copied().unwrap_or_default().0,
                )
            })
            .collect();
        all.sort_unstable();
        all
    };
    assert_eq!(seen(&mut app), [(0, 1), (1, 3), (2, 2)]);
    let finish = |app: &mut App| {
        let mut cameras = app.world.query::<&mut PictureCamera>();
        for mut camera in cameras.iter_mut(&mut app.world) {
            assert_eq!(camera.size, (32, 16));
            assert_eq!(camera.drawing, Drawing::Once);
            camera.drawing = Drawing::Done;
        }
    };
    app.tick(0.1);
    finish(&mut app);
    // Things that were only in the image are not shown any more.
    app.tick(0.1);
    assert_eq!(seen(&mut app), [(0, 1), (1, 1)]);
}

#[test]
fn a_second_camera_draws_on_top() {
    let page = r#"
        import * as THREE from "three";
        const renderer = new THREE.WebGLRenderer();
        const [scene, hand] = [new THREE.Scene(), new THREE.Scene()];
        const [camera, own] = [new THREE.PerspectiveCamera(), new THREE.PerspectiveCamera(30)];
        const mark = new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshBasicMaterial({ depthTest: false }));
        mark.renderOrder = 5;
        hand.add(mark);
        let frame = 0;
        (function animate() {
          requestAnimationFrame(animate);
          renderer.autoClear = true;
          renderer.render(scene, camera);
          renderer.autoClear = false;
          renderer.clearDepth();
          if (frame++ < 2) renderer.render(hand, own);
        })();
    "#;
    let (mut app, _) = run(page, 1);
    let cameras = |app: &mut App| {
        let mut cameras = app.world.query::<(&Camera, Option<&Layers>)>();
        let all = cameras.iter(&app.world);
        let mut all: Vec<_> = all
            .map(|(camera, layers)| (camera.order, layers.copied().unwrap_or_default().0))
            .collect();
        all.sort_unstable();
        all
    };
    let first = cameras(&mut app);
    assert!(first.ends_with(&[(1, 1), (2, 2)]), "{first:?}");
    let mut marks = app.world.query::<(&DrawOrder, &Layers, &MeshRenderer)>();
    let (order, layers, renderer) = marks.single(&app.world).unwrap();
    assert_eq!((order.0, layers.0), (5, 2));
    let material = renderer.material;
    let materials = app.world.resource::<Assets<Material>>();
    assert!(materials.get(material).unwrap().on_top);
    app.tick(0.1);
    app.tick(0.1);
    assert!(!cameras(&mut app).contains(&(2, 2)));
}

#[test]
fn a_page_splits_the_screen_and_cuts_things() {
    let (mut app, _) = run(
        r#"
        import * as THREE from "three";
        const scene = new THREE.Scene();
        const eyes = [1, 2].map((x) => {
          const camera = new THREE.PerspectiveCamera(60, 1, 0.1, 100);
          camera.position.set(x, 0, 5);
          return camera;
        });
        const renderer = new THREE.WebGLRenderer();
        renderer.setSize(400, 200);
        renderer.localClippingEnabled = true;
        const data = new Uint8Array([255, 0, 0, 255, 255, 128, 0, 255]);
        const mask = new THREE.DataTexture(data, 2, 1);
        mask.needsUpdate = true;
        scene.add(new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshBasicMaterial({
          alphaMap: mask, transparent: true, polygonOffset: true, polygonOffsetFactor: -2, polygonOffsetUnits: -4,
          clippingPlanes: [new THREE.Plane(new THREE.Vector3(0, -1, 0), 0.25)],
        })));
        renderer.setScissorTest(true);
        renderer.setAnimationLoop(() => {
          eyes.forEach((camera, i) => {
            renderer.setViewport(i * 200, 0, 200, 200);
            renderer.setScissor(i * 200, 0, 200, 200);
            renderer.render(scene, camera);
          });
        });
        "#,
        3,
    );
    let mut eyes = app.world.query::<(&PictureCamera, &FixedMatrix)>();
    let mut places: Vec<_> = eyes
        .iter(&app.world)
        .map(|(eye, place)| (eye.size, place.0.w_axis.x))
        .collect();
    places.sort_by(|a, b| a.1.total_cmp(&b.1));
    assert_eq!(places, [((200, 200), 1.0), ((200, 200), 2.0)]);
    let materials = app.world.resource::<Assets<Material>>();
    let mut shown = app.world.try_query::<&MeshRenderer>().unwrap();
    let cut = shown
        .iter(&app.world)
        .filter_map(|shown| materials.get(shown.material))
        .find(|material| !material.cuts.is_empty())
        .expect("something is cut");
    assert_eq!(cut.cuts, [Vec4::new(0.0, -1.0, 0.0, 0.25)]);
    assert_eq!(cut.depth_offset, Vec2::new(-2.0, -4.0));
    let images = app.world.resource::<Assets<Image>>();
    let mask = images.get(cut.texture.unwrap()).unwrap();
    assert_eq!([mask.rgba[3], mask.rgba[7]], [0, 128]);
}

#[test]
fn six_images_become_one_sky() {
    let page = r##"
        import * as THREE from "three";
        const colors = ["#ff0000", "#00ff00", "#0000ff", "#ffff00", "#00ffff", "#ff00ff"];
        const sides = colors.map((color) => {
          const canvas = document.createElement("canvas");
          canvas.width = canvas.height = 16;
          const c = canvas.getContext("2d");
          c.fillStyle = color;
          c.fillRect(0, 0, 16, 16);
          return canvas;
        });
        const scene = new THREE.Scene();
        scene.background = new THREE.CubeTexture(sides);
        scene.background.needsUpdate = true;
        new THREE.WebGLRenderer().render(scene, new THREE.PerspectiveCamera());
    "##;
    let (app, _) = run(page, 1);
    let name = &app.world.resource::<Environment>().skybox.image;
    let images = app.world.resource::<Assets<Image>>();
    let sky = images.get(images.find(name).expect("no sky")).unwrap();
    assert_eq!((sky.width, sky.height), (64, 32));
    let color = |x: u32, y: u32| {
        let at = ((y * sky.width + x) * 4) as usize;
        [sky.rgba[at], sky.rgba[at + 1], sky.rgba[at + 2]]
    };
    // Ahead is -Z. three.js shows +X, the first image, on the left.
    assert_eq!(color(32, 16), [255, 0, 255]);
    assert_eq!(color(16, 16), [255, 0, 0]);
    assert_eq!(color(48, 16), [0, 255, 0]);
    assert_eq!(color(0, 16), [0, 255, 255]);
    assert_eq!(color(32, 0), [0, 0, 255]);
    assert_eq!(color(32, 31), [255, 255, 0]);
}

#[test]
fn pages_find_what_they_ask_the_browser_for() {
    let page = r#"
        import * as THREE from "three";
        const asked = new URLSearchParams("?map=yard&name=a%20b&map=bar");
        note([asked.get("map"), asked.get("name"), asked.get("no"), asked.getAll("map").length].join());
        asked.set("map", "x y");
        asked.append("one", 1);
        note(`${asked} ${[...asked].length} ${new URLSearchParams({ a: 1 }).has("a")}`);
        const watch = new MutationObserver(() => {});
        watch.observe(document.body, { childList: true });
        const choice = new Option("Easy", "easy");
        note(`${choice.text} ${choice.value} ${watch.takeRecords().length}`);
        const begin = performance.now();
        while (performance.now() - begin < 20) {}
        note("worked for a while");
    "#;
    let (_, all) = run(page, 1);
    assert_eq!(
        all,
        [
            "yard,a b,,2",
            "map=x%20y&name=a%20b&one=1 3 true",
            "Easy easy 0",
            "worked for a while"
        ]
    );
}
