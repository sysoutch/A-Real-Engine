use super::*;
use real_ui::{UiBar, UiScroll};
use real_vehicles::VehiclePart;

fn started(size: (u32, u32), at_sea: bool) -> App {
    let mut app = App::new();
    app.insert_resource(real_audio::Audio::silent());
    game(&mut app, at_sea);
    let mut window = app.world.resource_mut::<WindowState>();
    (window.width, window.height) = size;
    wait(&mut app, 0.2);
    app
}

fn wait(app: &mut App, seconds: f32) {
    for _ in 0..(seconds / crate::STEP) as u32 {
        app.tick(crate::STEP);
    }
}

fn controls(app: &mut App) -> Vec<Control> {
    let mut all = app.world.query::<&Control>();
    all.iter(&app.world).copied().collect()
}

/// Scrolls to a control and presses it with the mouse, a slider near its end.
fn press(app: &mut App, wanted: Control) {
    let mut all = app.world.query::<(Entity, &Control)>();
    let found = all.iter(&app.world).find(|(_, one)| **one == wanted);
    let (entity, _) = found.expect("it is on the screen");
    let mut lists = app.world.query::<(Entity, &mut UiScroll)>();
    let list = lists.iter(&app.world).next().map(|(list, _)| list);
    if let Some(list) = list {
        // Below the head and above the foot, if it is in the list.
        let state = app.world.resource::<UiState>();
        let scale = app
            .world
            .resource::<WindowState>()
            .width
            .min(app.world.resource::<WindowState>().height) as f32
            / real_ui::UNITS;
        let (view, at) = (state.area(list).unwrap(), state.area(entity));
        // What is far outside of the view is not laid out yet.
        let steps = if at.is_some() { 1 } else { 40 };
        if at.is_none() {
            app.world.get_mut::<UiScroll>(list).unwrap().position = 0.0;
        }
        if !view.contains(at.map_or(Vec2::ZERO, |at| at.center())) {
            for step in 0..steps {
                let by = match app.world.resource::<UiState>().area(entity) {
                    Some(at) => (at.center().y - view.center().y) / scale,
                    None => 100.0,
                };
                let mut scroll = app.world.get_mut::<UiScroll>(list).unwrap();
                let is_there = step > 0 && by.abs() < 60.0;
                if !is_there {
                    scroll.position = (scroll.position + by).max(0.0);
                }
                app.tick(crate::STEP);
            }
        }
    }
    let area = app.world.resource::<UiState>().area(entity);
    let area = area.unwrap_or_else(|| panic!("{wanted:?} cannot be reached"));
    let window = app.world.resource::<WindowState>();
    let screen = Vec2::new(window.width as f32, window.height as f32);
    assert!(area.min.min_element() >= 0.0, "{wanted:?} {area:?}");
    assert!(
        (area.min + area.size).cmple(screen + 0.5).all(),
        "{wanted:?} {area:?}"
    );
    let mut at = area.center();
    if matches!(wanted, Control::Slide(_)) {
        at.x += area.size.x * 0.3;
    }
    for down in [false, true, false] {
        let mut input = app.world.resource_mut::<Input>();
        input.cursor = at;
        input.set_mouse(MouseButton::Left, down);
        app.tick(crate::STEP);
    }
    wait(app, 0.1);
}

#[test]
fn every_control_makes_a_vehicle_on_every_screen() {
    for size in [(1280, 800), (390, 844), (844, 390)] {
        for at_sea in [false, true] {
            let mut app = started(size, at_sea);
            for control in controls(&mut app) {
                if matches!(control, Control::Fold) {
                    continue;
                }
                // A surprise could have the very length that the slider gives.
                let usual = Maker::first(at_sea);
                let mut maker = app.world.resource_mut::<Maker>();
                (maker.car, maker.ship) = (usual.car, usual.ship);
                let before = (
                    app.world.resource::<Maker>().car,
                    app.world.resource::<Maker>().ship,
                );
                let moving = app.world.resource::<Maker>().moving;
                let was_on = control.is_on(&mut app.world.resource_mut::<Maker>());
                press(&mut app, control);
                let maker = app.world.resource::<Maker>();
                let changed = before != (maker.car, maker.ship) || moving != maker.moving;
                let no_roof = control == Control::Rack && maker.car.kind == CarKind::Kart;
                assert!(
                    changed || was_on || no_roof,
                    "{control:?} does nothing at {size:?} {at_sea}"
                );
                let (car, ship) = (maker.car, maker.ship);
                let mut built = app
                    .world
                    .query::<(Option<&Car>, Option<&Ship>, &Children)>();
                let vehicles = built.iter(&app.world);
                let vehicles = vehicles.filter(|(a, b, _)| *a == Some(&car) || *b == Some(&ship));
                let children: Vec<Entity> = vehicles.flat_map(|(.., all)| all.to_vec()).collect();
                let is_part = |part: &&Entity| app.world.get::<VehiclePart>(**part).is_some();
                // Four wheels and two bodies.
                assert!(children.iter().filter(is_part).count() >= 6, "{control:?}");
            }
            press(&mut app, Control::Fold);
            assert_eq!(controls(&mut app).len(), 3);
            press(&mut app, Control::Fold);
            assert!(controls(&mut app).len() > 20);
            let mut bars = app.world.query::<&UiBar>();
            assert!(bars
                .iter(&app.world)
                .all(|bar| (0.0..=1.0).contains(&bar.value)));
        }
    }
}

#[test]
fn vehicles_go_around_and_the_view_follows() {
    for at_sea in [false, true] {
        let mut app = started((1280, 800), at_sea);
        press(&mut app, Control::Drive);
        wait(&mut app, 6.0);
        let mut places = app.world.query::<(&GlobalTransform, Has<Ship>, Has<Car>)>();
        let place = places
            .iter(&app.world)
            .find(|(_, ship, car)| if at_sea { *ship } else { *car });
        let place = place.unwrap().0.translation();
        let (middle, radius, _) = WAYS[at_sea as usize];
        let from_middle = Vec2::new(place.x, place.z) - middle;
        assert!((from_middle.length() - radius).abs() < 0.01);
        let start = if at_sea { radius } else { -radius };
        assert!(from_middle.distance(Vec2::new(0.0, start)) > 6.0);
        let maker = app.world.resource::<Maker>();
        assert!(maker.middle.with_y(0.0).distance(place.with_y(0.0)) < 1.0);
    }
}

fn press_key(app: &mut App, key: KeyCode) {
    for down in [true, false] {
        app.world.resource_mut::<Input>().set_key(key, down);
        app.tick(crate::STEP);
    }
    wait(app, 0.1);
}

fn click(app: &mut App, choice: pause::Choice) {
    let mut all = app.world.query::<(Entity, &pause::Choice)>();
    let found = all.iter(&app.world).find(|(_, one)| **one == choice);
    let area = app.world.resource::<UiState>().area(found.unwrap().0);
    let at = area.expect("it is shown").center();
    for down in [false, true, false] {
        let mut input = app.world.resource_mut::<Input>();
        input.cursor = at;
        input.set_mouse(MouseButton::Left, down);
        app.tick(crate::STEP);
    }
    wait(app, 0.1);
}

#[test]
fn a_menu_pauses_everything() {
    use pause::Choice;
    let paused = |app: &App| app.world.resource::<Time>().paused;
    for size in [(1280, 720), (390, 844), (812, 375)] {
        let mut app = started(size, false);
        press(&mut app, Control::Kind(CarKind::Van));
        press(&mut app, Control::Drive);
        for (open, close) in [
            (KeyCode::Escape, KeyCode::Escape),
            (KeyCode::KeyP, KeyCode::KeyP),
            (KeyCode::KeyP, KeyCode::Escape),
        ] {
            press_key(&mut app, open);
            assert!(paused(&app), "{open:?} at {size:?}");
            press_key(&mut app, close);
            assert!(!paused(&app), "{close:?} at {size:?}");
        }
        assert!(!app.world.resource::<AppExit>().0);

        // Nothing behind it moves, turns or can be pressed.
        press_key(&mut app, KeyCode::Escape);
        let state = |app: &App| {
            let maker = app.world.resource::<Maker>();
            (maker.angles, maker.yaw, maker.pitch, maker.zoom, maker.car)
        };
        let before = state(&app);
        press(&mut app, Control::Surprise);
        for step in 0..20 {
            let mut input = app.world.resource_mut::<Input>();
            input.cursor = Vec2::new(40.0 + step as f32 * 4.0, size.1 as f32 * 0.35);
            input.set_mouse(MouseButton::Left, true);
            input.scroll = Vec2::Y;
            app.tick(crate::STEP);
        }
        app.world
            .resource_mut::<Input>()
            .set_mouse(MouseButton::Left, false);
        wait(&mut app, 0.5);
        assert_eq!(state(&app), before);

        click(&mut app, Choice::Continue);
        assert!(!paused(&app));
        wait(&mut app, 0.5);
        assert!(app.world.resource::<Maker>().angles[0] > before.0[0]);

        // Small screens have a button instead of the keys.
        if size.0.min(size.1) < 480 {
            click(&mut app, Choice::Pause);
        } else {
            press_key(&mut app, KeyCode::KeyP);
        }
        assert!(paused(&app));
        click(&mut app, Choice::Again);
        assert!(!paused(&app));
        let maker = app.world.resource::<Maker>();
        assert_eq!(maker.car, Maker::first(false).car);
        assert_eq!((maker.moving, maker.angles), ([false; 2], [0.0; 2]));

        press_key(&mut app, KeyCode::KeyP);
        click(&mut app, Choice::Quit);
        assert!(app.world.resource::<AppExit>().0);
    }
}
