use super::*;
use controls::Pedal;
use real_engine::input::TouchPhase;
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
                // Driving folds the panel, which is tested below.
                if matches!(control, Control::Fold | Control::Drive) {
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
                let doing = app.world.resource::<Maker>().doing;
                let was_on = control.is_on(&mut app.world.resource_mut::<Maker>());
                press(&mut app, control);
                let maker = app.world.resource::<Maker>();
                let changed = before != (maker.car, maker.ship) || doing != maker.doing;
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
            assert_eq!(controls(&mut app).len(), 4);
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
        press(&mut app, Control::Round);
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
        assert!(maker.view.middle.with_y(0.0).distance(place.with_y(0.0)) < 1.0);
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
        press(&mut app, Control::Round);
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
            let view = &maker.view;
            (maker.angles, view.yaw, view.pitch, view.zoom, maker.car)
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
        assert_eq!((maker.doing, maker.angles), ([Doing::Nothing; 2], [0.0; 2]));

        press_key(&mut app, KeyCode::KeyP);
        click(&mut app, Choice::Quit);
        assert!(app.world.resource::<AppExit>().0);
    }
}

fn car_place(app: &mut App) -> Transform {
    let mut cars = app.world.query_filtered::<&Transform, With<Car>>();
    *cars.iter(&app.world).next().expect("there is a car")
}

/// How a car did on its lap around the island.
#[derive(Debug, Default)]
struct Lap {
    seconds: f32,
    beside_road: f32,
    fastest: f32,
    fallen: f32,
    resets: u32,
}

fn lap(car: Car) -> Lap {
    let mut app = started((1280, 800), false);
    app.world.resource_mut::<Maker>().car = car;
    wait(&mut app, 0.2);
    press(&mut app, Control::Drive);
    let mut lap = Lap::default();
    let mut before = car_place(&mut app).translation;
    let (mut turned, mut last) = (0.0f32, 0.0f32);
    while turned.abs() < std::f32::consts::TAU && lap.seconds < 30.0 {
        // Past the ramps, which are at the other side.
        let keys = bot::along_the_coast(&mut app.world, 1.8);
        keys.press(&mut app.world);
        app.tick(crate::STEP);
        lap.seconds += crate::STEP;
        let place = car_place(&mut app);
        let at = place.translation;
        let now = scene::coast_turn(at.x, at.z);
        turned += camera::turn_to(last, now);
        last = now;
        if !scene::is_road(at.x, at.z, 0.5) {
            lap.beside_road += crate::STEP;
        }
        if (place.rotation * Vec3::Y).y < 0.5 {
            lap.fallen += crate::STEP;
        }
        lap.resets += (at.distance(before) > 3.0) as u32;
        lap.fastest = lap
            .fastest
            .max(app.world.resource::<Maker>().going.length());
        before = at;
    }
    lap
}

#[test]
fn every_kind_of_car_drives_around_the_island_with_the_keys() {
    // Also the smallest and the largest ones that the sliders allow.
    let more = [
        (CarKind::Kart, Some(0.0)),
        (CarKind::Sports, Some(1.0)),
        (CarKind::Van, Some(1.0)),
    ];
    for (kind, part) in CarKind::ALL
        .map(|kind| (kind, None))
        .into_iter()
        .chain(more)
    {
        use panel::Amount::{Height, Length, Wheels, Width};
        let mut maker = Maker::first(false);
        maker.car = Car::of(kind);
        for amount in [Length, Width, Height, Wheels] {
            if let Some(part) = part {
                Control::Slide(amount).slide(&mut maker, part);
            }
        }
        let lap = lap(maker.car);
        let is_fine = lap.seconds < 26.0 && lap.fastest > 14.0;
        let stays = lap.beside_road < 1.0 && lap.fallen == 0.0 && lap.resets == 0;
        assert!(is_fine && stays, "{kind:?} {part:?} {lap:?}");
    }
}

fn hold(app: &mut App, keys: &[KeyCode], seconds: f32) {
    for down in [true, false] {
        for key in keys {
            app.world.resource_mut::<Input>().set_key(*key, down);
        }
        wait(app, if down { seconds } else { 0.05 });
    }
}

fn put_car(app: &mut App, place: Transform) {
    let mut cars = app.world.query_filtered::<Entity, With<Car>>();
    let car = cars.single(&app.world).expect("there is one car");
    let still = real_physics::Velocity::default();
    let mut car = app.world.entity_mut(car);
    car.insert((place, still, real_physics::Teleport));
}

#[test]
fn a_car_gets_up_comes_back_from_the_sea_and_can_be_left() {
    let mut app = started((1280, 800), false);
    // The keys alone start it.
    hold(&mut app, &[KeyCode::KeyW], 1.5);
    let start = car_place(&mut app).translation;
    assert_eq!(app.world.resource::<Maker>().doing[0], Doing::Driven);
    assert!(app.world.resource::<Maker>().going.length() > 5.0);
    hold(&mut app, &[KeyCode::ArrowUp, KeyCode::ArrowLeft], 1.0);
    assert!(car_place(&mut app).translation.distance(start) > 3.0);

    // On its roof, until the player asks.
    let up = |app: &mut App| (car_place(app).rotation * Vec3::Y).y;
    let mut place = car_place(&mut app);
    place.translation.y += 1.5;
    place.rotation = Quat::from_rotation_z(std::f32::consts::PI);
    put_car(&mut app, place);
    wait(&mut app, 2.0);
    assert!(up(&mut app) < 0.3);
    hold(&mut app, &[KeyCode::KeyR], 0.05);
    wait(&mut app, 1.0);
    assert!(up(&mut app) > 0.95);

    // Into the sea, and back on land by itself.
    put_car(&mut app, Transform::from_xyz(0.0, 1.0, -34.0));
    wait(&mut app, 4.0);
    let place = car_place(&mut app);
    let (x, z) = (place.translation.x, place.translation.z);
    assert!(scene::is_safe(x, z), "{place:?}");
    assert!(up(&mut app) > 0.95 && place.translation.y > 1.0);

    // Other shapes while it stands there, and then the round and back.
    for control in [Control::Fold, Control::Kind(CarKind::Van)] {
        press(&mut app, control);
    }
    assert_eq!(app.world.resource::<Maker>().doing[0], Doing::Driven);
    press(&mut app, Control::Round);
    wait(&mut app, 0.5);
    let round = car_place(&mut app).translation;
    let (middle, radius, _) = WAYS[0];
    let from_middle = Vec2::new(round.x, round.z).distance(middle);
    assert!((from_middle - radius).abs() < 0.01);
    press(&mut app, Control::Drive);
    hold(&mut app, &[KeyCode::KeyS], 1.0);
    press_key(&mut app, KeyCode::KeyC);
    assert_eq!(app.world.resource::<Maker>().doing[0], Doing::Nothing);
}

#[test]
fn fingers_hold_the_pedals_down() {
    for size in [(390, 844), (812, 375), (360, 640)] {
        for at_sea in [false, true] {
            let mut app = started(size, at_sea);
            press(&mut app, Control::Drive);
            app.world.resource_mut::<Input>().touch = true;
            wait(&mut app, 0.3);
            let mut all = app.world.query::<(Entity, &Pedal)>();
            let pedals: Vec<_> = all.iter(&app.world).map(|(it, one)| (it, *one)).collect();
            assert_eq!(pedals.len(), 5, "{size:?}");
            let state = app.world.resource::<UiState>();
            let areas: Vec<_> = (pedals.iter())
                .map(|(it, one)| (*one, state.area(*it).expect("it is shown")))
                .collect();
            for (index, (pedal, area)) in areas.iter().enumerate() {
                assert!(area.size.min_element() > 43.0, "{pedal:?} {size:?}");
                for (other, beside) in &areas[index + 1..] {
                    let apart = (area.min + area.size).cmple(beside.min).any()
                        || (beside.min + beside.size).cmple(area.min).any();
                    assert!(apart, "{pedal:?} lies on {other:?} at {size:?}");
                }
            }
            // Two at once.
            for (finger, wanted) in [(1, Pedal::Ahead), (2, Pedal::Right)] {
                let at = areas.iter().find(|(one, _)| *one == wanted).unwrap().1;
                let mut input = app.world.resource_mut::<Input>();
                input.set_touch(finger, TouchPhase::Started, at.center());
            }
            wait(&mut app, 1.0);
            let wanted = *app.world.resource::<controls::Wanted>();
            assert_eq!((wanted.ahead, wanted.right), (1.0, 1.0), "{size:?}");
            assert!(app.world.resource::<Maker>().going.length() > 1.0);
        }
    }
}

#[test]
fn a_ship_sails_and_stops_at_the_shore() {
    let mut app = started((1280, 800), true);
    let mut ships = app.world.query_filtered::<&Transform, With<Ship>>();
    let start = ships.single(&app.world).unwrap().translation;
    hold(&mut app, &[KeyCode::KeyW], 6.0);
    let there = ships.single(&app.world).unwrap().translation;
    assert!(there.distance(start) > 15.0);
    // Straight at the island for as long as it takes.
    for _ in 0..40 {
        let place = *ships.single(&app.world).unwrap();
        let way = Vec2::new(0.0, 38.0) - Vec2::new(place.translation.x, place.translation.z);
        let error = camera::turn_to(drive::yaw_of(place.rotation), (-way.x).atan2(-way.y));
        let key = if error > 0.0 {
            KeyCode::KeyA
        } else {
            KeyCode::KeyD
        };
        hold(&mut app, &[KeyCode::KeyW, key], 0.5);
    }
    let there = ships.single(&app.world).unwrap().translation;
    assert!(scene::height(there.x, there.z) < 0.0, "{there}");
    hold(&mut app, &[KeyCode::Space], 4.0);
    assert!(app.world.resource::<Maker>().going.length() < 0.5);
}
