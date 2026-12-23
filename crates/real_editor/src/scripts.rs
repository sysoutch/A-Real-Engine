//! Creating scripts, giving them to objects, and changing their settings.

use std::path::{Path, PathBuf};

use egui::{DragValue, RichText, Ui};
use real_engine::prelude::{Assets, Shader};
use real_runtime::{AssetKind, CSHARP_END, SCRIPT_END};
use real_scene::RawValue;
use real_script::{dotnet, Property, Script, ScriptFiles, Scripts};

use crate::document::Id;
use crate::icons;
use crate::inspector::readable;
use crate::theme::*;
use crate::widgets::{self, Tool};
use crate::workspace::{file_label, Dialog, Workspace};

const LUA: &str = "\
local NAME = {
\tspeed = 5, -- can be changed in the inspector
}

-- Once, before the first update.
function NAME:start()
end

-- Every frame. `dt` is the time since the last one, in seconds.
function NAME:update(dt)
\tlocal entity = self.entity
\tentity.position = entity.position + input.direction() * self.speed * dt
end

return NAME
";

const CSHARP: &str = "\
public class NAME : Script
{
    public float speed = 5; // can be changed in the inspector

    // Once, before the first update.
    public override void Start()
    {
    }

    // Every frame. `dt` is the time since the last one, in seconds.
    public override void Update(float dt)
    {
        Entity.Position += Input.Direction() * speed * dt;
    }
}
";

/// Scripts with these names would hide a class of the engine.
const TAKEN: [&str; 18] = [
    "Audio",
    "Camera",
    "Data",
    "Engine",
    "Entity",
    "Input",
    "Material",
    "Particles",
    "Physics",
    "Random",
    "Ray",
    "Scene",
    "Script",
    "Time",
    "Timer",
    "Ui",
    "Vector",
    "Console",
];

/// A name for the table or class in a new script: "big enemy" becomes
/// "BigEnemy". C# finds the class of a file by it.
fn class_name(name: &str) -> String {
    let words = name.split(|c: char| !c.is_alphanumeric());
    let joined: String = words
        .filter_map(|word| {
            let mut letters = word.chars();
            let first = letters.next()?.to_uppercase();
            Some(format!("{first}{}", letters.as_str()))
        })
        .collect();
    match joined.chars().next() {
        Some(first) if first.is_alphabetic() => joined,
        _ => format!("Script{joined}"),
    }
}

fn is_csharp(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(CSHARP_END)
}

/// The choice between the languages for a new script.
pub fn choose_language(ui: &mut Ui, csharp: &mut bool) {
    ui.horizontal(|ui| {
        ui.radio_value(csharp, false, "Lua")
            .on_hover_text("Simple, and runs everywhere");
        ui.radio_value(csharp, true, "C#")
            .on_hover_text("For Windows, Linux and macOS. Not in browsers and on phones yet");
    });
    if *csharp && !dotnet::can_compile() {
        let text = "C# needs the .NET SDK 10 or newer. Install it, then start the editor again.";
        ui.colored_label(ui.visuals().warn_fg_color, text);
        ui.hyperlink("https://dotnet.microsoft.com/download");
    }
}

/// Opens a file or a folder with the program that the computer uses for it.
pub(crate) fn open_file(path: &Path) {
    // Explorer does not understand forward slashes.
    let path: PathBuf = path.components().collect();
    open(&path);
}

/// Shows a page in the browser.
pub(crate) fn open_address(address: &str) {
    open(Path::new(address));
}

fn open(what: &Path) {
    let program = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    if let Err(error) = std::process::Command::new(program).arg(what).spawn() {
        log::error!("could not open {}: {error}", what.display());
    }
}

impl Workspace {
    pub fn open_script(&self, name: &str) {
        if !self.silent {
            open_file(&self.project.path(name));
        }
    }

    /// Creates a script file, and gives it to an object if there is one.
    pub fn new_script(&mut self, name: &str, owner: Option<Id>, csharp: bool) -> Option<String> {
        let (file, text) = if csharp {
            let taken = TAKEN.contains(&&*class_name(name));
            let name = if taken { &format!("my {name}") } else { name };
            let file = self.free_name("scripts", name, CSHARP_END);
            // Two classes cannot have the same name, so use the file's.
            let name = Path::new(&file).file_stem().unwrap_or_default();
            let class = class_name(&name.to_string_lossy());
            (file, CSHARP.replace("NAME", &class))
        } else {
            let file = self.free_name("scripts", name, SCRIPT_END);
            // Names in Lua only have simple letters.
            let simple = name.replace(|c: char| !c.is_ascii(), " ");
            (file, LUA.replace("NAME", &class_name(&simple)))
        };
        if let Err(error) = self.project.write(&file, &text) {
            log::error!("{error}");
            return None;
        }
        self.refresh();
        self.prepare_csharp();
        if let Some(id) = owner {
            self.add_script(id, &file);
        }
        self.open_script(&file);
        Some(file)
    }

    /// Whether the project has scripts in C#.
    pub fn uses_csharp(&self) -> bool {
        self.assets.iter().any(|(_, name)| is_csharp(name))
    }

    /// Makes code editors know the engine, and compiles the scripts so that
    /// the game starts faster.
    pub fn prepare_csharp(&mut self) {
        let mut files = self.assets.iter().map(|(_, name)| name);
        let Some(file) = files.find(|name| is_csharp(name)).cloned() else {
            return;
        };
        real_script::properties(&mut self.live.app.world, &file).ok();
        if self.silent || !dotnet::can_compile() {
            return;
        }
        let folder = self.project.folder.clone();
        std::thread::spawn(move || {
            if let Err(problem) = dotnet::prepare_folder(&folder) {
                log::warn!("{problem}");
            }
        });
    }

    /// Removes scripts whose files are gone. In C#, a class would exist twice
    /// after its file got another name. What names a shader file that is gone
    /// shows that it is missing.
    pub fn forget_scripts(&mut self) {
        let known = |name: &str| self.assets.iter().any(|(_, asset)| asset == name);
        let is_code = |name: &str| {
            matches!(
                AssetKind::of(name),
                Some(AssetKind::Script | AssetKind::Shader)
            )
        };
        let names = self.stamps.keys();
        let gone: Vec<String> = names
            .filter(|name| is_code(name) && !known(name))
            .cloned()
            .collect();
        for name in gone {
            self.stamps.remove(&name);
            let play = self.play.as_mut().map(|play| &mut play.live);
            for live in play.into_iter().chain([&mut self.live]) {
                let world = &mut live.app.world;
                if AssetKind::of(&name) == Some(AssetKind::Shader) {
                    let mut shaders = world.resource_mut::<Assets<Shader>>();
                    shaders.add_named(&*name, Shader::missing(&name));
                } else {
                    world.resource_mut::<ScriptFiles>().remove(&name);
                }
            }
        }
    }

    pub fn add_script(&mut self, id: Id, file: &str) {
        let text = self
            .document
            .get(id)
            .and_then(|node| node.components.get("Scripts").cloned());
        let mut scripts: Scripts = match text {
            Some(text) => match text.into_rust() {
                Ok(scripts) => scripts,
                Err(error) => {
                    log::error!("`Scripts`: {error}");
                    return;
                }
            },
            None => Scripts::default(),
        };
        scripts.0.push(Script::new(file));
        self.set_scripts(id, &scripts);
    }

    fn set_scripts(&mut self, id: Id, scripts: &Scripts) {
        match RawValue::from_rust(scripts) {
            Ok(text) => self.document.edit(id, |node| {
                node.components.insert("Scripts".into(), text);
            }),
            Err(error) => log::error!("`Scripts`: {error}"),
        }
    }

    pub fn script_menu(&mut self, ui: &mut Ui, id: Id) {
        let label = widgets::label(icons::CODE, YELLOW, "Add script");
        ui.menu_button(label, |ui| {
            ui.set_min_width(170.0);
            let files = self.assets.iter();
            let files: Vec<String> = files
                .filter(|(kind, _)| *kind == AssetKind::Script)
                .map(|(_, name)| name.clone())
                .collect();
            for file in files {
                let name = file_label(&file);
                let button = widgets::entry_with(ui, icons::CODE, YELLOW, &name, "", true);
                if button.on_hover_text(&file).clicked() {
                    self.add_script(id, &file);
                }
            }
            ui.separator();
            if widgets::entry(ui, icons::PLUS_CIRCLE, GOOD, "New script…") {
                self.dialog = Some(Dialog::NewScript(
                    "new script".into(),
                    Some(id),
                    self.uses_csharp(),
                ));
            }
        });
    }

    /// The `Scripts` component, with the settings that each script offers.
    pub fn script_inspector(&mut self, ui: &mut Ui, id: Id, text: &RawValue) {
        let before: Scripts = match text.into_rust() {
            Ok(scripts) => scripts,
            Err(problem) => {
                ui.colored_label(ui.visuals().warn_fg_color, problem.to_string());
                return;
            }
        };
        let mut scripts = before.clone();
        let mut remove = None;
        for (index, script) in scripts.0.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                widgets::check(ui, &mut script.enabled).on_hover_text("Whether this script runs");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    let button = Tool::new(icons::TRASH, "Remove this script");
                    if button.color(WEAK).show(ui).clicked() {
                        remove = Some(index);
                    }
                    let button = Tool::new(icons::ARROW_SQUARE_OUT, "Open this script");
                    if button.color(BLUE).show(ui).clicked() {
                        self.open_script(&script.file);
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        let name = file_label(&script.file);
                        let label = widgets::label(icons::CODE, YELLOW, &name);
                        ui.add(egui::Label::new(label).truncate())
                            .on_hover_text(&script.file);
                    });
                });
            });
            match real_script::properties(&mut self.live.app.world, &script.file) {
                Ok(settings) => {
                    crate::inspector::grid(ui, &format!("script {id} {index}"), |ui| {
                        for (name, usual) in &settings {
                            setting(ui, script, name, usual);
                            ui.end_row();
                        }
                    });
                }
                Err(problem) => {
                    ui.colored_label(ui.visuals().error_fg_color, problem);
                }
            }
            ui.add_space(4.0);
        }
        if let Some(index) = remove {
            scripts.0.remove(index);
        }
        if scripts != before {
            self.set_scripts(id, &scripts);
        }
        self.script_menu(ui, id);
    }
}

/// One setting. Only values that differ from the script's own are stored, so
/// changing the script still reaches all other objects.
fn setting(ui: &mut Ui, script: &mut Script, name: &str, usual: &Property) {
    let own = script.values.get(name).filter(|own| {
        // The script may offer something else under this name by now.
        std::mem::discriminant(*own) == std::mem::discriminant(usual)
    });
    let mut value = own.unwrap_or(usual).clone();
    let label = RichText::new(readable(name));
    crate::inspector::name(
        ui,
        match own {
            Some(_) => label.color(BLUE),
            None => label,
        },
    );
    ui.horizontal(|ui| {
        match &mut value {
            Property::Bool(value) => {
                widgets::check(ui, value);
            }
            Property::Number(value) => {
                crate::inspector::number(ui, DragValue::new(value).speed(0.05).max_decimals(3));
            }
            Property::Text(value) => {
                ui.add(egui::TextEdit::singleline(value).desired_width(150.0));
            }
            Property::Vector(value) => {
                let parts = value.as_mut();
                let count = parts.len();
                for (index, part) in parts.iter_mut().enumerate() {
                    let field = DragValue::new(part).speed(0.05).max_decimals(3);
                    crate::inspector::axis_field(ui, index, count, field);
                }
            }
        }
        let reset = own.is_some()
            && ui
                .small_button(icons::ARROW_COUNTER_CLOCKWISE)
                .on_hover_text("Use the value from the script")
                .clicked();
        if reset {
            value = usual.clone();
        }
    });
    if value == *usual {
        if own.is_some() {
            script.values.remove(name);
        }
    } else if own != Some(&value) {
        script.values.insert(name.into(), value);
    }
}
