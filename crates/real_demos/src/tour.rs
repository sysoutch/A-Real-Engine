//! Walks through the menus of a game like a player, and takes pictures.

use real_engine::prelude::*;
use real_ui::UiState;

use crate::{Camera, STEP};

pub(crate) struct Tour {
    pub app: App,
    pub camera: Camera,
}

impl Tour {
    pub fn wait(&mut self, seconds: f32) {
        for _ in 0..(seconds / STEP) as u32 {
            self.app.tick(STEP);
        }
    }

    pub fn save(&mut self, name: &str) {
        // Once more, so that everything is in its place.
        self.wait(0.05);
        self.camera.save(&mut self.app, name);
    }

    /// Where a button is, in pixels.
    fn find(&mut self, wanted: &str) -> Vec2 {
        let world = &mut self.app.world;
        let mut names = world.query::<(Entity, &Name)>();
        let state = world.resource::<UiState>();
        let mut areas = names
            .iter(world)
            .filter(|(_, name)| name.as_str() == wanted)
            .filter_map(|(entity, _)| state.area(entity));
        let area = areas.next();
        area.unwrap_or_else(|| panic!("{wanted} is not on the screen"))
            .center()
    }

    /// Moves the mouse over a button.
    pub fn hover(&mut self, wanted: &str) {
        let at = self.find(wanted);
        self.app.world.resource_mut::<Input>().cursor = at;
        self.wait(0.1);
    }

    /// Clicks a button with the mouse, or taps on it.
    pub fn press(&mut self, wanted: &str) {
        let at = self.find(wanted);
        for down in [true, false] {
            let mut input = self.app.world.resource_mut::<Input>();
            input.cursor = at;
            input.set_mouse(MouseButton::Left, down);
            self.wait(0.05);
        }
        self.app.world.resource_mut::<Input>().cursor = Vec2::ZERO;
        self.wait(0.1);
    }
}
