use real_geometry::{from_markdown, Property};
use real_physics::RigidBody;
use real_scene::{capture, Scenes};

use super::*;

/// A slab as wide as `width`, on legs of another material.
const TABLE: &str = "
## Variables
- width: number = 4, shown
- where: curve = [[0, 0, 0], [1, 0, 0]]

## Steps
- slab = box(size: [width, 1, 4])
- leg = material(shape: transform(shape: box(), move: [0, -1, 0]), material: \"wood.material.ron\")
- result(shape: join shapes(shape_1: slab, shape_2: leg))
";
const FILE: &str = "models/table.geometry.ron";
const SCENE: &str = r#"(version: 1, entities: [
    (name: Some("Table"), components: {
        "GeometryNodes": (file: "models/table.geometry.ron", settings: {
            "width": Number(6.0),
            "where": Curve((points: [(0.0, 0.0, 0.0), (0.0, 0.0, 2.0)])),
        }),
        "MeshCollider": (),
    }),
    (name: Some("Ball"), components: {
        "Transform": (translation: (2.5, 3.0, 0.0)),
        "RigidBody": (linear_damping: 0.5), "Collider": (shape: Sphere(radius: 0.5)),
    }),
])"#;

fn app() -> (App, Entity) {
    let mut app = App::new();
    app.insert_resource(real_audio::Audio::silent());
    let table = from_markdown(TABLE).unwrap().graph.write();
    let files = [
        ("project.ron", "(main_scene: \"a.scene.ron\")"),
        ("wood.material.ron", "()"),
        (FILE, &*table),
        ("a.scene.ron", SCENE),
    ];
    let files = files.map(|(name, text)| (name.to_string(), text.into()));
    crate::add_files(&mut app, files.into()).unwrap();
    let mut all = app
        .world
        .query_filtered::<Entity, (With<GeometryNodes>, Allow<Disabled>)>();
    let table = all.single(&app.world).unwrap();
    (app, table)
}

/// The names of its materials, and how wide it is.
fn shown(app: &App, table: Entity) -> (Vec<&str>, f32) {
    let world = &app.world;
    let (materials, meshes) = (
        world.resource::<Assets<Material>>(),
        world.resource::<Assets<Mesh>>(),
    );
    let mut names = Vec::new();
    let mut width = 0.0_f32;
    for part in world.get::<Children>(table).into_iter().flatten() {
        assert!(world.get::<Generated>(*part).is_some());
        let shown = world.get::<MeshRenderer>(*part).unwrap();
        names.push(materials.name(shown.material).unwrap());
        for vertex in &meshes.get(shown.mesh).unwrap().vertices {
            width = width.max(vertex.position[0] * 2.0);
        }
    }
    (names, width)
}

fn set(app: &mut App, table: Entity, width: f64) {
    let mut nodes = app.world.get_mut::<GeometryNodes>(table).unwrap();
    let width = Property::Number(width);
    nodes.settings.insert("width".into(), width);
}

fn both(width: f32) -> (Vec<&'static str>, f32) {
    (vec!["default", "wood.material.ron"], width)
}

#[test]
fn a_scene_shows_the_model_with_its_own_values() {
    let (mut app, table) = app();
    // Before the first frame.
    assert_eq!(shown(&app, table), both(6.0));
    for _ in 0..180 {
        app.tick(1.0 / 60.0);
    }
    let height = |app: &mut App| {
        let mut ball = app.world.query_filtered::<&Transform, With<RigidBody>>();
        ball.single(&app.world).unwrap().translation.y
    };
    // It lies on a part that is only there because of the value.
    assert!((height(&mut app) - 1.0).abs() < 0.05);

    // Its values are saved, its parts are not.
    let id = app.world.resource::<Scenes>().shown;
    let saved = capture(&mut app.world, id).unwrap();
    assert_eq!(saved.entities.len(), 2);
    let kept = saved.entities[0].components["GeometryNodes"]
        .into_rust::<GeometryNodes>()
        .unwrap();
    assert_eq!(&kept, app.world.get::<GeometryNodes>(table).unwrap());

    // Smaller again, the ball has nothing below it any more.
    set(&mut app, table, 2.0);
    for _ in 0..60 {
        app.tick(1.0 / 60.0);
    }
    assert_eq!(shown(&app, table), both(2.0));
    assert!(height(&mut app) < 0.0);

    app.world.entity_mut(table).remove::<GeometryNodes>();
    app.world.flush();
    assert_eq!(shown(&app, table).0.len(), 0);
}

#[test]
fn a_changed_file_and_a_new_material_show_at_once() {
    let (mut app, table) = app();
    let world = &mut app.world;
    let change = |world: &mut World, from: &str, to: &str| {
        let graph = from_markdown(&TABLE.replace(from, to)).unwrap().graph;
        let mut graphs = world.resource_mut::<Assets<Graph>>();
        graphs.add_named(FILE, graph);
    };
    change(world, "[width, 1, 4]", "[width * 2, 1, 4]");
    app.tick(0.0);
    assert_eq!(shown(&app, table), both(12.0));
    // With a mistake in the graph, it stays as it is.
    change(&mut app.world, "[width, 1, 4]", "[1 / 0, 1, 4]");
    app.tick(0.0);
    assert_eq!(shown(&app, table), both(12.0));

    change(&mut app.world, "wood", "stone");
    app.tick(0.0);
    assert_eq!(shown(&app, table).0, ["default", "default"]);
    let mut materials = app.world.resource_mut::<Assets<Material>>();
    materials.add_named("stone.material.ron", Material::rock());
    app.tick(0.0);
    assert_eq!(shown(&app, table).0, ["default", "stone.material.ron"]);
}

#[test]
fn the_same_values_share_a_model_and_unused_meshes_are_used_again() {
    let (mut app, table) = app();
    let nodes = app.world.get::<GeometryNodes>(table).unwrap().clone();
    let twin = app.world.spawn(nodes).id();
    app.world.flush();
    let meshes = |app: &App, of: Entity| -> Vec<Handle<Mesh>> {
        let parts = app.world.get::<Children>(of).unwrap().iter();
        parts
            .map(|part| app.world.get::<MeshRenderer>(part).unwrap().mesh)
            .collect()
    };
    assert_eq!(meshes(&app, table), meshes(&app, twin));
    let count = |app: &App| app.world.resource::<Assets<Mesh>>().count();
    let mut most = 0;
    for step in 0..100 {
        set(&mut app, table, 10.0 + step as f64);
        app.tick(0.0);
        assert_eq!(shown(&app, table), both(10.0 + step as f32));
        if step == SPARE {
            most = count(&app);
        }
    }
    assert_eq!(count(&app), most);
    // The other one kept its own all the time.
    assert_eq!(shown(&app, twin), both(6.0));
}

#[test]
fn a_change_is_built_in_the_background() {
    let (mut app, table) = app();
    app.tick(0.0);
    set(&mut app, table, 8.0);
    assert!(refresh_geometry(&mut app.world, false));
    // The old one stays until then.
    assert_eq!(shown(&app, table), both(6.0));
    let started = web_time::Instant::now();
    while refresh_geometry(&mut app.world, false) {
        assert!(started.elapsed().as_secs() < 20, "it never came");
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert_eq!(shown(&app, table), both(8.0));
}

/// Shows what is built in the background, as a game with a window does.
fn frame(app: &mut App) {
    refresh_geometry(&mut app.world, false);
    std::thread::sleep(std::time::Duration::from_millis(1));
}

#[test]
fn values_that_change_all_the_time_show_on_the_way() {
    let (mut app, table) = app();
    let nodes = app.world.get::<GeometryNodes>(table).unwrap().clone();
    let all: Vec<Entity> = (0..MOST_WAITING * 2)
        .map(|_| app.world.spawn(nodes.clone()).id())
        .collect();
    app.world.flush();
    frame(&mut app);
    let started = web_time::Instant::now();
    let mut width = 10.0;
    // Nobody waits for the others, and nobody has to stand still.
    while !all.iter().all(|one| shown(&app, *one).1 > 30.0) {
        assert!(started.elapsed().as_secs() < 20, "some never came");
        for one in &all {
            width += 0.25;
            set(&mut app, *one, width);
        }
        frame(&mut app);
    }
    let now = shown(&app, table);
    assert_eq!(now, both(6.0));
}

#[test]
fn a_new_object_never_shows_with_the_usual_values() {
    let (mut app, table) = app();
    frame(&mut app);
    let nodes = app.world.get::<GeometryNodes>(table).unwrap().clone();
    let new = app.world.spawn(nodes).id();
    app.world.flush();
    set(&mut app, new, 9.0);
    refresh_geometry(&mut app.world, false);
    assert_eq!(shown(&app, new), both(9.0));
}

#[test]
fn what_is_off_stays_off() {
    let (mut app, table) = app();
    real_scene::set_active(&mut app.world, table, false);
    set(&mut app, table, 3.0);
    app.tick(0.0);
    assert_eq!(shown(&app, table), both(3.0));
    let mut seen = app
        .world
        .query_filtered::<&GeometryPart, Without<Disabled>>();
    assert_eq!(seen.iter(&app.world).count(), 0);
    real_scene::set_active(&mut app.world, table, true);
    assert_eq!(seen.iter(&app.world).count(), 2);
}
