//! Connects text fields of a game with the system: the clipboard, helpers for
//! writing such as those for Chinese, and the keyboard on the screen of phones.

use bevy_ecs::prelude::Resource;
use glam::Vec2;

/// What may be written in a field, which decides the keyboard of a phone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Writes {
    #[default]
    Text,
    Number,
    /// Shown as dots.
    Secret,
}

/// A text field on the screen.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WritingField {
    /// Tells fields apart.
    pub id: u64,
    /// In pixels from the top left.
    pub min: Vec2,
    pub size: Vec2,
    pub writes: Writes,
    pub text: String,
    /// The selected part, in bytes. The second end is where the player goes on.
    pub from: usize,
    pub to: usize,
}

/// What the interface tells the window about its text fields.
#[derive(Resource, Debug, Default)]
pub struct Writing {
    /// All that a finger can open. Browsers only show their keyboard while the
    /// finger is being lifted, which is before the game hears of it.
    pub fields: Vec<WritingField>,
    /// The one that is open.
    pub open: Option<WritingField>,
}

/// Text that was copied. Programs without a window keep it to themselves, so
/// that tests leave the user's clipboard alone.
#[derive(Resource, Debug, Default)]
pub struct Clipboard {
    /// Share it with other programs.
    pub shared: bool,
    text: String,
}

impl Clipboard {
    pub fn copy(&mut self, text: &str) {
        self.text = text.into();
        #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
        if self.shared {
            let copied = arboard::Clipboard::new().and_then(|mut all| all.set_text(text));
            if let Err(problem) = copied {
                log::warn!("could not copy: {problem}");
            }
        }
    }

    pub fn paste(&self) -> String {
        #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
        if self.shared {
            let text = arboard::Clipboard::new().and_then(|mut all| all.get_text());
            return text.unwrap_or_default();
        }
        self.text.clone()
    }
}

/// Lets the system help with writing in the field that is open.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
pub(crate) struct Helper {
    open: bool,
    place: (Vec2, Vec2),
}

#[cfg(not(target_arch = "wasm32"))]
impl Helper {
    pub fn follow(&mut self, window: &winit::window::Window, writing: &Writing) {
        use winit::dpi::{PhysicalPosition, PhysicalSize};
        let open = writing.open.is_some();
        if open != self.open {
            self.open = open;
            window.set_ime_allowed(open);
        }
        let place = writing.open.as_ref().map(|field| (field.min, field.size));
        if let Some((min, size)) = place.filter(|place| *place != self.place) {
            self.place = (min, size);
            window.set_ime_cursor_area(
                PhysicalPosition::new(min.x, min.y),
                PhysicalSize::new(size.x, size.y),
            );
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub(crate) use browser::Helper;

/// Browsers give text to elements of the page only, and show the keyboard of a
/// phone only for them. So a field of the page that nobody sees lies over the
/// open one of the game, and both always have the same text.
#[cfg(target_arch = "wasm32")]
mod browser {
    use std::cell::RefCell;
    use std::rc::Rc;

    use glam::Vec2;
    use wasm_bindgen::prelude::*;
    use web_sys::{Event, HtmlElement, HtmlInputElement, KeyboardEvent, PointerEvent};
    use winit::keyboard::KeyCode;

    use super::{Writes, Writing, WritingField};
    use crate::input::{Input, Typed};

    /// A finger that moved further than this many pixels of the page did not tap.
    const TAP: f64 = 12.0;
    /// Smaller letters make phones zoom into the page.
    const STYLE: &str = "position:fixed;opacity:0;pointer-events:none;border:0;padding:0;\
                         margin:0;outline:0;background:none;font-size:16px;z-index:-1;";

    #[derive(Default)]
    struct Shared {
        fields: Vec<WritingField>,
        keys: Vec<Typed>,
        /// Pixels of the screen in one of the page.
        scale: f64,
        /// Where the finger came down.
        began: (f64, f64),
    }

    struct Element {
        field: HtmlInputElement,
        /// The text and the selection that the page and the game agreed on.
        known: (String, usize, usize),
        open: Option<u64>,
    }

    #[derive(Default)]
    pub(crate) struct Helper {
        shared: Rc<RefCell<Shared>>,
        element: Option<Element>,
    }

    /// Browsers count in halves of UTF-16.
    fn to_bytes(text: &str, units: usize) -> usize {
        let mut seen = 0;
        for (at, letter) in text.char_indices() {
            if seen >= units {
                return at;
            }
            seen += letter.len_utf16();
        }
        text.len()
    }

    fn to_units(text: &str, bytes: usize) -> u32 {
        let part = text.get(..bytes).unwrap_or(text);
        part.encode_utf16().count() as u32
    }

    fn read(field: &HtmlInputElement) -> (String, usize, usize) {
        let text = field.value();
        let end = |at: Result<Option<u32>, JsValue>| {
            at.ok()
                .flatten()
                .map_or(text.len(), |at| to_bytes(&text, at as usize))
        };
        let (from, to) = (end(field.selection_start()), end(field.selection_end()));
        let backward = field.selection_direction().ok().flatten().as_deref() == Some("backward");
        match backward {
            true => (text, to, from),
            false => (text, from, to),
        }
    }

    fn write(field: &HtmlInputElement, (text, from, to): &(String, usize, usize)) {
        if field.value() != *text {
            field.set_value(text);
        }
        let (low, high) = (*from.min(to), *from.max(to));
        let way = if to < from { "backward" } else { "forward" };
        let _ = field.set_selection_range_with_direction(
            to_units(text, low),
            to_units(text, high),
            way,
        );
    }

    /// Makes the field of the page fit what is written in the game's.
    fn prepare(field: &HtmlInputElement, writes: Writes) {
        field.set_type(match writes {
            Writes::Secret => "password",
            _ => "text",
        });
        let _ = field.set_attribute(
            "inputmode",
            match writes {
                Writes::Number => "decimal",
                _ => "text",
            },
        );
    }

    fn listen<E: wasm_bindgen::convert::FromWasmAbi + 'static>(
        target: &web_sys::EventTarget,
        name: &str,
        run: impl FnMut(E) + 'static,
    ) {
        let run = Closure::<dyn FnMut(E)>::new(run);
        // Before the game's canvas hears of it.
        let _ = target.add_event_listener_with_callback_and_bool(
            name,
            run.as_ref().unchecked_ref(),
            true,
        );
        // As long as the page lives.
        run.forget();
    }

    impl Helper {
        fn make(&self, canvas: &HtmlElement) -> Option<Element> {
            let document = web_sys::window()?.document()?;
            let field: HtmlInputElement = document.create_element("input").ok()?.dyn_into().ok()?;
            for (name, value) in [
                ("style", STYLE),
                ("autocomplete", "off"),
                ("autocapitalize", "off"),
                ("autocorrect", "off"),
                ("spellcheck", "false"),
                ("enterkeyhint", "done"),
                ("aria-label", "Text field of the game"),
                ("tabindex", "-1"),
            ] {
                let _ = field.set_attribute(name, value);
            }
            document.body()?.append_child(&field).ok()?;

            let shared = self.shared.clone();
            listen(&document, "pointerdown", move |event: PointerEvent| {
                shared.borrow_mut().began = (event.client_x() as f64, event.client_y() as f64);
            });
            // Phones show the keyboard only when the page asks for it while the
            // finger is being lifted.
            let (shared, own, game) = (self.shared.clone(), field.clone(), canvas.clone());
            listen(&document, "pointerup", move |event: PointerEvent| {
                let on_game = event
                    .target()
                    .and_then(|target| target.dyn_into::<HtmlElement>().ok())
                    .is_some_and(|target| target == game);
                if !on_game {
                    return;
                }
                let shared = shared.borrow();
                let at = (event.client_x() as f64, event.client_y() as f64);
                let way = (at.0 - shared.began.0).hypot(at.1 - shared.began.1);
                let corner = game.get_bounding_client_rect();
                let place = Vec2::new(
                    ((at.0 - corner.left()) * shared.scale) as f32,
                    ((at.1 - corner.top()) * shared.scale) as f32,
                );
                let mut fields = shared.fields.iter().rev();
                let hit = fields.find(|field| {
                    place.cmpge(field.min).all() && place.cmplt(field.min + field.size).all()
                });
                if let Some(hit) = hit.filter(|_| way < TAP) {
                    prepare(&own, hit.writes);
                    let _ = own.focus();
                }
            });
            // What the field of the page does not do itself.
            let shared = self.shared.clone();
            listen(&field, "keydown", move |event: KeyboardEvent| {
                let key = match event.key().as_str() {
                    // Enter also ends a word that a helper is still writing.
                    "Enter" if !event.is_composing() => KeyCode::Enter,
                    "Escape" => KeyCode::Escape,
                    "Tab" => KeyCode::Tab,
                    _ => return,
                };
                event.prevent_default();
                shared.borrow_mut().keys.push(Typed::Key {
                    key,
                    shift: event.shift_key(),
                    command: false,
                });
            });
            // Dropped text or pictures would open as a page.
            listen(&field, "drop", |event: Event| event.prevent_default());
            Some(Element {
                field,
                known: Default::default(),
                open: None,
            })
        }

        /// Call it after each frame. What was written comes with the next one.
        pub fn follow(
            &mut self,
            window: &winit::window::Window,
            writing: &Writing,
            input: &mut Input,
        ) {
            use winit::platform::web::WindowExtWebSys;
            if self.element.is_none() && writing.fields.is_empty() {
                return;
            }
            let Some(canvas) = window.canvas() else {
                return;
            };
            if self.element.is_none() {
                self.element = self.make(&canvas);
            }
            let Some(element) = &mut self.element else {
                return;
            };
            {
                let mut shared = self.shared.borrow_mut();
                shared.fields.clone_from(&writing.fields);
                shared.scale = window.scale_factor();
                input.typed.append(&mut shared.keys);
            }
            let field = &element.field;
            let Some(open) = &writing.open else {
                if element.open.take().is_some() || has_focus(field) {
                    let _ = field.blur();
                    let _ = canvas.focus();
                }
                return;
            };
            let state = (open.text.clone(), open.from, open.to);
            if element.open != Some(open.id) {
                element.open = Some(open.id);
                prepare(field, open.writes);
                write(field, &state);
                element.known = state;
            } else {
                let now = read(field);
                if now != element.known {
                    input.typed.push(Typed::Whole(now.0.clone(), now.1, now.2));
                    element.known = now;
                } else if state != element.known {
                    write(field, &state);
                    element.known = state;
                }
            }
            if !has_focus(field) {
                let _ = field.focus();
            }
            // Phones move what is being written into view.
            let corner = canvas.get_bounding_client_rect();
            let scale = window.scale_factor() as f32;
            let style = format!(
                "{STYLE}left:{:.0}px;top:{:.0}px;width:{:.0}px;height:{:.0}px;",
                corner.left() as f32 + open.min.x / scale,
                corner.top() as f32 + open.min.y / scale,
                open.size.x / scale,
                open.size.y / scale,
            );
            if field.get_attribute("style").as_deref() != Some(&style) {
                let _ = field.set_attribute("style", &style);
            }
        }
    }

    fn has_focus(field: &HtmlInputElement) -> bool {
        let document = web_sys::window().and_then(|window| window.document());
        let active = document.and_then(|document| document.active_element());
        active.is_some_and(|active| &active == field.as_ref() as &web_sys::Element)
    }
}
