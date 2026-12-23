//! The list that opens at a [`UiChoice`].

use real_engine::prelude::*;

use crate::components::*;
use crate::controls::*;
use crate::input::{UiEvent, UiState};
use crate::layout::theme_of;
use crate::theme::{UiLook, UiStyle};

/// An open list. It is arranged after everything else.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct Popup {
    pub owner: Entity,
}

/// One of the options in it.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct Item {
    pub index: u32,
    pub chosen: bool,
}

/// Opens the list of a choice, or closes it if it is open.
pub(crate) fn toggle(world: &mut World, state: &mut UiState, owner: Entity) {
    if state.popup_of(owner).is_some() {
        close(world, state);
        return;
    }
    close(world, state);
    let Some(choice) = world.get::<UiChoice>(owner).cloned() else {
        return;
    };
    if choice.options.is_empty() {
        return;
    }
    let theme = theme_of(world, owner).clone();
    let text = world.get::<UiText>(owner).cloned().unwrap_or_default();
    let padding = world
        .get::<UiElement>(owner)
        .map_or(0.0, |one| one.padding.x);
    let own_font = world.get::<UiStyle>(owner).is_none_or(|style| !style.font);
    // Fingers need more room than the point of a mouse.
    let input = world.resource::<Input>();
    let least = match input.touch || input.touch_device {
        true => 64.0,
        false => 44.0,
    };
    let row = (text.size * 1.9).max(least);
    let list = world.spawn((
        Generated,
        Popup { owner },
        theme,
        UiStyle::new(UiLook::Window),
        UiElement {
            padding: Vec2::splat(6.0),
            ..Default::default()
        },
        UiList {
            gap: 2.0,
            align: Align::Stretch,
            ..Default::default()
        },
        UiScroll {
            // What is chosen is in view from the start.
            position: (choice.chosen as f32 - 2.0).max(0.0) * (row + 2.0),
            ..Default::default()
        },
    ));
    let list = list.id();
    let mut chosen = None;
    for (index, option) in choice.options.iter().enumerate() {
        let index = index as u32;
        let is_chosen = index == choice.chosen;
        let item = world.spawn((
            Generated,
            ChildOf(list),
            Item {
                index,
                chosen: is_chosen,
            },
            UiButton::default(),
            UiStyle {
                look: UiLook::Item,
                font: !own_font,
                ..Default::default()
            },
            UiElement {
                size: Vec2::new(0.0, row),
                padding: Vec2::new((padding - 6.0).max(12.0), 0.0),
                ..Default::default()
            },
            UiText {
                text: option.clone(),
                size: text.size,
                font: text.font,
                align: Anchor::Left,
                ..Default::default()
            },
        ));
        if is_chosen || chosen.is_none() {
            chosen = Some(item.id());
        }
    }
    state.popup = Some((list, owner));
    if state.by_keys {
        state.focused = chosen;
    }
}

pub(crate) fn close(world: &mut World, state: &mut UiState) {
    if let Some((popup, owner)) = state.popup.take() {
        world.despawn(popup);
        state.focused = state.by_keys.then_some(owner);
    }
}

pub(crate) fn choose(world: &mut World, state: &mut UiState, index: u32) {
    let Some((_, owner)) = state.popup else {
        return;
    };
    close(world, state);
    if let Some(mut choice) = world.get_mut::<UiChoice>(owner) {
        if choice.chosen != index {
            choice.chosen = index;
            state.events.push(UiEvent::Chose(owner, index));
        }
    }
}

/// Closes the list when its choice is gone.
pub(crate) fn follow(world: &mut World, state: &mut UiState) {
    let Some((popup, owner)) = state.popup else {
        return;
    };
    if world.get_entity(popup).is_err() {
        state.popup = None;
    } else if state.area(owner).is_none() || !crate::input::is_button(world, owner) {
        close(world, state);
        state.focused = None;
    }
}
