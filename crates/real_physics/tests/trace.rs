use real_engine::prelude::*;
use real_physics::prelude::*;
#[test]
fn trace() {
    for width in [0.02, 0.1, 0.2, 0.3] {
        let mut app = App::new();
        app.add_plugin(real_physics::plugin);
        app.world.spawn((Transform::from_xyz(0.0, -0.5, 0.0), Collider::cuboid(Vec3::new(40.0, 1.0, 40.0))));
        app.world.spawn((Transform::from_xyz(4.0, 0.1, 0.0), Collider::cuboid(Vec3::new(4.0, 0.2, 4.0))));
        let p = app.world.spawn((Transform::from_xyz(1.0, 0.92, 0.0), CharacterController { step_width: width, ..Default::default() }, Collider::capsule(0.3, 1.8))).id();
        let mut line = String::new();
        for i in 0..40 {
            app.world.get_mut::<Velocity>(p).unwrap().linear.x = 3.0;
            app.tick(1.0001 / 60.0);
            let t = app.world.get::<Transform>(p).unwrap().translation;
            let g = app.world.get::<CharacterState>(p).unwrap().grounded;
            if i > 10 { line += &format!("{:.2},{:.2}{} ", t.x, t.y, if g { "g" } else { "-" }); }
        }
        println!("width {width}: {line}");
    }
}