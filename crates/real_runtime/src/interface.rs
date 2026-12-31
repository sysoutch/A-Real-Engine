//! Connects user interfaces, and text in the world, to scene files and scripts.

use bevy_ecs::component::Mutable;
use real_engine::prelude::*;
use real_scene::{find, name_of, Hint, Registry};
use real_script::{Args, Data, PageFonts, RunScripts, ScriptApi, ScriptEvent, ScriptEvents};
use real_ui::{
    Anchor, Font, Text2d, UiBar, UiButton, UiChoice, UiElement, UiEvent, UiFade, UiField, UiHint,
    UiIcon, UiList, UiOpen, UiPanel, UiScroll, UiState, UiStyle, UiText, UiToggle, UiWindow,
    THEMES,
};
use serde::{Deserialize, Serialize};

use crate::theme::{change_theme, ThemeFile};

pub(crate) fn plugin(app: &mut App) {
    register(&mut app.world.resource_mut());
    functions(&mut app.world.resource_mut());
    app.world.init_resource::<PageFonts>();
    app.add_systems(Stage::Update, (report, lend_fonts).before(RunScripts));
}

/// Scripts that draw into canvases of their own write with the same fonts.
fn lend_fonts(fonts: Res<Assets<Font>>, mut lent: ResMut<PageFonts>) {
    if fonts.count() == lent.0.len() {
        return;
    }
    for name in fonts.names() {
        if lent.0.iter().any(|(known, _)| known == name) {
            continue;
        }
        if let Some(font) = fonts.find(name).and_then(|font| fonts.get(font)) {
            lent.0.push((name.into(), font.bytes()));
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct PanelFile {
    color: Vec4,
    image: Option<String>,
    slice: f32,
    corner: f32,
    border: f32,
    border_color: Vec4,
}

impl Default for PanelFile {
    fn default() -> Self {
        let panel = UiPanel::default();
        Self {
            color: panel.color,
            image: None,
            slice: panel.slice,
            corner: panel.corner,
            border: panel.border,
            border_color: panel.border_color,
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct TextFile {
    text: String,
    size: f32,
    color: Vec4,
    colors: String,
    palette: Vec<Vec4>,
    align: Anchor,
    font: Option<String>,
    outline: f32,
    outline_color: Vec4,
}

impl Default for TextFile {
    fn default() -> Self {
        let text = UiText::default();
        Self {
            text: text.text,
            size: text.size,
            color: text.color,
            colors: text.colors,
            palette: text.palette,
            align: text.align,
            font: None,
            outline: text.outline,
            outline_color: text.outline_color,
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Text2dFile {
    text: String,
    size: f32,
    color: Vec4,
    colors: String,
    palette: Vec<Vec4>,
    font: Option<String>,
    column: f32,
    anchor: Anchor,
    backing: Vec4,
    rows: u32,
    picture: u32,
    mirrored: bool,
    unlit: bool,
}

impl Default for Text2dFile {
    fn default() -> Self {
        Self::of(&Text2d::default(), None)
    }
}

impl Text2dFile {
    fn of(text: &Text2d, font: Option<String>) -> Self {
        Self {
            text: text.text.clone(),
            size: text.size,
            color: text.color,
            colors: text.colors.clone(),
            palette: text.palette.clone(),
            font,
            column: text.column,
            anchor: text.anchor,
            backing: text.backing,
            rows: text.rows,
            picture: text.picture,
            mirrored: text.mirrored,
            unlit: text.unlit,
        }
    }

    fn open(self, font: Option<Handle<Font>>) -> Text2d {
        Text2d {
            text: self.text,
            size: self.size,
            color: self.color,
            colors: self.colors,
            palette: self.palette,
            font,
            column: self.column,
            anchor: self.anchor,
            backing: self.backing,
            rows: self.rows,
            picture: self.picture,
            mirrored: self.mirrored,
            unlit: self.unlit,
        }
    }
}

fn register(registry: &mut Registry) {
    crate::theme::register(registry);
    registry
        .register::<UiStyle>("UiStyle")
        .register::<UiToggle>("UiToggle")
        .register::<UiChoice>("UiChoice")
        .register::<UiField>("UiField")
        .register::<UiScroll>("UiScroll")
        .register::<UiWindow>("UiWindow")
        .register::<UiOpen>("UiOpen")
        .register::<UiFade>("UiFade")
        .register::<UiHint>("UiHint")
        .hint("UiHint.text", Hint::Paragraph)
        .hint("UiWindow.shade", Hint::Color)
        .hint("UiFade.seconds", Hint::Range(0.0, 2.0));
    registry
        .register::<UiElement>("UiElement")
        .register::<UiList>("UiList")
        .register::<UiButton>("UiButton")
        .register::<UiBar>("UiBar")
        .register::<UiIcon>("UiIcon")
        .register_as::<UiPanel, PanelFile>(
            "UiPanel",
            |world, panel| {
                let image = panel.image.map(|image| name_of(world, image, "image"));
                Ok(PanelFile {
                    color: panel.color,
                    image: image.transpose()?,
                    slice: panel.slice,
                    corner: panel.corner,
                    border: panel.border,
                    border_color: panel.border_color,
                })
            },
            |world, file| {
                let image = file.image.map(|name| find::<Image>(world, &name, "image"));
                Ok(UiPanel {
                    color: file.color,
                    image: image.transpose()?,
                    slice: file.slice,
                    corner: file.corner,
                    border: file.border,
                    border_color: file.border_color,
                })
            },
        )
        .register_as::<UiText, TextFile>(
            "UiText",
            |world, text| {
                let font = text.font.map(|font| name_of(world, font, "font"));
                Ok(TextFile {
                    text: text.text.clone(),
                    size: text.size,
                    color: text.color,
                    colors: text.colors.clone(),
                    palette: text.palette.clone(),
                    align: text.align,
                    font: font.transpose()?,
                    outline: text.outline,
                    outline_color: text.outline_color,
                })
            },
            |world, file| {
                let font = file.font.map(|name| find::<Font>(world, &name, "font"));
                Ok(UiText {
                    text: file.text,
                    size: file.size,
                    color: file.color,
                    colors: file.colors,
                    palette: file.palette,
                    align: file.align,
                    font: font.transpose()?,
                    outline: file.outline,
                    outline_color: file.outline_color,
                })
            },
        )
        .register_as::<Text2d, Text2dFile>(
            "Text2d",
            |world, text| {
                let font = text.font.map(|font| name_of(world, font, "font"));
                Ok(Text2dFile::of(text, font.transpose()?))
            },
            |world, mut file| {
                let font = file.font.take();
                let font = font.map(|name| find::<Font>(world, &name, "font"));
                Ok(file.open(font.transpose()?))
            },
        )
        .hint("Text2d.text", Hint::Paragraph)
        .hint("Text2d.color", Hint::Color)
        .hint("Text2d.colors", Hint::Paragraph)
        .hint("Text2d.palette.*", Hint::Color)
        .hint("Text2d.font", Hint::Font)
        .hint("Text2d.backing", Hint::Color)
        .hint("Text2d.column", Hint::Range(0.0, 1.0))
        .hint("UiText.colors", Hint::Paragraph)
        .hint("UiText.palette.*", Hint::Color)
        .hint("UiElement.opacity", Hint::Range(0.0, 1.0))
        .hint("UiPanel.color", Hint::Color)
        .hint("UiPanel.border_color", Hint::Color)
        .hint("UiPanel.image", Hint::Image)
        .hint("UiText.text", Hint::Paragraph)
        .hint("UiText.color", Hint::Color)
        .hint("UiText.outline_color", Hint::Color)
        .hint("UiText.font", Hint::Font)
        .hint("UiIcon.name", Hint::Icon)
        .hint("UiIcon.color", Hint::Color)
        .hint("UiIcon.outline_color", Hint::Color)
        .hint("UiButton.hover_color", Hint::Color)
        .hint("UiButton.pressed_color", Hint::Color)
        .hint("UiButton.focus_color", Hint::Color)
        .hint("UiBar.knob_color", Hint::Color)
        .hint("UiBar.focus_color", Hint::Color)
        .hint("UiBar.color", Hint::Color)
        .hint("UiBar.value", Hint::Range(0.0, 1.0));
}

/// Tells an element and everything it is inside of, so that one script can
/// take care of a whole menu.
fn report(
    state: Res<UiState>,
    parents: Query<&ChildOf>,
    texts: Query<&UiText>,
    choices: Query<&UiChoice>,
    mut events: ResMut<ScriptEvents>,
) {
    let written = |entity| {
        let text = texts.get(entity).map(|text| text.text.clone());
        text.unwrap_or_default()
    };
    for event in &state.events {
        let (name, entity, more) = match *event {
            UiEvent::Clicked(entity) => ("on_click", entity, vec![]),
            UiEvent::Changed(entity, value) => ("on_change", entity, vec![value.into()]),
            UiEvent::Toggled(entity, on) => ("on_toggle", entity, vec![on.into()]),
            UiEvent::Chose(entity, index) => {
                let text = choices.get(entity).map(|choice| choice.text().to_string());
                let text = text.unwrap_or_default();
                (
                    "on_choose",
                    entity,
                    vec![(index as f64).into(), text.into()],
                )
            }
            UiEvent::Typed(entity) => ("on_type", entity, vec![written(entity).into()]),
            UiEvent::Submitted(entity) => ("on_submit", entity, vec![written(entity).into()]),
            UiEvent::Closed(entity) => ("on_close", entity, vec![]),
        };
        let mut arguments = vec![entity.into()];
        arguments.extend(more);
        for target in std::iter::once(entity).chain(parents.iter_ancestors(entity)) {
            events.0.push(ScriptEvent {
                target,
                name,
                arguments: arguments.clone(),
            });
        }
    }
}

fn part<'a, T: Component>(world: &'a World, entity: Entity, name: &str) -> Result<&'a T, String> {
    let part = world.get::<T>(entity);
    part.ok_or_else(|| format!("this object has no {name}"))
}

fn change<T: Component<Mutability = Mutable>>(
    world: &mut World,
    entity: Entity,
    name: &str,
    change: impl FnOnce(&mut T),
) -> Result<(), String> {
    let part = world.get_mut::<T>(entity);
    change(&mut *part.ok_or_else(|| format!("this object has no {name}"))?);
    Ok(())
}

/// Numbers are fine as well, because scores are what is shown most.
fn as_text(args: Args) -> Result<String, String> {
    match args.get(0) {
        Data::Number(number) => Ok(number.to_string()),
        _ => Ok(args.text(0)?.into()),
    }
}

fn functions(api: &mut ScriptApi) {
    api.function(
        "ui.hovered",
        "",
        "Whether the mouse is over a part of the interface, so that a click is not meant for the world behind it",
        |world, _| Ok(world.resource::<UiState>().over),
    )
    .function(
        "ui.size",
        "",
        "How many units wide and high the screen is, as X and Y. The shorter side always has 720. For menus that look different on wide and on high screens",
        |world, _| {
            let window = world.resource::<WindowState>();
            Ok(real_ui::screen_size(window).extend(0.0))
        },
    )
    .function(
        "ui.focus",
        "[object]",
        "Chooses a button or slider for the arrow keys and gamepads, or none",
        |world, args| {
            world.resource_mut::<UiState>().focused = args.maybe_entity(0)?;
            Ok(())
        },
    )
    .function(
        "ui.theme",
        "[name], [changes]",
        "Changes the theme of the whole interface: `ui.theme(\"Candy\")`, or only some of it: `ui.theme(nil, { corner = 20 })`. The names are Midnight, Daylight, Candy, Terminal, Parchment and Contrast, and the fields those of a UiTheme",
        |world, args| {
            let theme = match args.get(0) {
                Data::Nil => {
                    let theme = &world.resource::<real_ui::GameTheme>().0;
                    ThemeFile::of(world, theme)?
                }
                _ => {
                    let name = args.text(0)?;
                    let theme = ThemeFile::ready_made(name);
                    theme.ok_or_else(|| {
                        format!("there is no theme `{name}`, only {}", THEMES.join(", "))
                    })?
                }
            };
            let nothing = Data::Map(Default::default());
            let changes = match args.get(1) {
                Data::Nil => &nothing,
                changes => changes,
            };
            change_theme(world, theme, changes)
        },
    )
    .get("text", "What a UiText or a Text2d says", |world, entity| {
        if let Some(text) = world.get::<Text2d>(entity) {
            return Ok(text.text.clone());
        }
        Ok(part::<UiText>(world, entity, "UiText")?.text.clone())
    })
    .set("text", |world, entity, args| {
        let text = as_text(args)?;
        if let Some(mut part) = world.get_mut::<Text2d>(entity) {
            part.text = text;
            return Ok(());
        }
        change::<UiText>(world, entity, "UiText", |part| part.text = text)
    })
    .get("picture", "Which picture of a Text2d is shown, counted from 0, if its text holds several", |world, entity| {
        Ok(part::<Text2d>(world, entity, "Text2d")?.picture as f64)
    })
    .set("picture", |world, entity, args| {
        let picture = args.number(0)?.max(0.0) as u32;
        // The letters are only taken apart again if something changed.
        if part::<Text2d>(world, entity, "Text2d")?.picture == picture {
            return Ok(());
        }
        change::<Text2d>(world, entity, "Text2d", |part| part.picture = picture)
    })
    .get("icon", "The name of a UiIcon, such as `\"heart\"`, or `\"\"` for none", |world, entity| {
        Ok(part::<UiIcon>(world, entity, "UiIcon")?.name.clone())
    })
    .set("icon", |world, entity, args| {
        let name = args.text(0)?.to_string();
        if !name.is_empty() && real_ui::icon(&name).is_none() {
            return Err(format!("there is no icon named `{name}`. See https://phosphoricons.com"));
        }
        change::<UiIcon>(world, entity, "UiIcon", |part| part.name = name)
    })
    .get("visible", "Whether an interface element and everything inside is shown", |world, entity| {
        Ok(part::<UiElement>(world, entity, "UiElement")?.visible)
    })
    .set("visible", |world, entity, args| {
        let visible = args.flag(0)?;
        change::<UiElement>(world, entity, "UiElement", |part| part.visible = visible)
    })
    .get("opacity", "0 to 1, for an interface element and everything inside", |world, entity| {
        Ok(part::<UiElement>(world, entity, "UiElement")?.opacity)
    })
    .set("opacity", |world, entity, args| {
        let opacity = args.number(0)?;
        change::<UiElement>(world, entity, "UiElement", |part| part.opacity = opacity)
    })
    .get("value", "How full a UiBar is, from 0 to 1", |world, entity| {
        Ok(part::<UiBar>(world, entity, "UiBar")?.value)
    })
    .set("value", |world, entity, args| {
        let value = args.number(0)?.clamp(0.0, 1.0);
        change::<UiBar>(world, entity, "UiBar", |part| part.value = value)
    })
    .get("on", "Whether a UiToggle, such as a switch, a checkbox or a tab, is on", |world, entity| {
        Ok(part::<UiToggle>(world, entity, "UiToggle")?.on)
    })
    .set("on", |world, entity, args| {
        let on = args.flag(0)?;
        part::<UiToggle>(world, entity, "UiToggle")?;
        real_ui::set_toggle(world, entity, on);
        Ok(())
    })
    .get("choice", "Which option of a UiChoice is chosen, counted from 0", |world, entity| {
        Ok(part::<UiChoice>(world, entity, "UiChoice")?.chosen as f64)
    })
    .set("choice", |world, entity, args| {
        let chosen = args.number(0)?.max(0.0) as u32;
        let count = part::<UiChoice>(world, entity, "UiChoice")?.options.len() as u32;
        if chosen >= count {
            return Err(format!("it has {count} options, counted from 0, and so no {chosen}"));
        }
        change::<UiChoice>(world, entity, "UiChoice", |part| part.chosen = chosen)
    })
    .get("scroll", "How many units a UiScroll was moved", |world, entity| {
        Ok(part::<UiScroll>(world, entity, "UiScroll")?.position)
    })
    .set("scroll", |world, entity, args| {
        let position = args.number(0)?.max(0.0);
        world.resource_mut::<UiState>().stop_scrolling(entity);
        change::<UiScroll>(world, entity, "UiScroll", |part| part.position = position)
    })
    .get("writing", "Whether the player writes in this UiField", |world, entity| {
        Ok(world.resource::<UiState>().writing() == Some(entity))
    })
    .set("writing", |world, entity, args| {
        let writing = args.flag(0)?;
        part::<UiField>(world, entity, "UiField")?;
        world.resource_scope(|world, mut state: Mut<UiState>| {
            state.write_in(world, entity, writing);
        });
        Ok(())
    })
    .method("fade", "opacity, [seconds]", "Changes the opacity of an interface element and everything inside over some time, or 0.3 seconds: `panel:fade(0)`", |world, entity, args| {
        let (opacity, seconds) = (args.number(0)?.clamp(0.0, 1.0), args.maybe_number(1)?);
        part::<UiElement>(world, entity, "UiElement")?;
        world.resource_scope(|world, mut state: Mut<UiState>| {
            state.fade(world, entity, opacity, seconds.unwrap_or(0.3));
        });
        Ok(())
    })
    .get("hovered", "Whether the mouse is over this button or slider, or keys or a gamepad chose it. For buttons that show it in their own way", |world, entity| {
        let state = world.resource::<UiState>();
        Ok(state.hovered == Some(entity) || state.focused == Some(entity))
    })
    .get("held", "Whether the mouse or a finger holds this button or slider down", |world, entity| {
        Ok(world.resource::<UiState>().is_held(entity))
    })
    .get("held_at", "Where the finger or the mouse is that holds this button, seen from its middle: X to the right and Y up, with 1 at its edges and more outside, or nil when nothing holds it. For a stick on a touch screen", |world, entity| {
        let at = world.resource::<UiState>().held_at(entity);
        Ok(at.map(|at| at.extend(0.0)))
    })
    .get("held_over", "The button or slider that the finger or the mouse is on while it holds this one, or nil. For pulling something onto another button", |world, entity| {
        Ok(world.resource::<UiState>().held_over(entity))
    })
    .get("focused", "Whether keys or a gamepad chose this button or slider", |world, entity| {
        Ok(world.resource::<UiState>().focused == Some(entity))
    })
    .get("enabled", "Whether a UiButton can be pressed", |world, entity| {
        Ok(part::<UiButton>(world, entity, "UiButton")?.enabled)
    })
    .set("enabled", |world, entity, args| {
        let enabled = args.flag(0)?;
        change::<UiButton>(world, entity, "UiButton", |part| part.enabled = enabled)
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use real_script::{Script, ScriptFiles, Scripts};

    /// Everything that ready-made parts tell a script, and the other way round.
    #[test]
    fn scripts_use_ready_made_parts() {
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        app.add_plugin(crate::plugin);
        let text = r#"
            local Menu = {}
            local heard = {}
            local function add(...) heard[#heard + 1] = table.concat({...}, " ") end
            function Menu:start()
                self.switch = spawn("ui switch", vec(0, 0))
                self.switch.parent = self.entity
                self.choice = spawn("ui stepper")
                self.choice.parent = self.entity
                self.choice:set("UiElement", { position = vec(0, 100) })
                self.choice:set("UiChoice", { options = { "Red", "Green" } })
                self.choice.choice = 0
                self.field = spawn("ui text field")
                self.field.parent = self.entity
                self.field:set("UiElement", { position = vec(0, 200) })
                assert(not pcall(function() self.choice.choice = 2 end))
                ui.theme("candy", { corner = 3 })
                ui.theme(nil, { depth = 1 })
                assert(not pcall(ui.theme, "nonsense"))
                self.switch.on = false
                ui.focus(self.switch)
                self.entity:fade(0.5, 0)
            end
            function Menu:on_toggle(part, on) add("toggle", tostring(on)) end
            function Menu:on_choose(part, index, text) add("choose", index, text) end
            function Menu:on_type(part, text) add("type", text) end
            function Menu:on_submit(part, text)
                add("submit", text)
                self.entity.name = table.concat(heard, ", ")
            end
            function Menu:on_click(part)
                if part == self.choice then self.field.writing = true end
            end
            return Menu
        "#;
        app.world
            .resource_mut::<ScriptFiles>()
            .set("menu.lua", text);
        let scripts = Scripts(vec![Script::new("menu.lua")]);
        let menu = app.world.spawn((UiElement::default(), scripts)).id();
        app.tick(0.01);
        app.tick(0.01);
        for key in [KeyCode::Enter, KeyCode::ArrowDown, KeyCode::Enter] {
            app.world.resource_mut::<Input>().set_key(key, true);
            app.tick(0.01);
            app.world.resource_mut::<Input>().set_key(key, false);
            app.tick(0.01);
        }
        app.world.resource_mut::<Input>().type_text("Ada");
        app.tick(0.01);
        let enter = real_engine::input::Typed::Key {
            key: KeyCode::Enter,
            shift: false,
            command: false,
        };
        app.world.resource_mut::<Input>().typed.push(enter);
        app.tick(0.01);
        let heard = app.world.get::<Name>(menu).map(|name| name.as_str());
        let all = "toggle true, choose 1.0 Green, type Ada, submit Ada";
        assert_eq!(heard, Some(all));
        assert_eq!(app.world.get::<UiElement>(menu).unwrap().opacity, 0.5);
        let theme = &app.world.resource::<real_ui::GameTheme>().0;
        assert_eq!((theme.corner, theme.depth), (3.0, 1.0));
        assert_eq!(theme.motion, 0.09, "the rest is from Candy");
    }

    /// One script on a menu hears about the buttons inside.
    #[test]
    fn scripts_control_the_interface() {
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        app.add_plugin(crate::plugin);
        let text = r#"
            local Menu = {}
            function Menu:start()
                find("Label"):set("UiElement", { anchor = "Top", position = vec(0, 30) })
                ui.focus(find("Go"))
                local size = ui.size()
                assert(size.x == 720 and size.y == 1440)
            end
            function Menu:on_click(button)
                find("Label").text = 5
                find("Label").icon = "heart"
                assert(not pcall(function() find("Label").icon = "nonsense" end))
                button.visible = false
                self.entity.opacity = 0.5
            end
            return Menu
        "#;
        app.world
            .resource_mut::<ScriptFiles>()
            .set("menu.lua", text);
        let scripts = Scripts(vec![Script::new("menu.lua")]);
        let menu = app.world.spawn((UiElement::default(), scripts)).id();
        let label = (
            Name::new("Label"),
            UiText::default(),
            UiIcon::default(),
            ChildOf(menu),
        );
        let label = app.world.spawn(label).id();
        let button = (Name::new("Go"), UiText::default(), UiButton::default());
        let button = app.world.spawn((button, ChildOf(menu))).id();
        app.world.resource_mut::<WindowState>().width = 375;
        app.world.resource_mut::<WindowState>().height = 750;
        app.tick(0.01);
        app.tick(0.01);
        let element = *app.world.get::<UiElement>(label).unwrap();
        assert_eq!(element.position, Vec2::new(0.0, 30.0));
        let mut input = app.world.resource_mut::<Input>();
        input.set_key(KeyCode::Enter, true);
        app.tick(0.01);
        assert_eq!(app.world.get::<UiText>(label).unwrap().text, "5");
        assert_eq!(app.world.get::<UiIcon>(label).unwrap().name, "heart");
        assert!(!app.world.get::<UiElement>(button).unwrap().visible);
        assert_eq!(app.world.get::<UiElement>(menu).unwrap().opacity, 0.5);
    }
}
