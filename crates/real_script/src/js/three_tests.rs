//! Scripts written for three.js, without a window.

use real_engine::prelude::*;
use real_engine::render::Renderer;

use crate::tests::{add, app, listen, notes, write};

fn run(text: &str, frames: usize) -> (App, Vec<String>) {
    listen();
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

/// Whatever a page wants ready before it shows it is sent to the engine, and does not show.
#[test]
fn compile_prepares_without_showing() {
    let (mut app, said) = run(
        r#"
        import * as THREE from "three";
        const renderer = new THREE.WebGLRenderer(), scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera();
        const thing = (more) => new THREE.Mesh(new THREE.BoxGeometry(), new THREE.ShaderMaterial(more));
        // Hidden things too, as in three.js.
        const hidden = thing({ side: THREE.DoubleSide });
        hidden.visible = false;
        scene.add(thing({}), hidden);
        requestAnimationFrame(() => {
            note(`${renderer.compile(scene, camera).size}`);
            hidden.material.defines.DENTED = 1;
            hidden.material.needsUpdate = true;
            renderer.compile(scene, camera);
        });
        "#,
        3,
    );
    assert_eq!(said, ["2"]);
    assert_eq!(app.world.resource::<Assets<Shader>>().count(), 3);
    let mut shown = app.world.query::<&MeshRenderer>();
    assert_eq!(shown.iter(&app.world).count(), 0);
}

/// Dark corners, edges that melt into the ground, and a sun whose shadows follow the camera.
#[test]
fn the_engine_shades_corners_and_follows_the_sun() {
    let (app, _) = run(
        r#"
        import * as THREE from "three";
        import { EffectComposer } from "three/addons/postprocessing/EffectComposer.js";
        import { GTAOPass } from "three/addons/postprocessing/GTAOPass.js";
        const renderer = new THREE.WebGLRenderer(), scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera();
        renderer.shadowMap.enabled = true;
        // Far from what the sun looks at, with a small area of shadows around the camera.
        camera.position.set(100, 0, 0);
        const sun = new THREE.DirectionalLight();
        sun.position.set(0, 50, 0.01);
        sun.castShadow = true;
        Object.assign(sun.shadow.camera, { left: 90, right: 110, top: 10, bottom: -10 });
        scene.add(sun, new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial()));
        scene.userData.edgeBlend = 0.2;
        const shade = new GTAOPass(), picture = new EffectComposer(renderer);
        shade.blendIntensity = 0.5;
        shade.updateGtaoMaterial({ radius: 0.75 });
        picture.addPass(shade);
        picture.render();
        renderer.render(scene, camera);
        "#,
        2,
    );
    let now = app.world.resource::<Environment>();
    assert_eq!((now.ambient_occlusion, now.edge_blend), (0.5, 0.2));
    assert_eq!(now.ambient_occlusion_radius, 0.75);
    assert!(
        (10.0..20.0).contains(&now.shadow_distance),
        "{}",
        now.shadow_distance
    );
}

/// A loading picture stays until nothing is left out any more.
#[test]
fn compile_async_waits_for_what_is_missing() {
    let (mut app, _) = run(
        r#"
        import * as THREE from "three";
        new THREE.WebGLRenderer().compileAsync(new THREE.Scene(), new THREE.Camera()).then(() => setTimeout(() => note("ready")));
        "#,
        1,
    );
    let mut said_with = |missing: u32, draws: bool| {
        let mut all = Vec::new();
        for number in 0..8 {
            app.world.insert_resource(FrameStats {
                missing,
                pictures: if draws { number } else { 0 },
                ..FrameStats::default()
            });
            app.tick(0.1);
            all.extend(notes(&mut app));
        }
        all
    };
    assert!(said_with(0, false).is_empty(), "nothing was drawn since");
    assert!(said_with(2, true).is_empty(), "something is missing");
    assert_eq!(said_with(0, true), ["ready"]);
}

/// Browsers read shaders slowly. Several new ones share their pictures out, also if the
/// page draws only once.
#[test]
fn new_shaders_take_turns() {
    let page = r##"
        import * as THREE from "three";
        const renderer = new THREE.WebGLRenderer();
        const scene = new THREE.Scene();
        const camera = new THREE.PerspectiveCamera();
        const things = [1, 2, 3].map((number) => {
            const material = new THREE.MeshStandardMaterial();
            material.onBeforeCompile = (shader) => {
                shader.fragmentShader = shader.fragmentShader.replace("#include <dithering_fragment>", `gl_FragColor.r = ${number}.0;`);
            };
            material.customProgramCacheKey = () => String(number);
            const thing = new THREE.Mesh(new THREE.BoxGeometry(), material);
            scene.add(thing);
            return thing;
        });
        renderer.render(scene, camera);
        things[2].position.x = 5;
    "##;
    let shown = |like_browser: bool| {
        let mut app = app(&[("scripts/page.js", page)]);
        app.world.insert_resource(Assets::<Image>::default());
        if like_browser {
            app.world.insert_resource(super::three::LikeBrowser);
        }
        add(&mut app, "Page", "scripts/page.js");
        let mut places = Vec::new();
        for _ in 0..4 {
            app.tick(0.1);
            let mut things = app
                .world
                .query_filtered::<&FixedMatrix, With<MeshRenderer>>();
            let mut now: Vec<f32> = things.iter(&app.world).map(|at| at.0.w_axis.x).collect();
            now.sort_by(f32::total_cmp);
            places.push(now);
        }
        places
    };
    assert_eq!(shown(false)[0].len(), 3, "elsewhere all come at once");
    let shown = shown(true);
    let counts: Vec<usize> = shown.iter().map(Vec::len).collect();
    assert_eq!(counts, [1, 2, 3, 3]);
    assert_eq!(shown[3], [0.0, 0.0, 0.0], "nobody drew it elsewhere");
}

/// Scripts of pages write HTML and then change what is in it.
#[test]
fn html_becomes_elements() {
    let (_, said) = run(
        r#"
        import * as THREE from "three";
        const box = document.createElement("div");
        document.body.append(box);
        box.innerHTML = `<!-- a key --><kbd class="key big" data-long-name="1 > 0">E</kbd><br><img src=''/><span id="who" hidden style="width: 50%; --turn: 2">Hop &amp; go <b>on</b></span>`;
        note(box.children.map((one) => one.tagName).join(" "));
        note([box.firstChild.dataset.longName, box.querySelector(".big").textContent, box.lastChild.hidden].join(" "));
        const who = document.getElementById("who");
        note([who.style.width, who.style["--turn"], who.textContent, who.parentNode === box].join(" "));
        box.lastChild.textContent = "gone";
        note([box.lastChild.textContent, box.lastChild.children.length].join(" "));
        const old = box.firstChild;
        box.innerHTML = "1 &lt; 2";
        note([box.textContent, box.firstChild, old.parentNode].join(" "));
        box.innerHTML = "</p><b>open";
        note([box.children.length, box.firstChild.textContent].join(" "));
        const [first, second, third, fourth] = ["a", "b", "c", "d"].map((name) => document.createElement(name));
        box.replaceChildren(second);
        second.before(first);
        second.after(fourth);
        box.insertBefore(third, fourth);
        box.prepend(fourth);
        note([...box.children.map((one) => one.tagName), third.previousElementSibling === second, third.nextElementSibling].join(" "));
        note([box.firstElementChild === fourth, box.lastElementChild === third, box.childElementCount].join(" "));
        "#,
        1,
    );
    assert_eq!(
        said,
        [
            "KBD BR IMG SPAN",
            "1 > 0 E true",
            "50% 2 Hop & go on true",
            "gone 0",
            "1 < 2  ",
            "1 open",
            "D A B C true ",
            "true true 4"
        ]
    );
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
fn pages_use_the_whole_screen() {
    let (app, notes) = run(
        r#"
        import * as THREE from "three";
        const all = document.documentElement;
        window.addEventListener("fullscreenchange", (event) => note(`${event.target === all} ${document.fullscreenElement === all}`));
        setTimeout(() => all.requestFullscreen({ navigationUI: "hide" }), 50);
        setTimeout(() => document.exitFullscreen(), 400);
        setTimeout(() => all.requestFullscreen(), 700);
        "#,
        12,
    );
    assert_eq!(notes, ["true true", "true false", "true true"]);
    assert!(app.world.resource::<WindowState>().fullscreen);
}

/// F11 and Alt+Enter turn the window without asking the page.
#[test]
fn pages_know_when_the_player_turns_the_whole_screen() {
    let (mut app, _) = run(
        r#"
        import * as THREE from "three";
        const turn = () => (document.fullscreenElement ? document.exitFullscreen() : document.documentElement.requestFullscreen());
        window.addEventListener("fullscreenchange", () => note(`${!!document.fullscreenElement}`));
        window.addEventListener("keydown", ({ code }) => { if (code === "KeyF") turn(); });
        "#,
        2,
    );
    let turn = |app: &mut App, full: bool| {
        app.world.resource_mut::<WindowState>().fullscreen = full;
        app.tick(0.1);
        app.tick(0.1);
        (app.world.resource::<WindowState>().fullscreen, notes(app))
    };
    assert_eq!(turn(&mut app, true), (true, vec!["true".into()]));
    assert_eq!(turn(&mut app, false), (false, vec!["false".into()]));
    assert_eq!(turn(&mut app, true), (true, vec!["true".into()]));
    app.world
        .resource_mut::<Input>()
        .set_key(KeyCode::KeyF, true);
    app.tick(0.1);
    app.tick(0.1);
    assert_eq!(notes(&mut app), ["false"]);
    assert!(!app.world.resource::<WindowState>().fullscreen);
}

/// The player gets the mouse back with Escape, which browsers do by themselves and tell the page as a lock that is gone.
#[test]
fn escape_gives_the_mouse_back() {
    let (mut app, _) = run(
        r#"
        import * as THREE from "three";
        document.addEventListener("pointerlockchange", () => note(`${!!document.pointerLockElement}`));
        window.addEventListener("keydown", ({ code }) => {
          note(code);
          if (code === "KeyL") document.body.requestPointerLock();
        });
        "#,
        2,
    );
    let press = |app: &mut App, key: KeyCode| {
        app.world.resource_mut::<Input>().set_key(key, true);
        app.tick(0.1);
        let mut window = app.world.resource_mut::<WindowState>();
        window.cursor_held = window.cursor_locked;
        app.world.resource_mut::<Input>().set_key(key, false);
        app.tick(0.1);
        (
            app.world.resource::<WindowState>().cursor_locked,
            notes(app),
        )
    };
    let locks = (true, vec!["KeyL".to_string(), "true".to_string()]);
    assert_eq!(press(&mut app, KeyCode::KeyL), locks);
    assert_eq!(
        press(&mut app, KeyCode::Escape),
        (false, vec!["false".into()])
    );
    // Without the mouse it is a key like others.
    assert_eq!(
        press(&mut app, KeyCode::Escape),
        (false, vec!["Escape".into()])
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
          stencilWrite: true, stencilRef: 1, stencilFunc: THREE.NotEqualStencilFunc, stencilZPass: THREE.ReplaceStencilOp, stencilFuncMask: 3,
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
    let rim = cut.stencil.expect("it uses the stencil buffer");
    assert_eq!(
        (rim.test, rim.shown),
        (StencilTest::NotEqual, StencilChange::Replace)
    );
    assert_eq!((rim.reference, rim.read, rim.write), (1, 3, 255));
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

#[test]
fn time_goes_on_after_a_picture_that_took_long() {
    let page = r#"
        import * as THREE from "three";
        const pictures = [];
        function draw() {
            const now = performance.now();
            pictures.push(now);
            if (pictures.length === 1) while (performance.now() - now < 400) {}
            if (pictures.length === 4) {
                const steps = pictures.slice(1).map((time, i) => time - pictures[i]);
                note(steps.map((step) => (step > 390 ? "long" : step > 5 ? "short" : "none")).join());
            }
            requestAnimationFrame(draw);
        }
        requestAnimationFrame(draw);
        sessionStorage.setItem("key", "a");
        note([sessionStorage.getItem("key"), localStorage.getItem("key"), sessionStorage.length].join());
    "#;
    let (_, all) = run(page, 6);
    assert_eq!(all, ["a,,1", "long,short,short"]);
}

#[test]
fn functions_called_while_drawing_know_the_camera_and_may_fail() {
    let page = r#"
        import * as THREE from "three";
        const renderer = new THREE.WebGLRenderer();
        const scene = new THREE.Scene();
        const camera = new THREE.PerspectiveCamera();
        const box = () => new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshBasicMaterial());
        const [first, second] = [box(), box()];
        scene.add(first, second);
        first.onBeforeRender = (_, __, seen) => {
            note([seen.position.z, seen.isPerspectiveCamera, seen.fov].join());
            throw new Error("oh");
        };
        second.onBeforeRender = () => note("second");
        camera.position.z = 5;
        renderer.setRenderTarget(new THREE.WebGLRenderTarget(32, 16));
        renderer.render(scene, camera);
        camera.position.z = 9;
    "#;
    let (_, all) = run(page, 1);
    assert_eq!(all, ["5,true,50", "second"]);
}

#[test]
fn a_scene_is_told_of_each_view_before_it_is_looked_at() {
    // Bottlefield puts the copies of its pickups in place there.
    let page = r#"
        import * as THREE from "three";
        const renderer = new THREE.WebGLRenderer();
        const scene = new THREE.Scene();
        const camera = new THREE.PerspectiveCamera();
        const copies = new THREE.InstancedMesh(new THREE.BoxGeometry(), new THREE.MeshBasicMaterial(), 4);
        copies.visible = false;
        copies.count = 0;
        scene.add(copies);
        const target = new THREE.WebGLRenderTarget(32, 16);
        scene.onBeforeRender = (_, seen, eye, into) => {
            note(["before", seen === scene, eye === camera, into === target].join());
            copies.visible = true;
            copies.count = 1;
            copies.setMatrixAt(0, new THREE.Matrix4());
        };
        scene.onAfterRender = () => note("after");
        renderer.setRenderTarget(target);
        renderer.render(scene, camera);
        renderer.setRenderTarget(null);
        renderer.render(scene, camera);
    "#;
    let (mut app, all) = run(page, 1);
    assert_eq!(
        all,
        [
            "before,true,true,true",
            "after",
            "before,true,true,false",
            "after"
        ]
    );
    let shown = app.world.query::<&MeshRenderer>().iter(&app.world).count();
    assert_eq!(shown, 1);
}

#[test]
fn what_a_page_shows_only_to_the_sun_is_a_shadow() {
    let page = r#"
        import * as THREE from "three";
        const scene = new THREE.Scene();
        const camera = new THREE.PerspectiveCamera();
        const renderer = new THREE.WebGLRenderer();
        renderer.shadowMap.enabled = true;
        const sun = new THREE.DirectionalLight();
        sun.castShadow = true;
        const box = () => new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshBasicMaterial());
        const [seen, caster, neither] = [box(), box(), box()];
        caster.castShadow = seen.castShadow = true;
        caster.visible = neither.visible = false;
        scene.add(sun, seen, caster, neither);
        const draw = renderer.shadowMap.render.bind(renderer.shadowMap);
        renderer.shadowMap.render = (...all) => {
          caster.visible = neither.visible = true;
          draw(...all);
          caster.visible = neither.visible = false;
        };
        let frame = 0;
        renderer.setAnimationLoop(() => {
          if (++frame === 3) caster.visible = true;
          renderer.render(scene, camera);
        });
    "#;
    let count = |frames| {
        let (mut app, _) = run(page, frames);
        let world = &mut app.world;
        let only = world.query_filtered::<&MeshRenderer, With<OnlyShadow>>();
        let all = world.query::<&MeshRenderer>().iter(world).count();
        ({ only }.iter(world).count(), all)
    };
    assert_eq!(count(2), (1, 2));
}

/// Simple shapes take a shorter way. Interleaved ones take the long one.
#[test]
fn shapes_are_the_same_on_the_short_and_the_long_way() {
    let page = r#"
        import * as THREE from "three";
        const long = (attribute) => {
          const { array, itemSize } = attribute;
          return new THREE.InterleavedBufferAttribute(new THREE.InterleavedBuffer(array.slice(), itemSize), itemSize, 0);
        };
        const short = new THREE.TorusKnotGeometry(1, 0.3, 20, 6);
        const other = short.clone();
        for (const name of ["position", "normal"]) other.setAttribute(name, long(short.attributes[name]));
        const matrix = new THREE.Matrix4().compose(
          new THREE.Vector3(1, 2, 3), new THREE.Quaternion().setFromEuler(new THREE.Euler(0.3, 1, 2)), new THREE.Vector3(1, 2, 0.5),
        );
        const compare = (name, a, b) => {
          const [one, two] = [Array.from(a), Array.from(b)];
          const far = one.length === two.length ? Math.max(...one.map((value, i) => Math.abs(value - two[i]))) : "length";
          note(`${name} ${far < 1e-6 ? "same" : far}`);
        };
        const all = (name) => compare(name, short.attributes[name].array, other.attributes[name].array);
        for (const shape of [short, other]) {
          shape.applyMatrix4(matrix);
          shape.computeBoundingBox();
          shape.computeBoundingSphere();
        }
        all("position");
        all("normal");
        compare("box", Object.values(short.boundingBox.min), Object.values(other.boundingBox.min));
        compare("ball", [short.boundingSphere.radius], [other.boundingSphere.radius]);
        const perspective = new THREE.Matrix4().makePerspective(-1, 1, 1, -1, 1, 10);
        const [near, far] = [new THREE.BoxGeometry().translate(0, 0, -3), new THREE.BoxGeometry().translate(0, 0, -3)];
        far.setAttribute("position", long(far.attributes.position));
        [near, far].forEach((shape) => shape.attributes.position.applyMatrix4(perspective));
        compare("perspective", near.attributes.position.array, far.attributes.position.array);
        short.computeVertexNormals();
        other.computeVertexNormals();
        all("normal");
        compare("corners", short.toNonIndexed().attributes.position.array, other.toNonIndexed().attributes.position.array);
    "#;
    let (_, all) = run(page, 1);
    assert_eq!(all.len(), 7);
    assert!(all.iter().all(|line| line.ends_with(" same")), "{all:?}");
}

/// The same for rays, from both sides, with and without an order of corners.
#[test]
fn rays_meet_the_same_on_the_short_and_the_long_way() {
    let page = r#"
        import * as THREE from "three";
        const knot = new THREE.TorusKnotGeometry(1, 0.3, 60, 8);
        for (const shape of [knot, knot.toNonIndexed()]) for (const side of [THREE.FrontSide, THREE.BackSide, THREE.DoubleSide]) {
          const slow = shape.clone();
          const { array } = slow.attributes.position;
          slow.setAttribute("position", new THREE.InterleavedBufferAttribute(new THREE.InterleavedBuffer(array.slice(), 3), 3, 0));
          let hits = 0;
          const met = [shape, slow].map((geometry) => {
            const mesh = new THREE.Mesh(geometry, new THREE.MeshBasicMaterial({ side }));
            mesh.position.set(0.2, 0, 0);
            mesh.updateMatrixWorld();
            const all = [];
            for (let i = 0; i < 60; i++) {
              const from = new THREE.Vector3(Math.sin(i) * 4, Math.cos(i * 1.7) * 2, Math.cos(i) * 4);
              const ray = new THREE.Raycaster(from, from.clone().multiplyScalar(-1).add(new THREE.Vector3(0.9 * Math.sin(i * 3), 0, 0)).normalize());
              const found = ray.intersectObject(mesh);
              hits += found.length;
              all.push(...found.map((hit) => `${hit.faceIndex} ${hit.distance.toFixed(4)}`));
            }
            return all.join();
          });
          note(`${met[0] === met[1] && hits > 60}`);
        }
    "#;
    let (_, all) = run(page, 1);
    assert_eq!(all, ["true"; 6]);
}

/// Rays that look at a shape again and again go by boxes around its triangles, which have to follow the shape.
#[test]
fn rays_meet_a_shape_where_it_moved_to() {
    let page = r#"
        import * as THREE from "three";
        const shape = new THREE.PlaneGeometry(2, 2, 12, 12), mesh = new THREE.Mesh(shape, new THREE.MeshBasicMaterial());
        const look = (x) => {
          const ray = new THREE.Raycaster(new THREE.Vector3(x, 0.03, 5), new THREE.Vector3(0, 0, -1));
          return ray.intersectObject(mesh).map(({ distance }) => distance.toFixed(2)).join();
        };
        const often = (x) => { look(x); look(x); return look(x); };
        note(`${often(0.05)} ${often(1.55)}`);
        const { position } = shape.attributes;
        for (let i = 0; i < position.count; i++) position.setXYZ(i, position.getX(i) + 1.5, position.getY(i), 1);
        position.needsUpdate = true;
        shape.computeBoundingSphere();
        note(`${often(0.05)} ${often(1.55)}`);
        shape.setIndex([...shape.index.array].reverse());
        note(`${often(1.55)}`);
        shape.setDrawRange(0, 3);
        note(`${often(1.55)} ${often(2.45)}`);
    "#;
    let (_, all) = run(page, 1);
    assert_eq!(all, ["5.00 ", " 4.00", "", " "]);
}

/// Only a new color and opacity go the short way, and whatever comes next is still seen.
#[test]
fn materials_fade_and_change() {
    let (mut app, _) = run(
        r#"
        import * as THREE from "three";
        const renderer = new THREE.WebGLRenderer(), scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera();
        const material = new THREE.MeshBasicMaterial({ transparent: true });
        scene.add(new THREE.Mesh(new THREE.BoxGeometry(), material));
        const steps = [
          () => {}, () => {},
          () => { material.opacity = 0.5; },
          () => { material.opacity = 0.25; material.color.setRGB(0, 1, 0); },
          () => { material.side = THREE.DoubleSide; },
          () => { material.opacity = 1; material.color.setRGB(1, 1, 1); material.side = THREE.FrontSide; },
          () => { material.transparent = false; material.opacity = 0.5; },
        ];
        renderer.setAnimationLoop(() => { steps.shift()?.(); renderer.render(scene, camera); });
        "#,
        1,
    );
    let mut now = |ticks: usize| {
        (0..ticks).for_each(|_| app.tick(0.1));
        let mut shown = app.world.query::<&MeshRenderer>();
        let handle = shown.single(&app.world).unwrap().material;
        let material = app.world.resource::<Assets<Material>>().get(handle);
        let material = material.unwrap();
        (material.color.to_array(), material.double_sided)
    };
    assert_eq!(now(2), ([1.0, 1.0, 1.0, 0.5], false));
    assert_eq!(now(1), ([0.0, 1.0, 0.0, 0.25], false));
    assert_eq!(now(1), ([0.0, 1.0, 0.0, 0.25], true));
    assert_eq!(now(1), ([1.0, 1.0, 1.0, 1.0], false));
    assert_eq!(now(1), ([1.0, 1.0, 1.0, 1.0], false));
}

#[test]
fn shapes_of_a_page_keep_all_their_triangles() {
    let (mut app, _) = run(CUBE, 2);
    let mut whole = app
        .world
        .query_filtered::<&MeshRenderer, With<AllTriangles>>();
    assert_eq!(whole.iter(&app.world).count(), 1);
}

/// Shaders in all the ways that pages bring them. `KIND` is what is made.
const SHADERS: &str = r##"
    import * as THREE from "three";
    const scene = new THREE.Scene();
    scene.fog = new THREE.Fog(0x8090a0, 5, 60);
    const camera = new THREE.PerspectiveCamera(60, 1, 0.1, 100);
    const renderer = new THREE.WebGLRenderer();
    const time = { value: 0 };
    const change = (shader) => {
      shader.uniforms.time = time;
      shader.uniforms.tints = { value: [new THREE.Color(1, 0, 0), new THREE.Color(0, 1, 0)] };
      shader.vertexShader = shader.vertexShader
        .replace("#include <common>", "#include <common>\nuniform float time;\nvarying vec3 vSpot;")
        .replace("#include <begin_vertex>", "#include <begin_vertex>\ntransformed.y += sin(time + position.x) * 0.1;\nvSpot = (modelMatrix * vec4(transformed, 1.0)).xyz;");
      shader.fragmentShader = shader.fragmentShader
        .replace("#include <common>", "#include <common>\nuniform vec3 tints[2];\nvarying vec3 vSpot;")
        .replace("#include <map_fragment>", "#include <map_fragment>\nif (vSpot.y > 9.0) discard;\ndiffuseColor.rgb = mix(tints[0], tints[1], clamp(vSpot.y, 0.0, 1.0));")
        .replace("#include <roughnessmap_fragment>", "#include <roughnessmap_fragment>\nroughnessFactor = 0.2;")
        .replace("#include <dithering_fragment>", "#include <dithering_fragment>\ngl_FragColor.rgb *= 0.9;");
    };
    const map = new THREE.DataTexture(new Uint8Array([255, 0, 0, 255]), 1, 1);
    map.needsUpdate = true;
    const lit = (values = {}) => Object.assign(new THREE.MeshStandardMaterial(values), { onBeforeCompile: change });
    const whole = (values) => new THREE.ShaderMaterial({
      uniforms: { time, picture: { value: map }, turn: { value: new THREE.Matrix3() }, ...THREE.UniformsUtils.clone(THREE.UniformsLib.fog) },
      vertexShader: `
        attribute float strength;
        varying float vStrength;
        varying vec2 vUv;
        #include <common>
        #include <fog_pars_vertex>
        void main() {
          vUv = uv;
          vStrength = strength;
          vec4 mvPosition = modelViewMatrix * vec4(position, 1.0);
          gl_Position = projectionMatrix * mvPosition;
          #include <fog_vertex>
        }`,
      fragmentShader: `
        uniform float time;
        uniform mat3 turn;
        uniform sampler2D picture;
        varying float vStrength;
        varying vec2 vUv;
        #include <common>
        #include <fog_pars_fragment>
        void main() {
          gl_FragColor = texture2D(picture, vUv) * vStrength + vec4(turn[0], sin(time));
          #include <tonemapping_fragment>
          #include <colorspace_fragment>
          #include <fog_fragment>
        }`,
      ...values,
    });
    const box = new THREE.BoxGeometry();
    const strong = new THREE.BoxGeometry();
    strong.setAttribute("strength", new THREE.BufferAttribute(new Float32Array(24).fill(0.5), 1));
    const copies = new THREE.InstancedMesh(box, lit(), 3);
    copies.setColorAt(0, new THREE.Color(1, 0, 0));
    const planes = [new THREE.Plane(new THREE.Vector3(0, 1, 0), 0)];
    renderer.localClippingEnabled = true;
    const things = {
      lit: () => new THREE.Mesh(box, lit()),
      images: () => new THREE.Mesh(box, lit({ map, normalMap: map, emissiveMap: map, roughnessMap: map, metalnessMap: map, aoMap: map, alphaTest: 0.5 })),
      cut: () => new THREE.Mesh(box, lit({ clippingPlanes: planes, side: THREE.DoubleSide, transparent: true })),
      outline: () => new THREE.Mesh(box, Object.assign(new THREE.MeshBasicMaterial({ side: THREE.BackSide }), { onBeforeCompile: (shader) => {
        shader.vertexShader = shader.vertexShader.replace("#include <begin_vertex>", "vec3 transformed = position + normal * 0.05;");
      } })),
      copies: () => copies,
      whole: () => new THREE.Mesh(strong, whole()),
      fog: () => new THREE.Mesh(strong, whole({ fog: true })),
      light: () => new THREE.Mesh(strong, whole({ blending: THREE.AdditiveBlending, transparent: true, depthWrite: false })),
      wrong: () => new THREE.Mesh(box, new THREE.ShaderMaterial({ uniforms: { tint: { value: new THREE.Color(0, 0, 1) } }, fragmentShader: "void main() { nothing(); }" })),
    };
    scene.add(things.KIND());
    function animate() {
      requestAnimationFrame(animate);
      time.value += 1;
      renderer.render(scene, camera);
    }
    animate();
"##;

/// The material of a page with one of these shaders, and its mesh.
fn shaded(kind: &str) -> (App, Material, Mesh) {
    let (mut app, _) = run(&SHADERS.replace("KIND", kind), 3);
    let mut shown = app.world.query::<&MeshRenderer>();
    let renderer = *shown.iter(&app.world).next().expect("something is shown");
    let materials = app.world.resource::<Assets<Material>>();
    let material = materials.get(renderer.material).unwrap().clone();
    let meshes = app.world.resource::<Assets<Mesh>>();
    let mesh = meshes.get(renderer.mesh).unwrap().clone();
    (app, material, mesh)
}

#[test]
fn shaders_of_a_page_are_translated() {
    for kind in [
        "lit", "images", "cut", "outline", "copies", "whole", "fog", "light",
    ] {
        let (app, material, mesh) = shaded(kind);
        assert!(material.shader.is_some(), "{kind} has no shader");
        let shaders = app.world.resource::<Assets<Shader>>();
        let problem = &shaders.get(material.shader.unwrap()).unwrap().problem;
        assert!(problem.is_none(), "{kind}: {problem:?}");
        assert!(material.numbers.iter().any(|slot| slot.x != 0.0), "{kind}");
        assert_eq!(material.adds, kind == "light");
        let brings = ["whole", "fog", "light"].contains(&kind);
        assert_eq!(!mesh.extras.is_empty(), brings, "{kind}");
        assert_eq!(material.images.len(), brings as usize, "{kind}");
    }
}

#[test]
fn values_of_a_shader_follow_the_page() {
    let (mut app, before, _) = shaded("lit");
    app.tick(0.1);
    let mut shown = app.world.query::<&MeshRenderer>();
    let handle = shown.iter(&app.world).next().unwrap().material;
    let materials = app.world.resource::<Assets<Material>>();
    let after = materials.get(handle).unwrap();
    assert_eq!(after.shader, before.shader);
    assert_ne!(after.numbers, before.numbers, "the time goes on");
}

#[test]
fn a_shader_with_a_mistake_leaves_a_plain_color() {
    let (_, material, _) = shaded("wrong");
    assert!(material.shader.is_none());
    assert_eq!(material.color, Vec4::new(0.0, 0.0, 1.0, 1.0));
}

/// Balls and boxes of all kinds of materials. `CHANGE` is called with each.
const LOOKS: &str = r##"
    import * as THREE from "three";
    const scene = new THREE.Scene();
    scene.background = new THREE.Color(0x30507a);
    const camera = new THREE.PerspectiveCamera(40, 16 / 9, 0.1, 100);
    camera.position.set(0, 2.2, 7);
    camera.lookAt(0, 0.4, 0);
    const renderer = new THREE.WebGLRenderer();
    renderer.shadowMap.enabled = true;
    renderer.toneMapping = THREE.ACESFilmicToneMapping;
    const sun = new THREE.DirectionalLight(0xfff0d8, 3);
    sun.position.set(3, 6, 4);
    sun.castShadow = true;
    scene.add(sun, new THREE.HemisphereLight(0x9ab8ff, 0x504030, 1));
    const squares = new Uint8Array(8 * 8 * 4);
    for (let i = 0; i < 64; i++) squares.set((i + (i >> 3)) % 2 ? [255, 200, 90, 255] : [60, 90, 160, 255], i * 4);
    const map = new THREE.DataTexture(squares, 8, 8);
    map.colorSpace = THREE.SRGBColorSpace;
    map.needsUpdate = true;
    const change = CHANGE;
    const show = (geometry, material, x, y = 0.6, z = 0) => {
      const mesh = new THREE.Mesh(geometry, change(material));
      mesh.position.set(x, y, z);
      mesh.castShadow = mesh.receiveShadow = true;
      scene.add(mesh);
      return mesh;
    };
    const [ball, box] = [new THREE.SphereGeometry(0.6, 32, 16), new THREE.BoxGeometry()];
    show(new THREE.BoxGeometry(12, 0.2, 6), new THREE.MeshStandardMaterial({ color: 0x8a9a78 }), 0, -0.1);
    show(ball, new THREE.MeshStandardMaterial({ color: 0xd04030, roughness: 0.25 }), -3);
    show(ball, new THREE.MeshStandardMaterial({ color: 0xffd070, roughness: 0.3, metalness: 1 }), -1.5);
    show(box, new THREE.MeshStandardMaterial({ map }), 0).rotation.y = 0.6;
    show(ball, new THREE.MeshBasicMaterial({ color: 0x50d0a0 }), 1.5);
    show(ball, new THREE.MeshStandardMaterial({ color: 0x4080ff, transparent: true, opacity: 0.5 }), 3);
    show(box, new THREE.MeshPhongMaterial({ color: 0xffffff, emissive: 0x802010 }), -2.2, 0.5, -1.8);
    const copies = new THREE.InstancedMesh(new THREE.BoxGeometry(0.3, 0.3, 0.3), change(new THREE.MeshLambertMaterial()), 5);
    for (let i = 0; i < 5; i++) {
      copies.setMatrixAt(i, new THREE.Matrix4().makeTranslation(i * 0.8 - 1.6, 0.15, 1.5));
      copies.setColorAt(i, new THREE.Color().setHSL(i / 5, 0.8, 0.5));
    }
    scene.add(copies);
    MORE
    renderer.setAnimationLoop(() => renderer.render(scene, camera));
"##;

/// Draws a page without a window. None without a graphics card.
fn picture_of(text: &str) -> Option<Image> {
    let mut renderer = pollster::block_on(Renderer::headless(false)).ok()?;
    let (mut app, _) = run(text, 3);
    app.world.insert_resource(Quality {
        level: QualityLevel::High,
        ..Quality::default()
    });
    renderer.capture(&mut app.world, WIDE, HIGH).ok()?;
    let picture = renderer.capture(&mut app.world, WIDE, HIGH).ok()?;
    // To look at them: they are plain files of pixels.
    if let Ok(folder) = std::env::var("PAGE_PICTURES") {
        let name = format!("{folder}/{}.rgba", text.len());
        std::fs::write(name, &picture.rgba).expect("could not save the picture");
    }
    Some(picture)
}

const WIDE: u32 = 640;
const HIGH: u32 = 360;

#[test]
fn a_shader_that_changes_nothing_looks_the_same() {
    let page = |change: &str| picture_of(&LOOKS.replace("CHANGE", change).replace("MORE", ""));
    let usual = page("(material) => material");
    let own = page("(material) => Object.assign(material, { onBeforeCompile: () => {} })");
    let (Some(usual), Some(own)) = (usual, own) else {
        return;
    };
    let red = |pixel: &[u8]| pixel[0] > 120 && pixel[1] < 60;
    assert!(usual.rgba.chunks(4).any(red), "there is a red ball");
    let pairs = usual.rgba.iter().zip(&own.rgba);
    let far = pairs.filter(|(a, b)| a.abs_diff(**b) > 6).count();
    let share = far as f32 / usual.rgba.len() as f32;
    assert!(share < 0.01, "{share} of the picture is different");
}

/// A page may move the places of a material's images, and read what a normal map keeps
/// beside its bumps: both wanted parts are on the right of these images.
#[test]
fn a_shader_finds_other_places_on_the_images() {
    let page = r##"
        import * as THREE from "three";
        const scene = new THREE.Scene();
        scene.background = new THREE.Color(0x000000);
        const camera = new THREE.OrthographicCamera(-1, 1, 1, -1, 0, 10);
        camera.position.z = 5;
        const image = (...pixels) => {
          const made = new THREE.DataTexture(new Uint8Array(pixels), 2, 1);
          made.needsUpdate = true;
          return made;
        };
        const material = new THREE.MeshStandardMaterial({
          emissive: 0xffffff,
          emissiveMap: image(255, 0, 0, 255, 0, 255, 0, 255),
          normalMap: image(128, 128, 255, 0, 128, 128, 255, 255),
        });
        material.onBeforeCompile = (shader) => {
          shader.vertexShader = shader.vertexShader.replace("#include <uv_vertex>", `#include <uv_vertex>
            vEmissiveMapUv = vEmissiveMapUv * 0.1 + vec2(0.7, 0.5);
            vNormalMapUv = vNormalMapUv * 0.1 + vec2(0.7, 0.5);`);
          shader.fragmentShader = shader.fragmentShader.replace("#include <dithering_fragment>",
            "gl_FragColor.b = texture2D(normalMap, vNormalMapUv).a;");
        };
        scene.add(new THREE.Mesh(new THREE.PlaneGeometry(4, 4), material));
        const renderer = new THREE.WebGLRenderer();
        renderer.setAnimationLoop(() => renderer.render(scene, camera));
    "##;
    let Some(picture) = picture_of(page) else {
        return;
    };
    let middle = ((HIGH / 2 * WIDE + WIDE / 2) * 4) as usize;
    let seen = &picture.rgba[middle..middle + 3];
    assert!(seen[0] < 20 && seen[1] > 230 && seen[2] > 230, "{seen:?}");
}

/// White things without light, side by side: as usual, with a shader of the page, and
/// without tone mapping.
#[test]
fn tone_mapping_also_changes_what_needs_no_light() {
    let page = r##"
        import * as THREE from "three";
        const scene = new THREE.Scene();
        scene.background = new THREE.Color(0x000000);
        const camera = new THREE.OrthographicCamera(-1.5, 1.5, 1, -1, 0, 10);
        camera.position.z = 5;
        const renderer = new THREE.WebGLRenderer();
        renderer.toneMapping = THREE.ACESFilmicToneMapping;
        const own = { onBeforeCompile: () => {} };
        [{}, own, { toneMapped: false }].forEach((more, i) => {
          const material = Object.assign(new THREE.MeshBasicMaterial({ color: 0xffffff }), more);
          const wall = new THREE.Mesh(new THREE.PlaneGeometry(0.9, 2), material);
          wall.position.x = i - 1;
          scene.add(wall);
        });
        renderer.setAnimationLoop(() => renderer.render(scene, camera));
    "##;
    let Some(picture) = picture_of(page) else {
        return;
    };
    let middle = (HIGH / 2 * WIDE) as usize;
    let [usual, own, plain] = [1, 3, 5].map(|part| {
        let at = middle + WIDE as usize * part / 6;
        picture.rgba[at * 4]
    });
    assert_eq!(plain, 255);
    assert!((215..240).contains(&usual), "{usual}");
    assert!(usual.abs_diff(own) < 4, "{usual} and {own}");
}

/// Holes, a line around a thing, waves, light that
/// adds up, numbers of corners, and planes that cut.
const EFFECTS: &str = r##"
    renderer.localClippingEnabled = true;
    const own = (material, corners, pixels, uniforms = {}) => Object.assign(material, { onBeforeCompile: (shader) => {
      Object.assign(shader.uniforms, uniforms);
      for (const [from, to] of corners) shader.vertexShader = shader.vertexShader.replace(from, `${from}\n${to}`);
      for (const [from, to] of pixels) shader.fragmentShader = shader.fragmentShader.replace(from, `${from}\n${to}`);
    } });
    const spot = ["#include <common>", "varying vec3 vSpot;"];
    const passed = [spot, ["#include <begin_vertex>", "vSpot = position;"]];
    show(ball, own(new THREE.MeshStandardMaterial({ color: 0xffffff, side: THREE.DoubleSide }), passed,
      [spot, ["#include <map_fragment>", "if (fract(vSpot.y * 4.0) < 0.5) discard;"]]), -3, 2.2);
    show(box, new THREE.MeshStandardMaterial({ color: 0xffa040 }), -1.5, 2);
    show(box, own(new THREE.MeshBasicMaterial({ color: 0x101010, side: THREE.BackSide }),
      [["#include <begin_vertex>", "transformed += normalize(position) * 0.12;"]], []), -1.5, 2);
    show(new THREE.PlaneGeometry(1.4, 1.4, 40, 40), own(new THREE.MeshStandardMaterial({ color: 0x40a0ff, side: THREE.DoubleSide }),
      [["#include <common>", "uniform float high;"], ["#include <begin_vertex>", "transformed.z += sin(position.x * 12.0) * high;"]], [], { high: { value: 0.1 } }), 0, 2.1);
    const striped = new THREE.PlaneGeometry(1.2, 1.2, 1, 1);
    striped.setAttribute("strength", new THREE.BufferAttribute(new Float32Array([0, 1, 0, 1]), 1));
    show(striped, new THREE.ShaderMaterial({
      transparent: true, blending: THREE.AdditiveBlending, uniforms: { map: { value: map }, tint: { value: new THREE.Color(1, 0.4, 0.1) } },
      vertexShader: "attribute float strength; varying float vS; varying vec2 vUv; void main() { vS = strength; vUv = uv; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }",
      fragmentShader: "uniform sampler2D map; uniform vec3 tint; varying float vS; varying vec2 vUv; void main() { gl_FragColor = vec4(tint * texture2D(map, vUv).r, vS); }",
    }), 1.5, 2);
    show(ball, own(new THREE.MeshStandardMaterial({ color: 0xff60a0, side: THREE.DoubleSide, clippingPlanes: [new THREE.Plane(new THREE.Vector3(-0.5, -1, 0).normalize(), 3.2)] }),
      passed, [spot, ["vec3 totalEmissiveRadiance = emissive;", "totalEmissiveRadiance += vec3(0.0, step(0.9, fract(vSpot.x * 5.0)), 0.0);"]]), 3, 2.1);
"##;

#[test]
fn shaders_of_a_page_show_their_effects() {
    let plain = "(material) => material";
    let page = LOOKS.replace("CHANGE", plain).replace("MORE", EFFECTS);
    let Some(picture) = picture_of(&page) else {
        return;
    };
    let has = |test: fn([u8; 4]) -> bool| {
        let (pixels, _) = picture.rgba.as_chunks::<4>();
        pixels.iter().filter(|pixel| test(**pixel)).count()
    };
    let green =
        has(|[r, g, b, _]| g > 180 && r < 200 && b < 170 && g > r && g > b.saturating_add(20));
    assert!(green > 60, "the lines that shine by themselves: {green}");
    let dark = has(|[r, g, b, _]| r < 30 && g < 30 && b < 30);
    assert!(dark > 300, "the line around the box: {dark}");
}

/// A red wall between the sun and a white floor, seen from above.
fn dark_floor(wall: &str, floor: &str) -> Option<usize> {
    let page = r##"
        import * as THREE from "three";
        const scene = new THREE.Scene();
        const camera = new THREE.PerspectiveCamera(40, 16 / 9, 0.1, 100);
        camera.position.set(0, 9, 0.01);
        camera.lookAt(0, 0, 0);
        const renderer = new THREE.WebGLRenderer();
        renderer.shadowMap.enabled = true;
        const sun = new THREE.DirectionalLight(0xffffff, 2);
        sun.position.set(4, 4, 0);
        sun.castShadow = true;
        scene.add(sun, new THREE.AmbientLight(0xffffff, 0.3));
        const floor = new THREE.Mesh(new THREE.BoxGeometry(12, 0.1, 8), new THREE.MeshStandardMaterial());
        const wall = new THREE.Mesh(new THREE.BoxGeometry(0.2, 2, 3), new THREE.MeshStandardMaterial({ color: "red" }));
        wall.position.y = 1;
        wall.castShadow = true;
        floor.receiveShadow = true;
        WALL
        FLOOR
        scene.add(floor, wall);
        renderer.setAnimationLoop(() => renderer.render(scene, camera));
    "##;
    let picture = picture_of(&page.replace("WALL", wall).replace("FLOOR", floor))?;
    let (pixels, _) = picture.rgba.as_chunks::<4>();
    let is_dark = |pixel: &&[u8; 4]| pixel[0].abs_diff(pixel[1]) < 30 && pixel[1] < 150;
    Some(pixels.iter().filter(is_dark).count())
}

#[test]
fn shadows_fall_as_in_three_js() {
    let Some(solid) = dark_floor("", "") else {
        return;
    };
    assert!(solid > 500, "a wall shades the floor: {solid}");
    let glass = "wall.material.transparent = true; wall.material.opacity = 0.2;";
    let glass = dark_floor(glass, "").unwrap();
    assert!(glass > solid / 2, "so does glass: {glass} of {solid}");
    let never = dark_floor("", "floor.receiveShadow = false;").unwrap();
    assert!(
        never < solid / 20,
        "but not where it is not wanted: {never}"
    );
    let gone = "wall.material.onBeforeCompile = (shader) => { shader.fragmentShader =
        shader.fragmentShader.replace('#include <map_fragment>', 'discard;'); };";
    let kept = dark_floor(gone, "").unwrap();
    assert!(kept > solid / 2, "shaders leave shadows alone: {kept}");
    let asked = format!("{gone} wall.customDepthMaterial = new THREE.MeshDepthMaterial();");
    let follows = dark_floor(&asked, "").unwrap();
    assert!(follows < solid / 20, "unless a page asks: {follows}");
}

#[test]
fn elements_are_found_until_they_are_removed() {
    let page = r#"
        const box = document.createElement("div");
        box.id = "box";
        document.body.appendChild(box);
        note(`${document.getElementById("box") === box}`);
        box.remove();
        // Unknown ones are made for the page.
        note(`${document.getElementById("box") === box}`);
    "#;
    let page = format!("import * as THREE from \"three\";\n{page}");
    assert_eq!(run(&page, 1).1, ["true", "false"]);
}

/// Nothing of it is seen, but pages go on once it is over.
#[test]
fn animations_of_elements_end_at_their_time() {
    let page = r#"
        const box = document.createElement("div");
        const moves = [{ opacity: 0 }, { opacity: 1 }];
        box.animate(moves, { duration: 50 }).onfinish = () => note("over");
        box.animate(moves, 50).finished.then(() => (box.id = "promised"));
        box.animate(moves, { duration: 20 }).cancel();
        box.animate(moves, { duration: 10, iterations: Infinity });
        note(`${box.getAnimations().length} ${document.getAnimations().length}`);
        setTimeout(() => note(`${box.getAnimations().length} ${box.id}`), 250);
    "#;
    let page = format!("import * as THREE from \"three\";\n{page}");
    assert_eq!(run(&page, 10).1, ["3 3", "over", "1 promised"]);
}

/// Objects of other scenes are looked at and removed again while a page runs.
#[test]
fn a_page_stays_when_other_scripts_go() {
    let page = r#"
        import * as THREE from "three";
        const box = document.createElement("div");
        box.id = "box";
        document.body.appendChild(box);
        window.onresize = () => {};
        find("Thing").destroy();
        find("Second page").destroy();
        let frame = 0;
        const look = () => {
            if (++frame === 3) note(`${document.getElementById("box") === box} ${typeof window.onresize}`);
            requestAnimationFrame(look);
        };
        look();
    "#;
    let second = r#"
        import * as THREE from "three";
        document.body.appendChild(document.createElement("p")).id = "second";
    "#;
    let mut app = app(&[
        ("scripts/page.js", page),
        ("scripts/second.js", second),
        ("scripts/thing.js", "export default class extends Script {}"),
    ]);
    app.world.insert_resource(Assets::<Image>::default());
    add(&mut app, "Page", "scripts/page.js");
    add(&mut app, "Thing", "scripts/thing.js");
    add(&mut app, "Second page", "scripts/second.js");
    let mut said = Vec::new();
    for _ in 0..5 {
        app.tick(0.1);
        said.extend(notes(&mut app));
    }
    assert_eq!(said, ["true function"]);
}

/// A flat picture: its camera sees from -1 to 1 both ways, whatever the shape of
/// the window. Copies have numbers of their own, one shape loses its triangles
/// after the first picture, and a small plane shows the picture so far.
const FLAT_PAGE: &str = r#"
    import * as THREE from "three";
    const scene = new THREE.Scene();
    scene.background = new THREE.Color(0);
    const camera = new THREE.OrthographicCamera(-1, 1, 1, -1, 0, 10);
    camera.position.z = 5;
    const renderer = new THREE.WebGLRenderer();
    const small = () => new THREE.PlaneGeometry(0.2, 0.2);
    const tinted = small();
    tinted.setAttribute("tint", new THREE.InstancedBufferAttribute(new Float32Array([1, 0, 0, 0, 1, 0, 0, 0, 1]), 3));
    const copies = new THREE.InstancedMesh(tinted, new THREE.ShaderMaterial({
      vertexShader: "attribute vec3 tint; varying vec3 vTint; void main() { vTint = tint; gl_Position = projectionMatrix * modelViewMatrix * instanceMatrix * vec4(position, 1.0); }",
      fragmentShader: "varying vec3 vTint; void main() { gl_FragColor = vec4(vTint, 1.0); }",
    }), 3);
    copies.frustumCulled = false;
    [-0.8, -0.4, 0].forEach((x, i) => copies.setMatrixAt(i, new THREE.Matrix4().makeTranslation(x, 0.6, 0)));
    const emptied = new THREE.Mesh(small(), new THREE.MeshBasicMaterial({ color: 0xff00ff }));
    emptied.position.set(0.8, 0.6, 0);
    const recolored = new THREE.Mesh(small(), new THREE.MeshBasicMaterial({ color: 0xff0000 }));
    recolored.position.set(0.4, 0.6, 0);
    const seen = new THREE.FramebufferTexture(innerWidth, innerHeight);
    const lens = new THREE.Mesh(new THREE.PlaneGeometry(1, 1), new THREE.MeshBasicMaterial({ map: seen }));
    lens.position.set(0, -0.5, 0);
    scene.add(copies, emptied, recolored, lens);
    let frame = 0;
    renderer.setAnimationLoop(() => {
      if (frame++ === 3) {
        emptied.geometry.setDrawRange(0, 0);
        recolored.material.color.set(0x00ffff);
      }
      renderer.render(scene, camera);
      renderer.copyFramebufferToTexture(seen);
    });
"#;

/// A wall that stands across the view, with fog that ends just behind it.
const FOG_PAGE: &str = r#"
    import * as THREE from "three";
    const scene = new THREE.Scene();
    scene.background = new THREE.Color(0xffffff);
    scene.fog = new THREE.Fog(0xffffff, 5, 15);
    const camera = new THREE.PerspectiveCamera(75, innerWidth / innerHeight, 0.1, 100);
    const renderer = new THREE.WebGLRenderer();
    renderer.setSize(innerWidth, innerHeight);
    document.body.appendChild(renderer.domElement);
    const wall = new THREE.Mesh(new THREE.PlaneGeometry(60, 20), new THREE.MeshBasicMaterial({ color: 0x000000 }));
    wall.position.z = -10;
    scene.add(wall);
    renderer.setAnimationLoop(() => renderer.render(scene, camera));
"#;

/// A pass over the picture with a camera of its own, and then a lens that shows the picture so far.
const LENS_PAGE: &str = r#"
    import * as THREE from "three";
    const scene = new THREE.Scene();
    scene.background = new THREE.Color(0xff0000);
    const camera = new THREE.PerspectiveCamera(75, innerWidth / innerHeight, 0.1, 100);
    const renderer = new THREE.WebGLRenderer();
    renderer.setSize(innerWidth, innerHeight);
    document.body.appendChild(renderer.domElement);
    const over = (x, material) => {
      const scene = new THREE.Scene(), camera = new THREE.OrthographicCamera(-1, 1, 1, -1, 0, 1);
      const mesh = new THREE.Mesh(new THREE.PlaneGeometry(0.8, 1), material);
      mesh.position.x = x;
      scene.add(mesh);
      return () => renderer.render(scene, camera);
    };
    const seen = new THREE.FramebufferTexture(innerWidth, innerHeight);
    const pass = over(-0.5, new THREE.MeshBasicMaterial({ color: 0x00ff00 }));
    const lens = over(0.5, new THREE.MeshBasicMaterial({ map: seen, color: 0xff00ff }));
    renderer.setAnimationLoop(() => {
      renderer.autoClear = true;
      renderer.render(scene, camera);
      renderer.autoClear = false;
      pass();
      renderer.copyFramebufferToTexture(seen);
      lens();
    });
"#;

#[test]
fn a_lens_shows_the_picture_and_a_pass_over_it() {
    let Some(picture) = picture_of(LENS_PAGE) else {
        return;
    };
    let at = |x: usize| {
        let pixel = &picture.rgba[(HIGH as usize / 2 * WIDE as usize + x) * 4..][..3];
        [0, 1, 2].map(|c| pixel[c] > 128)
    };
    assert_eq!(at(WIDE as usize / 4), [false, true, false], "the pass");
    assert_eq!(at(WIDE as usize * 3 / 4), [true, false, false], "the lens");
    // It is purple, so green looks black through it.
    assert_eq!(
        at(WIDE as usize * 65 / 100),
        [false; 3],
        "the pass in the lens"
    );
}

#[test]
fn fog_grows_with_the_depth_like_in_three_js() {
    let Ok(mut renderer) = pollster::block_on(Renderer::headless(false)) else {
        return;
    };
    let (mut app, _) = run(FOG_PAGE, 2);
    app.world.insert_resource(Quality::default());
    renderer.capture(&mut app.world, WIDE, HIGH).unwrap();
    app.tick(0.1);
    let picture = renderer.capture(&mut app.world, WIDE, HIGH).unwrap();
    let at = |x: usize| i32::from(picture.rgba[(HIGH as usize / 2 * WIDE as usize + x) * 4]);
    // The middle and the edge of the wall are as far ahead of the camera.
    assert!((at(320) - at(4)).abs() < 4, "{} {}", at(320), at(4));
    assert!((60..230).contains(&at(320)), "{}", at(320));
}

/// Two sheets of light over gray: a dim one with colors at its corners, and one whose image is black.
const LIGHT_PAGE: &str = r#"
    import * as THREE from "three";
    const scene = new THREE.Scene();
    scene.background = new THREE.Color(0x808080);
    scene.fog = new THREE.Fog(0xffffff, 0, 1);
    const camera = new THREE.OrthographicCamera(-1, 1, 1, -1, 0.1, 10);
    camera.position.z = 5;
    const renderer = new THREE.WebGLRenderer();
    renderer.setSize(innerWidth, innerHeight);
    document.body.appendChild(renderer.domElement);
    const light = { transparent: true, depthWrite: false, blending: THREE.AdditiveBlending, fog: false, toneMapped: false };
    const show = (x, changes) => {
      const shape = new THREE.PlaneGeometry(0.5, 0.5);
      shape.setAttribute("color", new THREE.Float32BufferAttribute(new Array(12).fill(0).map((_, i) => (i % 3 === 2 ? 0.1 : 0)), 3));
      const sheet = new THREE.Mesh(shape, new THREE.MeshBasicMaterial({ ...light, ...changes }));
      sheet.position.x = x;
      scene.add(sheet);
    };
    show(-0.5, { vertexColors: true });
    const black = new THREE.DataTexture(new Uint8Array([0, 0, 0, 255]), 1, 1);
    black.needsUpdate = true;
    show(0.5, { map: black });
    renderer.setAnimationLoop(() => renderer.render(scene, camera));
"#;

/// Dim light once darkened what was behind it.
#[test]
fn light_never_darkens_what_is_behind_it() {
    let Ok(mut renderer) = pollster::block_on(Renderer::headless(false)) else {
        return;
    };
    let (mut app, _) = run(LIGHT_PAGE, 2);
    app.world.insert_resource(Quality::default());
    renderer.capture(&mut app.world, WIDE, HIGH).unwrap();
    app.tick(0.1);
    let picture = renderer.capture(&mut app.world, WIDE, HIGH).unwrap();
    let at = |x: usize| {
        let pixel = &picture.rgba[(HIGH as usize / 2 * WIDE as usize + x) * 4..][..3];
        [0, 1, 2].map(|c| i32::from(pixel[c]))
    };
    let (gray, blue, black) = (at(320), at(160), at(480));
    assert!((blue[0] - gray[0]).abs() < 4, "{gray:?} {blue:?}");
    assert!(blue[2] > gray[2] + 20, "{gray:?} {blue:?}");
    assert!((black[0] - gray[0]).abs() < 4, "{gray:?} {black:?}");
}

/// Water sees through itself: it copies what is drawn so far just before it is drawn.
/// The size is that of [`WIDE`] and [`HIGH`].
const WATER_PAGE: &str = r#"
    import * as THREE from "three";
    const scene = new THREE.Scene();
    const camera = new THREE.PerspectiveCamera(60, innerWidth / innerHeight, 0.1, 50);
    camera.position.z = 2;
    const renderer = new THREE.WebGLRenderer();
    renderer.setSize(innerWidth, innerHeight);
    document.body.appendChild(renderer.domElement);
    const half = (x, color) => {
      const mesh = new THREE.Mesh(new THREE.PlaneGeometry(4, 8), new THREE.MeshBasicMaterial({ color }));
      mesh.position.x = x;
      scene.add(mesh);
    };
    half(-2, 0xff0000);
    half(2, 0x00ff00);
    const seen = new THREE.WebGLRenderTarget(innerWidth, innerHeight);
    // Mirrored, so that it cannot be the usual picture.
    const water = new THREE.Mesh(new THREE.PlaneGeometry(1, 1), new THREE.ShaderMaterial({
      transparent: true,
      uniforms: { screen: { value: null }, size: { value: new THREE.Vector2(640, 360) } },
      vertexShader: "void main() { gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }",
      fragmentShader: `uniform sampler2D screen; uniform vec2 size;
        void main() { vec2 uv = gl_FragCoord.xy / size; gl_FragColor = texture2D(screen, vec2(1.0 - uv.x, uv.y)); }`,
    }));
    water.position.z = 0.5;
    water.onBeforeRender = () => {
      const gl = renderer.getContext();
      gl.bindFramebuffer(gl.READ_FRAMEBUFFER, null);
      gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, renderer.properties.get(seen).__webglFramebuffer);
      gl.blitFramebuffer(0, 0, seen.width, seen.height, 0, 0, seen.width, seen.height, gl.COLOR_BUFFER_BIT, gl.NEAREST);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      water.material.uniforms.screen.value = seen.texture;
    };
    scene.add(water);
    renderer.setAnimationLoop(() => renderer.render(scene, camera));
"#;

#[test]
fn water_shows_what_is_behind_it() {
    let Ok(mut renderer) = pollster::block_on(Renderer::headless(false)) else {
        return;
    };
    let (mut app, _) = run(WATER_PAGE, 2);
    app.world.insert_resource(Quality::default());
    renderer.capture(&mut app.world, WIDE, HIGH).unwrap();
    app.tick(0.1);
    let picture = renderer.capture(&mut app.world, WIDE, HIGH).unwrap();
    let at = |x: usize, y: usize| {
        let pixel = &picture.rgba[(y * WIDE as usize + x) * 4..][..3];
        [0, 1, 2].map(|c| pixel[c] > 128)
    };
    let (red, green) = ([true, false, false], [false, true, false]);
    let (wide, middle) = (WIDE as usize, HIGH as usize / 2);
    assert_eq!([at(2, middle), at(wide - 3, middle)], [red, green]);
    // In the water, left and right are the other way around.
    let near = wide / 16;
    assert_eq!(
        [at(wide / 2 - near, middle), at(wide / 2 + near, middle)],
        [green, red]
    );
}

#[test]
fn copies_emptied_shapes_and_the_picture_so_far() {
    let Ok(mut renderer) = pollster::block_on(Renderer::headless(false)) else {
        return;
    };
    let (mut app, _) = run(FLAT_PAGE, 2);
    app.world.insert_resource(Quality::default());
    let mut picture = |app: &mut App| {
        renderer.capture(&mut app.world, WIDE, HIGH).unwrap();
        app.tick(0.1);
        renderer.capture(&mut app.world, WIDE, HIGH).unwrap()
    };
    // Which of red, green and blue are bright, at a place from -1 to 1.
    let at = |picture: &Image, x: f32, y: f32| {
        let column = ((x + 1.0) / 2.0 * WIDE as f32) as usize;
        let row = ((1.0 - y) / 2.0 * HIGH as f32) as usize;
        let pixel = &picture.rgba[(row * WIDE as usize + column) * 4..][..3];
        [0, 1, 2].map(|c| pixel[c] > 128)
    };
    let (red, green, blue) = (
        [true, false, false],
        [false, true, false],
        [false, false, true],
    );
    let first = picture(&mut app);
    assert_eq!(at(&first, -0.8, 0.6), red);
    assert_eq!(at(&first, -0.4, 0.6), green);
    assert_eq!(at(&first, 0.0, 0.6), blue);
    assert_eq!(at(&first, 0.4, 0.6), red);
    assert_eq!(at(&first, 0.8, 0.6), [true, false, true]);
    app.tick(0.1);
    app.tick(0.1);
    let second = picture(&mut app);
    assert_eq!(at(&second, 0.4, 0.6), [false, true, true], "its new color");
    assert_eq!(at(&second, 0.8, 0.6), [false; 3], "it has no triangles");
    // The lens is half as large, with its middle at (0, -0.5).
    assert_eq!(at(&second, -0.4, -0.2), red, "the picture so far");
    assert_eq!(at(&second, -0.2, -0.2), green, "the picture so far");
}

#[test]
fn baked_surroundings_shine_in_their_colors() {
    let page = r#"
    const lit = new THREE.Scene();
    lit.background = new THREE.Color(0x00ff00);
    scene.environment = new THREE.PMREMGenerator(renderer).fromScene(lit).texture;
    scene.remove(sun);
    show(ball, new THREE.MeshStandardMaterial({ color: 0xffffff, roughness: 0.1, metalness: 1 }), 0, 2.2);
    "#;
    let plain = "(material) => material";
    let page = LOOKS.replace("CHANGE", plain).replace("MORE", page);
    let Some(picture) = picture_of(&page) else {
        return;
    };
    let green =
        |p: &&[u8]| p[1] > 120 && p[1] > p[0].saturating_add(60) && p[1] > p[2].saturating_add(60);
    let count = picture.rgba.chunks(4).filter(green).count();
    assert!(count > 1000, "the metal ball mirrors green: {count}");
}

#[test]
fn deep_calls_have_the_room_that_the_thread_has() {
    let page = r#"
        import * as THREE from "three";
        let depth = 0;
        const deeper = () => { depth++; deeper(); };
        try { deeper(); } catch { note(`${depth}`); }
    "#;
    let depth = |room: usize| {
        let thread = std::thread::Builder::new().stack_size(room << 20);
        let depth = thread.spawn(|| run(page, 1).1[0].parse::<usize>().unwrap());
        depth.unwrap().join().unwrap()
    };
    let (little, much) = (depth(1), depth(8));
    // Linux hands on the stack of a thread that has ended, also to one that
    // asked for less: the little room is then that of another test, 2 MB.
    assert!(
        much * 2 > little * 3,
        "{little} calls, and {much} with more room"
    );
}

/// Two connections in one page that find each other through a WebSocket.
const TALK: &str = r#"
    import * as THREE from "three";
    const socket = new WebSocket("ws://ADDRESS");
    const got = [];
    const [ada, bob] = [new RTCPeerConnection({ iceServers: [{ urls: ["turn:unused"] }] }), new RTCPeerConnection()];
    ada.onicecandidate = (e) => { if (e.candidate) bob.addIceCandidate(JSON.parse(JSON.stringify(e.candidate))); };
    bob.onicecandidate = (e) => { if (e.candidate) ada.addIceCandidate(e.candidate); };
    const events = ada.createDataChannel("events", { ordered: true });
    const state = ada.createDataChannel("state", { ordered: false, maxRetransmits: 0 });
    events.onopen = () => events.send(JSON.stringify({ long: "ä".repeat(100000) }));
    events.onmessage = (e) => say("ada", new Uint8Array(e.data).join(), ada.connectionState);
    events.onclose = () => say("closed", events.readyState);
    ada.onconnectionstatechange = () => { if (ada.connectionState === "failed") say("gone"); };
    bob.ondatachannel = ({ channel }) => {
      channel.onmessage = (e) => {
        say("bob", channel.label, JSON.parse(e.data).long.length);
        channel.send(new Uint8Array([9, 1, 2, 3]).subarray(1));
        setTimeout(() => bob.close(), 300);
      };
    };
    socket.binaryType = "arraybuffer";
    socket.onopen = async () => {
      await ada.setLocalDescription(await ada.createOffer());
      socket.send(JSON.stringify(ada.localDescription));
    };
    // What the server sends back is what it got.
    socket.onmessage = async (e) => {
      if (typeof e.data !== "string") { say("bytes", new Uint8Array(e.data).join()); return socket.close(4001, "enough"); }
      await bob.setRemoteDescription(JSON.parse(e.data));
      await bob.setLocalDescription(await bob.createAnswer());
      await ada.setRemoteDescription(bob.localDescription);
      socket.send(new Uint8Array([7, 8]).buffer);
    };
    socket.onclose = (e) => say("socket", e.code, e.reason, e.wasClean);
"#;

/// Lets a page go on until it said so many things.
fn hear(text: &str, wanted: usize) -> Vec<String> {
    let say = r#"function say(...all) { setTimeout(() => note(all.join(" "))); }"#;
    let (mut app, mut all) = run(&format!("{text}\n{say}"), 1);
    let began = std::time::Instant::now();
    while all.len() < wanted && began.elapsed().as_secs() < 20 {
        std::thread::sleep(std::time::Duration::from_millis(5));
        app.tick(0.005);
        all.extend(notes(&mut app));
    }
    all
}

/// A server of WebSockets that sends everything back.
fn echo() -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap().to_string();
    std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut socket = tungstenite::accept(stream).unwrap();
        while let Ok(message) = socket.read() {
            if message.is_text() || message.is_binary() {
                socket.send(message).unwrap();
            }
        }
    });
    address
}

#[test]
fn pages_talk_to_servers_and_directly_to_each_other() {
    let all = hear(&TALK.replace("ADDRESS", &echo()), 6);
    for wanted in [
        "bytes 7,8",
        "socket 4001 enough true",
        "bob events 100000",
        "ada 1,2,3 connected",
        "closed closed",
        "gone",
    ] {
        assert!(all.iter().any(|one| one == wanted), "{wanted}: {all:?}");
    }
}

#[test]
fn pages_fetch_from_servers() {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let asked = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut bytes = [0; 2000];
        let length = stream.read(&mut bytes).unwrap();
        let text = r#"{"code":"ÄB"}"#;
        let head = "HTTP/1.1 201 Created\r\nContent-Type: application/json\r\n";
        write!(stream, "{head}Content-Length: {}\r\n\r\n{text}", text.len()).unwrap();
        String::from_utf8_lossy(&bytes[..length]).to_string()
    });
    let page = r#"
        import * as THREE from "three";
        const ask = async () => {
          const answer = await fetch("http://ADDRESS/api/rooms?a=1", { method: "POST", body: JSON.stringify({ public: true }), headers: { "X-Key": "k" } });
          say(answer.ok, answer.status, answer.headers.get("content-type"), (await answer.json()).code);
          await fetch("lang/de.json").catch((problem) => say(problem instanceof TypeError));
          await fetch("http://127.0.0.1:1/").catch((problem) => say(problem instanceof TypeError));
          const stop = new AbortController();
          const stopped = fetch("http://ADDRESS/", { signal: stop.signal }).catch((problem) => say(problem.name));
          stop.abort();
          await stopped;
        };
        ask();
        const url = new URL("../b/./c?x=1#y", "HTTPS://me:pw@Example.com:443/a/d/e?z");
        say(url.href, url.host, url.origin, new URL("/q", url).href, URL.canParse("no"));
        url.searchParams.set("x", "2 3");
        say(url.search, new URL("http://[::1]:8787").host);
        const text = "aä€😀";
        say(new TextDecoder().decode(new TextEncoder().encode(text)) === text, new TextEncoder().encode(text).length);
        say(new TextDecoder().decode(new Uint8Array([65, 0xff, 0xe2, 0x82, 66])));
        say(btoa("ab"), btoa("abc"), btoa("abcd"), atob(btoa("a\xffb")) === "a\xffb");
        const [one, two] = [0, 0].map(() => crypto.getRandomValues(new Uint8Array(16)).join());
        say(one !== two, /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/.test(crypto.randomUUID()));
    "#;
    let all = hear(&page.replace("ADDRESS", &address.to_string()), 10);
    let asked = asked.join().unwrap();
    assert!(asked.starts_with("POST /api/rooms?a=1 HTTP/1.1"), "{asked}");
    assert!(asked.contains("x-key: k\r\n") && asked.ends_with(r#"{"public":true}"#));
    assert_eq!(
        all,
        [
            "https://me:pw@example.com/a/b/c?x=1#y example.com https://example.com https://me:pw@example.com/q false",
            "?x=2%203 [::1]:8787",
            "true 10",
            "A\u{fffd}\u{fffd}B",
            "YWI= YWJj YWJjZA== true",
            "true true",
            "true 201 application/json ÄB",
            "true",
            "true",
            "AbortError",
        ]
    );
}

/// Every kind of node once, calculated at once and looked at.
#[test]
fn pages_calculate_their_own_sound() {
    let page = r#"
        import * as THREE from "three";
        const RATE = 48000, said = [];
        const say = (text) => said.push(String(text));
        const tell = () => { said.splice(0).forEach((text) => note(text)); requestAnimationFrame(tell); };
        tell();
        const loudest = (buffer) => buffer.getChannelData(0).reduce((most, value) => Math.max(most, Math.abs(value)), 0);
        const listen = async (name, make, channels = 1) => {
          const all = new OfflineAudioContext(channels, RATE / 10, RATE);
          const tone = all.createOscillator();
          tone.frequency.value = 1000;
          const end = make(all, tone);
          if (end) end.connect(all.destination);
          tone.start();
          const sound = await all.startRendering();
          say(`${name} ${loudest(sound).toFixed(2)}`);
          return sound;
        };
        const through = (kind, values = {}) => (all, tone) => {
          const node = all[`create${kind}`]();
          for (const [name, value] of Object.entries(values)) node[name] instanceof AudioParam ? (node[name].value = value) : (node[name] = value);
          tone.connect(node);
          return node;
        };
        (async () => {
          await listen("tone", (_, tone) => tone);
          await listen("gain", through("Gain", { gain: 0.25 }));
          await listen("lowpass", through("BiquadFilter", { frequency: 100 }));
          await listen("shaper", through("WaveShaper", { curve: Float32Array.of(-0.5, 0, 0.5), oversample: "4x" }));
          await listen("delay", (all, tone) => tone.connect(all.createDelay(1)));
          await listen("pan", through("StereoPanner", { pan: 1 }), 2);
          await listen("place", through("Panner", { refDistance: 1, positionX: 0, positionZ: -4 }), 2);
          await listen("compressor", through("DynamicsCompressor", { threshold: -50 }));
          await listen("split", (all, tone) => { const [split, join] = [all.createChannelSplitter(2), all.createChannelMerger(2)]; tone.connect(split); split.connect(join, 0, 0); return join; }, 2);
          await listen("modulated", (all, tone) => { const gain = all.createGain(); gain.gain.value = 0; tone.connect(gain.gain); const one = all.createConstantSource(); one.connect(gain); one.start(); return gain; });
          await listen("iir", (all, tone) => tone.connect(all.createIIRFilter([0.5, 0], [1, 0])));

          // One that plays along, with its end.
          const live = new AudioContext();
          say(live.state);
          const source = live.createBufferSource(), ear = live.createAnalyser();
          source.buffer = live.createBuffer(1, 4800, RATE);
          source.buffer.getChannelData(0).fill(0.5);
          source.connect(ear).connect(live.destination);
          source.onended = () => {
            const heard = new Float32Array(ear.fftSize);
            ear.getFloatTimeDomainData(heard);
            say(`ended after ${live.currentTime > 0.09 && live.currentTime < 0.5}, heard ${heard.includes(0.5)}`);
          };
          source.start(live.currentTime + 0.05);
          const fade = live.createGain().gain;
          fade.linearRampToValueAtTime(0, live.currentTime + 100);
          say(`fades ${fade.value.toFixed(1)}`);
          try { source.start(); } catch (problem) { say(problem.name); }
          const input = new THREE.AudioListener().getInput();
          say(input instanceof GainNode);
          await live.decodeAudioData(new ArrayBuffer(8)).catch((problem) => say(problem.name));
        })();
    "#;
    let mut app = app(&[("scripts/page.js", page)]);
    app.world.insert_resource(Assets::<Image>::default());
    app.world.insert_resource(real_audio::Audio::silent());
    app.add_plugin(real_audio::plugin);
    add(&mut app, "Page", "scripts/page.js");
    let mut all = Vec::new();
    // What is calculated beside the game takes a moment.
    for _ in 0..400 {
        app.tick(0.02);
        all.extend(notes(&mut app));
        std::thread::sleep(std::time::Duration::from_millis(5));
        if all.len() == 18 {
            break;
        }
    }
    let wanted = [
        "tone 1.00",
        "gain 0.25",
        "lowpass 0.0",
        "shaper 0.50",
        "delay 1.00",
        "pan 0.00",
        "place 0.18",
        "compressor",
        "split 1.00",
        "modulated 1.00",
        "iir 0.50",
        "running",
        "fades 1.0",
        "InvalidStateError",
        "true",
    ];
    for (heard, wanted) in all.iter().zip(wanted) {
        assert!(heard.starts_with(wanted), "{all:#?}");
    }
    assert!(all.contains(&"EncodingError".into()), "{all:#?}");
    assert!(
        all.contains(&"ended after true, heard true".into()),
        "{all:#?}"
    );
}

/// Runs a page together with other scripts of its project, until it said so many things.
fn with_files(page: &str, files: &[(&str, &str)], wanted: usize) -> Vec<String> {
    let page = format!(r#"import * as THREE from "three"; {page}"#);
    let mut all = vec![("scripts/page.js", page.as_str())];
    all.extend(files);
    let mut app = app(&all);
    app.world.insert_resource(Assets::<Image>::default());
    add(&mut app, "Page", "scripts/page.js");
    let mut said = Vec::new();
    let began = std::time::Instant::now();
    while said.len() < wanted && began.elapsed().as_secs() < 20 {
        app.tick(0.005);
        said.extend(notes(&mut app));
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    said
}

#[test]
fn workers_answer_with_all_kinds_of_values() {
    let worker = r#"
        importScripts("twice.js");
        loose = "loose";
        addEventListener("message", ({ data }) => {
          const { bytes, many, self: own } = data;
          const list = Float32Array.from(many, twice);
          postMessage({
            kinds: [own === data, data.when instanceof Date, data.map.get("a")[0], data.set.has(3), data.big + 1n, data.none === undefined, Object.is(data.zero, -0), data.endless],
            sum: bytes.reduce((a, b) => a + b), list, name, loose, page: typeof document,
          }, [list.buffer]);
        });
        const canvas = new OffscreenCanvas(4, 4), c = canvas.getContext("2d");
        c.fillStyle = "red";
        c.fillRect(0, 0, 4, 4);
        setTimeout(() => Promise.resolve().then(() => postMessage(c.getImageData(1, 1, 1, 1).data)), 5);
    "#;
    let page = r#"
        const worker = new Worker("helper.js", { name: "Ada" });
        const bytes = new Uint8Array([9, 1, 2, 3]).subarray(1), many = new Float32Array([1, 2.5]);
        const data = { bytes, many, when: new Date(5), map: new Map([["a", [7]]]), set: new Set([3]), big: 2n ** 70n, none: undefined, zero: -0, endless: Infinity };
        data.self = data;
        let count = 0;
        worker.onmessage = ({ data }) => {
          if (data instanceof Uint8ClampedArray) note("red " + data.join());
          else note([...data.kinds, data.sum, data.list.constructor.name, data.list.join(), data.name, data.loose, data.page].join(" "));
          if (++count === 2) { worker.terminate(); note("given " + many.length); }
        };
        worker.postMessage(data, [many.buffer]);
    "#;
    let files = [
        ("scripts/helper.js", worker),
        ("scripts/twice.js", "function twice(x) { return x * 2; }"),
    ];
    let mut said = with_files(page, &files, 3);
    said.sort();
    let kinds =
        "true true 7 true 1180591620717411303425 true true Infinity 6 Float32Array 2,5 Ada loose undefined";
    assert_eq!(said, ["given 0", "red 255,0,0,255", kinds]);
}

#[test]
fn mistakes_of_workers_reach_the_page() {
    let page = r#"
        const all = { broken: "broken.js", missing: "nowhere.js", late: "late.js", module: "module.js" };
        for (const [name, file] of Object.entries(all)) {
          const worker = new Worker(file);
          worker.onerror = (e) => note(`${name} ${e.filename}:${e.lineno} ${e.message}`);
          worker.postMessage(1);
        }
        try { new Worker("late.js").postMessage(() => 1); } catch (e) { note(e.name); }
    "#;
    let files = [
        ("scripts/broken.js", "\nlet = = 3;"),
        ("scripts/late.js", "onmessage = () => {\n  gone();\n};"),
        ("scripts/module.js", "import { a } from \"./late.js\";"),
    ];
    let said = with_files(page, &files, 5);
    for wanted in [
        "DataCloneError",
        "broken scripts/broken.js:2 ",
        "late scripts/late.js:2 ",
        "missing :0 there is no script named `nowhere.js`",
        "module ",
    ] {
        assert!(
            said.iter().any(|one| one.starts_with(wanted)),
            "{wanted}: {said:?}"
        );
    }
}

/// The game goes on beside one that never ends, and gets rid of it.
#[test]
fn a_worker_without_an_end_can_be_ended() {
    let page = r#"
        const code = "postMessage('begun'); for (;;) {}";
        const address = URL.createObjectURL(new Blob([code], { type: "text/javascript" }));
        const worker = new Worker(address);
        URL.revokeObjectURL(address);
        worker.onmessage = ({ data }) => { note(data); worker.terminate(); setTimeout(() => note("goes on"), 50); };
        const ticks = new Worker(URL.createObjectURL(new Blob(["let n = 0; setInterval(() => { postMessage(++n); if (n === 3) close(); }, 1)"])));
        ticks.onmessage = ({ data }) => { if (data === 3) note("three"); if (data > 3) note("too many"); };
    "#;
    let mut said = with_files(page, &[], 3);
    said.sort();
    assert_eq!(said, ["begun", "goes on", "three"]);
}

/// What is done outside JavaScript on computers gives the same as in browsers.
/// Lists with 64 bits are always changed by JavaScript.
#[test]
fn shapes_change_alike_in_both_ways() {
    let (_, notes) = run(
        r#"
        import * as THREE from "three";
        import { mergeVertices } from "three/addons/utils/BufferGeometryUtils.js";
        const near = (a, b) => a.length === b.length && a.every((v, i) => Math.abs(v - b[i]) < 1e-5);
        const lists = (shape) => [shape.index?.array ?? [], ...["position", "normal", "uv"].map((name) => shape.attributes[name].array)].map((all) => [...all]);
        const slow = (shape) => {
          const other = shape.clone();
          for (const [name, one] of Object.entries(shape.attributes)) other.setAttribute(name, new THREE.BufferAttribute(new Float64Array(one.array), one.itemSize));
          return other;
        };
        const same = (what, change) => {
          for (const made of [new THREE.TorusGeometry(2, 0.5, 7, 9), new THREE.BoxGeometry(1, 2, 3, 2, 1, 2)]) {
            const [a, b] = [made, slow(made)].map((shape) => change(shape) ?? shape);
            for (const shape of [a, b]) { shape.computeBoundingBox(); shape.computeBoundingSphere(); }
            const others = lists(b);
            const alike = lists(a).every((all, i) => near(all, others[i]));
            const around = near([...a.boundingBox.min.toArray(), ...a.boundingBox.max.toArray(), a.boundingSphere.radius], [...b.boundingBox.min.toArray(), ...b.boundingBox.max.toArray(), b.boundingSphere.radius]);
            note(`${what} ${alike && around}`);
          }
        };
        const turn = new THREE.Matrix4().makeRotationY(0.7).scale(new THREE.Vector3(1, 2, -3)).setPosition(4, 5, 6);
        same("move", (shape) => shape.applyMatrix4(turn));
        same("flat", (shape) => shape.toNonIndexed());
        same("normals", (shape) => shape.computeVertexNormals());
        same("flat normals", (shape) => { const flat = shape.toNonIndexed(); flat.computeVertexNormals(); return flat; });
        same("weld", (shape) => mergeVertices(shape.toNonIndexed()));
        const wrong = new THREE.BoxGeometry();
        wrong.setIndex([0, 1, 9999]);
        try { wrong.computeVertexNormals(); note("missed"); } catch { note("noticed"); }
        wrong.toNonIndexed();
        note("end");
        "#,
        2,
    );
    let mut wanted = Vec::new();
    for what in ["move", "flat", "normals", "flat normals", "weld"] {
        wanted.extend([format!("{what} true"), format!("{what} true")]);
    }
    // V8 changes all lists itself, and as in browsers, it does not mind a wrong number.
    let wrong = if cfg!(feature = "v8") {
        "missed"
    } else {
        "noticed"
    };
    wanted.extend([wrong.to_string(), "end".to_string()]);
    assert_eq!(notes, wanted);
}

/// Matrices, the places of objects, what a camera sees and rays, calculated by the engine and by JavaScript.
/// Lists with 32 bits are always left to JavaScript.
#[test]
fn places_and_rays_are_alike_in_both_ways() {
    let (_, notes) = run(
        r#"
        import * as THREE from "three";
        const near = (a, b) => a.length === b.length && a.every((v, i) => Math.abs(v - b[i]) < 1e-4);
        const some = (n) => new THREE.Matrix4().makeRotationY(n).scale(new THREE.Vector3(1, n, -2)).setPosition(n, 5, 6);
        const slow = (m) => { const other = m.clone(); other.elements = Float32Array.from(m.elements); return other; };
        const [a, b] = [some(0.7), some(2)];
        note(`multiply ${near(a.clone().multiply(b).elements, [...slow(a).multiply(slow(b)).elements])}`);
        note(`invert ${near(a.clone().invert().elements, [...slow(a).invert().elements])}`);
        note(`flat ${new THREE.Matrix4().makeScale(1, 0, 1).invert().elements.every((v) => v === 0)}`);
        note(`copy ${near([...slow(a).copy(b).elements], b.elements)}`);

        // Each has something of its own, and each has a child.
        const kinds = {
          usual: () => {},
          still: (o) => { o.matrixAutoUpdate = false; o.matrix.setPosition(9, 9, 9); o.matrixWorldNeedsUpdate = true; },
          set: (o) => { o.matrixWorldAutoUpdate = false; o.matrixWorld.setPosition(1, 2, 3); },
          single: (o) => { o.matrix.elements = new Float32Array(16); },
          own: (o) => { o.updateMatrixWorld = function (force) { THREE.Object3D.prototype.updateMatrixWorld.call(this, force); note("own way"); }; },
        };
        for (const [name, change] of Object.entries(kinds)) {
          const [top, object, child] = [new THREE.Group(), new THREE.Group(), new THREE.Group()];
          for (const [i, one] of [top, object, child].entries()) { one.position.set(i, 2, 3); one.rotation.set(0.1, i, 0.3); one.scale.set(1, 2, 1 + i); }
          top.add(object); object.add(child);
          change(object);
          top.updateMatrixWorld(true);
          const own = name === "still" ? new THREE.Matrix4().setPosition(9, 9, 9) : new THREE.Matrix4().compose(object.position, object.quaternion, object.scale);
          const world = name === "set" ? new THREE.Matrix4().setPosition(1, 2, 3) : top.matrixWorld.clone().multiply(own);
          const last = world.clone().multiply(new THREE.Matrix4().compose(child.position, child.quaternion, child.scale));
          note(`${name} ${near([...object.matrixWorld.elements], world.elements) && near([...child.matrixWorld.elements], last.elements)}`);
        }

        const shapes = [new THREE.TorusGeometry(2, 0.5, 7, 9), new THREE.TorusGeometry(2, 0.5, 7, 9).toNonIndexed()];
        for (const side of [THREE.FrontSide, THREE.BackSide, THREE.DoubleSide]) for (const quick of shapes) {
          const other = quick.clone();
          other.setAttribute("position", new THREE.BufferAttribute(new Float64Array(quick.attributes.position.array), 3));
          const hits = [quick, other].map((shape) => {
            const mesh = new THREE.Mesh(shape, new THREE.MeshBasicMaterial({ side }));
            mesh.position.set(1, 0, 0); mesh.scale.set(1, 1.5, 1); mesh.updateMatrixWorld();
            const all = [];
            for (let i = 0; i < 40; i++) {
              const ray = new THREE.Raycaster(new THREE.Vector3(Math.sin(i) * 5, Math.cos(i * 3) * 4, 6), new THREE.Vector3(-Math.sin(i) * 0.5, Math.cos(i) * 0.3, -1).normalize());
              for (const hit of ray.intersectObject(mesh)) all.push(hit.distance, hit.faceIndex);
            }
            return all;
          });
          note(`rays ${hits[0].length > 10 && near(...hits)}`);
        }
        "#,
        2,
    );
    let mut wanted = Vec::from(
        [
            "multiply", "invert", "flat", "copy", "usual", "still", "set", "single",
        ]
        .map(|what| format!("{what} true")),
    );
    wanted.extend(["own way".to_string(), "own true".to_string()]);
    wanted.extend(vec!["rays true".to_string(); 6]);
    assert_eq!(notes, wanted);
}

/// A material that stayed the same is not described anew, but nothing that a page changes later is missed.
#[test]
fn materials_that_rested_still_change() {
    let page = r#"
        import * as THREE from "three";
        const [scene, camera, renderer] = [new THREE.Scene(), new THREE.PerspectiveCamera(), new THREE.WebGLRenderer()];
        const plain = new THREE.MeshStandardMaterial({ color: 0xff0000, roughness: 0.5 });
        const own = new THREE.ShaderMaterial({
          uniforms: { strength: { value: 0.25 }, tint: { value: new THREE.Color(1, 0, 0) }, turn: { value: new THREE.Matrix3() } },
          vertexShader: "void main() { gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }",
          fragmentShader: "uniform float strength; uniform vec3 tint; uniform mat3 turn; void main() { gl_FragColor = vec4(turn * tint * strength, 1.0); }",
        });
        for (const material of [plain, own]) { const mesh = new THREE.Mesh(new THREE.BoxGeometry(), material); mesh.position.z = -5; scene.add(mesh); }
        const hidden = new THREE.Group(); hidden.visible = false; hidden.add(new THREE.Mesh(new THREE.SphereGeometry(), new THREE.MeshBasicMaterial())); scene.add(hidden);
        const changes = {
          6: () => plain.color.set(0x00ff00), 9: () => { plain.roughness = 0.75; }, 12: () => { own.uniforms.strength.value = 0.5; },
          15: () => own.uniforms.tint.value.set(0, 1, 0), 18: () => { hidden.visible = true; },
        };
        let n = 0;
        renderer.setAnimationLoop(() => { changes[++n]?.(); renderer.render(scene, camera); });
    "#;
    let look = |frames: usize| {
        let (mut app, _) = run(page, frames);
        let mut shown = app.world.query::<&MeshRenderer>();
        let shown: Vec<_> = shown.iter(&app.world).map(|shown| shown.material).collect();
        let materials = app.world.resource::<Assets<Material>>();
        let all: Vec<Material> = shown
            .iter()
            .filter_map(|handle| materials.get(*handle).cloned())
            .collect();
        let plain = all
            .iter()
            .find(|one| one.shader.is_none() && one.surface == Surface::Lit);
        let plain = plain.expect("the usual material");
        let own = all
            .iter()
            .find(|one| one.shader.is_some())
            .expect("its own shader");
        (
            plain.color,
            plain.params.y,
            format!("{:?}", own.numbers),
            all.len(),
        )
    };
    let steps = [5, 8, 11, 14, 17, 20].map(look);
    assert!(steps[0].0.x > 0.9 && steps[0].0.y < 0.1);
    assert!(steps[1].0.x < 0.1 && steps[1].0.y > 0.9, "{:?}", steps[1].0);
    assert!((steps[1].1 - 0.5).abs() < 0.01 && (steps[2].1 - 0.75).abs() < 0.01);
    assert_eq!(steps[0].2, steps[2].2);
    assert_ne!(steps[2].2, steps[3].2, "a number of a shader");
    assert_ne!(steps[3].2, steps[4].2, "a color of a shader");
    assert_eq!((steps[4].3, steps[5].3), (2, 3), "what was hidden");
}

/// What was not shown for long is forgotten, and described again once it comes back, like the gun of somebody who used
/// another one meanwhile.
#[test]
fn forgotten_materials_are_described_again() {
    let page = r#"
        import * as THREE from "three";
        const [scene, camera, renderer] = [new THREE.Scene(), new THREE.PerspectiveCamera(), new THREE.WebGLRenderer()];
        const plain = new THREE.MeshStandardMaterial({ color: 0x00ff00 });
        const own = new THREE.ShaderMaterial({
          uniforms: { strength: { value: 0.25 } },
          vertexShader: "void main() { gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }",
          fragmentShader: "uniform float strength; void main() { gl_FragColor = vec4(strength); }",
        });
        const gun = new THREE.Group();
        for (const material of [plain, own]) { const mesh = new THREE.Mesh(new THREE.BoxGeometry(), material); mesh.position.z = -5; gun.add(mesh); }
        scene.add(gun);
        let n = 0;
        renderer.setAnimationLoop(() => {
          // A material that is thrown away is forgotten sooner, and may be used again.
          if (++n === 6) { gun.visible = false; plain.dispose(); own.dispose(); }
          if (n === 130) gun.visible = true;
          renderer.render(scene, camera);
        });
    "#;
    let look = |frames: usize| {
        let (mut app, _) = run(page, frames);
        let mut shown = app.world.query::<&MeshRenderer>();
        let shown: Vec<_> = shown.iter(&app.world).map(|shown| shown.material).collect();
        let materials = app.world.resource::<Assets<Material>>();
        let mut all: Vec<String> = shown
            .iter()
            .filter_map(|handle| materials.get(*handle))
            .map(|one| format!("{} {} {:?}", one.color, one.shader.is_some(), one.numbers))
            .collect();
        all.sort();
        all
    };
    let before = look(5);
    assert_eq!(before.len(), 2);
    assert_eq!(before, look(134));
}

/// Sprites look at the camera in every picture, also when nothing but the camera moves.
#[test]
fn sprites_that_rest_still_face_the_camera() {
    let page = r#"
        import * as THREE from "three";
        const [scene, camera, renderer] = [new THREE.Scene(), new THREE.PerspectiveCamera(), new THREE.WebGLRenderer()];
        scene.add(new THREE.Sprite(new THREE.SpriteMaterial({ depthTest: false })));
        camera.position.z = 5;
        let n = 0;
        renderer.setAnimationLoop(() => {
          if (++n === 6) { camera.position.z = -5; camera.lookAt(0, 0, 0); }
          renderer.render(scene, camera);
        });
    "#;
    let front = |frames: usize| {
        let (mut app, _) = run(page, frames);
        let mut shown = app.world.query::<(&MeshRenderer, &GlobalTransform)>();
        let (_, place) = shown.single(&app.world).expect("one sprite");
        place.0.transform_vector3(Vec3::Z).z
    };
    assert!(front(5) > 0.9);
    assert!(front(9) < -0.9, "seen from behind it has to turn");
}

/// Whatever stays the same is only looked at by the engine. Each of these changes has to reach it all the same.
#[test]
fn things_that_rested_still_change() {
    let page = r#"
        import * as THREE from "three";
        const [scene, camera, renderer] = [new THREE.Scene(), new THREE.PerspectiveCamera(), new THREE.WebGLRenderer()];
        renderer.shadowMap.enabled = true;
        const group = new THREE.Group(), near = new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial());
        const other = new THREE.Mesh(near.geometry, near.material);
        near.castShadow = near.receiveShadow = other.receiveShadow = true;
        group.add(near);
        // Copies, and one that a function of the page changes before it is drawn.
        const copies = new THREE.InstancedMesh(new THREE.BoxGeometry(), new THREE.MeshBasicMaterial({ transparent: true }), 3);
        const place = (i, x) => { copies.setMatrixAt(i, new THREE.Matrix4().makeTranslation(x, 0, 0)); copies.instanceMatrix.needsUpdate = true; };
        for (let i = 0; i < 3; i++) place(i, i * 2);
        const told = new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshBasicMaterial());
        let tone = 0x111111;
        told.onBeforeRender = () => { told.material.color.set(tone); };
        const late = new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshBasicMaterial());
        scene.add(group, other, copies, told, late);
        const changes = [
          () => { group.position.x = 3; },
          () => { near.material.color.set(0x00ff00); },
          () => { near.material = new THREE.MeshBasicMaterial({ color: 0x0000ff }); },
          () => { near.geometry = new THREE.SphereGeometry(); },
          () => { near.geometry.setIndex([0, 1, 2]); },
          () => { near.castShadow = false; },
          () => { other.receiveShadow = false; },
          () => { near.renderOrder = 5; },
          () => { near.frustumCulled = false; },
          () => { group.visible = false; },
          () => { group.visible = true; },
          () => { near.layers.set(3); },
          () => { group.remove(near); scene.add(near); near.layers.set(0); },
          () => { near.matrixAutoUpdate = false; near.matrix.makeTranslation(0, 7, 0); near.matrixWorldNeedsUpdate = true; },
          () => { renderer.shadowMap.enabled = false; near.castShadow = true; near.material = other.material; },
          () => place(1, 9),
          () => { copies.count = 2; },
          () => { copies.setColorAt(0, new THREE.Color(1, 0, 0)); },
          () => { copies.setColorAt(0, new THREE.Color(0, 1, 0)); copies.instanceColor.needsUpdate = true; },
          () => { copies.position.y = 4; },
          () => { copies.material.opacity = 0.5; },
          () => { copies.material.opacity = 1; copies.material.side = THREE.DoubleSide; },
          () => { copies.visible = false; },
          () => { copies.visible = true; },
          () => { tone = 0x222222; },
          () => { told.position.x = 2; },
          () => { late.onBeforeRender = () => { late.material.color.set(tone); }; },
        ];
        let n = 0;
        renderer.setAnimationLoop(() => {
          if (++n % 4 === 0) changes[n / 4 - 1]?.();
          renderer.render(scene, camera);
          const { calls, triangles } = renderer.info.render;
          note(`${calls} ${triangles}`);
        });
    "#;
    const CHANGES: usize = 27;
    let mut app = app(&[("scripts/page.js", page)]);
    app.world.insert_resource(Assets::<Image>::default());
    add(&mut app, "Page", "scripts/page.js");
    let mut was = Vec::new();
    for frame in 1..=CHANGES * 4 + 3 {
        app.tick(0.1);
        let world = &mut app.world;
        let mut query = world.query::<(
            &MeshRenderer,
            &FixedMatrix,
            Option<&Layers>,
            Option<&DrawOrder>,
            Option<&Tint>,
            (Has<NoShadow>, Has<AlwaysDrawn>),
        )>();
        let (meshes, materials) = (
            world.resource::<Assets<Mesh>>(),
            world.resource::<Assets<Material>>(),
        );
        let now: Vec<String> = query
            .iter(world)
            .map(|(shown, place, layers, order, tint, flags)| {
                let corners = meshes.get(shown.mesh).map(|mesh| mesh.indices.len());
                let material = materials.get(shown.material);
                format!(
                    "{corners:?} {material:?} {:?} {layers:?} {order:?} {tint:?} {flags:?}",
                    place.0
                )
            })
            .collect();
        // Everything rests for three pictures, and then something changes.
        if frame > 2 {
            assert_eq!(now != was, frame % 4 == 0, "picture {frame}: {now:#?}");
        }
        was = now;
    }
}
