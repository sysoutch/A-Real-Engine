//! Pictures of every part in every state and theme, to look at after a change.

use real_engine::prelude::*;
use real_ui::{UiChoice, UiScroll, THEMES};

use super::game;
use crate::tour::Tour;
use crate::Camera;

const PAGES: [&str; 5] = ["Buttons", "Settings", "Show", "Boxes", "States"];

impl Tour {
    fn page(&mut self, page: &str) -> Entity {
        self.press(page);
        let world = &mut self.app.world;
        let wanted = format!("{page} page");
        let mut pages = world.query_filtered::<(Entity, &Name), With<UiScroll>>();
        let mut found = pages
            .iter(world)
            .filter(|(_, name)| name.as_str() == wanted);
        found.next().expect("every tab has a page").0
    }

    fn scroll(&mut self, page: Entity, to: f32) {
        let mut scroll = self.app.world.get_mut::<UiScroll>(page).unwrap();
        scroll.position = to;
        self.wait(0.1);
    }

    fn place(&self, page: Entity) -> f32 {
        self.app.world.get::<UiScroll>(page).unwrap().position
    }

    fn write(&mut self, text: &str) {
        self.app.world.resource_mut::<Input>().type_text(text);
        self.wait(0.1);
    }

    fn key(&mut self, key: KeyCode) {
        for down in [true, false] {
            self.app.world.resource_mut::<Input>().set_key(key, down);
            self.wait(0.05);
        }
        self.wait(0.2);
    }

    fn theme(&mut self, theme: &str) {
        let world = &mut self.app.world;
        let index = THEMES.iter().position(|name| *name == theme);
        for mut choice in world.query::<&mut UiChoice>().iter_mut(world) {
            if choice.options.len() == THEMES.len() {
                choice.chosen = index.unwrap_or(0) as u32;
            }
        }
        let theme = real_runtime::ThemeFile::ready_made(theme).expect("a known theme");
        real_runtime::use_theme(world, &theme);
        self.wait(0.3);
    }
}

pub fn pictures(folder: &str, size: (u32, u32), fingers: bool) {
    // Mistakes in scripts should be visible.
    real_engine::show_log();
    let mut app = App::new();
    app.insert_resource(real_audio::Audio::silent());
    game(&mut app);
    let camera = Camera::new(folder, size);
    camera.prepare(&mut app);
    app.world.resource_mut::<Input>().touch_device = fingers;
    let mut tour = Tour { app, camera };
    tour.wait(0.5);

    for page in PAGES {
        let place = tour.page(page);
        // As far down as it goes, one screen after the other.
        for part in 0..12 {
            tour.save(&format!("{page}-{part}").to_lowercase());
            let before = tour.place(place);
            tour.scroll(place, before + 420.0);
            if tour.place(place) - before < 1.0 {
                break;
            }
        }
        tour.scroll(place, 0.0);
    }

    // What is only there for a while.
    tour.page("Settings");
    tour.press("Choice list");
    tour.wait(0.3);
    tour.save("open-list");
    tour.key(KeyCode::Escape);
    tour.press("Text field");
    tour.write("Ada Lovelace");
    tour.save("writing");
    tour.press("Password field");
    tour.write("secret");
    tour.save("secret");
    tour.key(KeyCode::Escape);
    tour.page("Buttons");
    tour.key(KeyCode::ArrowDown);
    tour.save("keys");
    if !fingers {
        tour.hover("Icon question");
        tour.wait(1.5);
        tour.save("hint");
        tour.hover("Main button");
        tour.wait(0.3);
        tour.save("hover");
    }
    let windows = |tour: &mut Tour, end: &str| {
        for name in [
            "Dialog",
            "Window",
            "Main menu",
            "Pause menu",
            "Settings window",
        ] {
            tour.page("Boxes");
            tour.press(&format!("Open {}", name.to_lowercase()));
            tour.wait(0.4);
            let name = name.to_lowercase().replace(' ', "-");
            tour.save(&format!("{name}{end}"));
            tour.key(KeyCode::Escape);
            tour.wait(0.4);
        }
    };
    windows(&mut tour, "");
    for theme in THEMES.into_iter().skip(1) {
        tour.theme(theme);
        let name = theme.to_lowercase();
        for page in PAGES {
            tour.page(page);
            tour.save(&format!("{name}-{page}").to_lowercase());
        }
        tour.page("Boxes");
        tour.press("Open settings window");
        tour.wait(0.4);
        tour.save(&format!("{name}-window"));
        tour.key(KeyCode::Escape);
        tour.wait(0.4);
    }
}
