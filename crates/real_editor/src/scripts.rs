//! Creating scripts, giving them to objects, and changing their settings.

use std::path::{Path, PathBuf};

use egui::{Color32, DragValue, RichText, Ui};
use real_engine::prelude::{Assets, Shader};
use real_runtime::{AssetKind, CSHARP_END, JAVASCRIPT_END, NODES_END, SCRIPT_END, TYPESCRIPT_END};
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

const JAVASCRIPT: &str = "\
export default class NAME extends Script {
\tspeed = 5; // can be changed in the inspector

\t// Once, before the first update.
\tstart() {
\t}

\t// Every frame. `dt` is the time since the last one, in seconds.
\tupdate(dt) {
\t\tconst { entity } = this;
\t\tentity.position = entity.position.plus(input.direction().times(this.speed * dt));
\t}
}
";

const TYPESCRIPT: &str = "\
export default class NAME extends Script {
\tspeed = 5; // can be changed in the inspector

\t// Once, before the first update.
\tstart(): void {
\t}

\t// Every frame. `dt` is the time since the last one, in seconds.
\tupdate(dt: number): void {
\t\tconst { entity } = this;
\t\tentity.position = entity.position.plus(input.direction().times(this.speed * dt));
\t}
}
";

/// Moves with the arrow keys, like the others.
const NODES: &str = r#"(
    variables: [
        (name: "speed", kind: Number, usual: Some(Number(5.0)), shown: true),
    ],
    nodes: {
        1: (kind: "on frame", at: (0.0, 0.0), next: {"then": 2}),
        2: (kind: "move", at: (540.0, 0.0), with: {"by": From(3, "result")}),
        3: (kind: "times place", at: (300.0, 100.0), with: {"by": From(5, "result"), "place": From(4, "result")}),
        4: (kind: "input.direction", at: (20.0, 120.0)),
        5: (kind: "multiply", at: (40.0, 200.0), with: {"a": From(6, "value"), "b": From(1, "seconds")}),
        6: (kind: "get", of: "speed", at: (-120.0, 220.0)),
    },
    frames: [
        (text: "Moves with the arrow keys", at: (-150.0, -60.0), size: (930.0, 390.0), color: 1),
    ],
)
"#;

/// Tells code editors about the engine's functions, in projects with
/// JavaScript or TypeScript. The user may change it.
const CODE_EDITOR_FILE: &str = "tsconfig.json";
const CODE_EDITOR: &str = r#"{
  // For code editors only. The engine does not read this file.
  "compilerOptions": {
    "target": "es2023",
    "lib": ["es2023"],
    "module": "esnext",
    "moduleResolution": "bundler",
    "types": [],
    "allowJs": true,
    "strict": true,
    "strictPropertyInitialization": false,
    "noEmit": true,
    "allowImportingTsExtensions": true,
    "erasableSyntaxOnly": true,
    "verbatimModuleSyntax": true
  },
  "include": ["**/*", ".editor/real-engine.d.ts"]
}
"#;
/// In a hidden folder, because it is written anew for every version.
const TYPES_FILE: &str = ".editor/real-engine.d.ts";

/// What a new script can be written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScriptLanguage {
    Lua,
    /// Connected in the editor instead of written.
    Nodes,
    JavaScript,
    TypeScript,
    CSharp,
}

impl ScriptLanguage {
    pub const ALL: [Self; 5] = [
        Self::Nodes,
        Self::Lua,
        Self::JavaScript,
        Self::TypeScript,
        Self::CSharp,
    ];

    pub fn of(file: &str) -> Self {
        let file = file.to_ascii_lowercase();
        let found = Self::ALL.into_iter().find(|one| file.ends_with(one.end()));
        found.unwrap_or(Self::Lua)
    }

    pub fn end(self) -> &'static str {
        match self {
            Self::Lua => SCRIPT_END,
            Self::Nodes => NODES_END,
            Self::JavaScript => JAVASCRIPT_END,
            Self::TypeScript => TYPESCRIPT_END,
            Self::CSharp => CSHARP_END,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Lua => "Lua",
            Self::Nodes => "Nodes",
            Self::JavaScript => "JavaScript",
            Self::TypeScript => "TypeScript",
            Self::CSharp => "C#",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Self::Lua => "Simple, and runs everywhere",
            Self::Nodes => "Connected with the mouse, without writing code. Runs everywhere",
            Self::JavaScript => {
                "For computers and browsers. In browsers, the browser itself runs it"
            }
            Self::TypeScript => "JavaScript with types, for more help from code editors",
            Self::CSharp => "For computers, browsers and phones. Makes games for browsers larger",
        }
    }

    fn is_javascript(self) -> bool {
        matches!(self, Self::JavaScript | Self::TypeScript)
    }
}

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
    ScriptLanguage::of(name) == ScriptLanguage::CSharp
}

/// The choice between the languages for a new script.
pub fn choose_language(ui: &mut Ui, language: &mut ScriptLanguage) {
    ui.add_space(4.0);
    // Each gets the room its name needs, and an equal part of what is left.
    const GAP: f32 = 4.0;
    let font = egui::TextStyle::Button.resolve(ui.style());
    let widths = ScriptLanguage::ALL.map(|one| {
        let name = one.name().to_owned();
        let galley = ui
            .painter()
            .layout_no_wrap(name, font.clone(), Color32::WHITE);
        galley.size().x
    });
    let count = widths.len() as f32;
    let left = ui.available_width() - widths.iter().sum::<f32>() - GAP * (count - 1.0);
    let more = (left / count).floor().max(8.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        ui.spacing_mut().button_padding.x = 2.0;
        for (one, width) in ScriptLanguage::ALL.into_iter().zip(widths) {
            let button = egui::Button::selectable(*language == one, one.name());
            let button = button.wrap_mode(egui::TextWrapMode::Extend);
            if ui.add_sized([width + more, 30.0], button).clicked() {
                *language = one;
            }
        }
    });
    ui.add_space(2.0);
    ui.weak(language.about());
    if *language == ScriptLanguage::CSharp && !dotnet::can_compile() {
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

/// Opens a script in JavaScript or TypeScript. Windows would run the first in
/// its own way when it is opened, and takes the second for a video.
fn open_javascript(folder: &Path, file: &Path) {
    let paths = std::env::var_os("PATH").unwrap_or_default();
    let names: &[&str] = match cfg!(windows) {
        true => &["code.cmd", "codium.cmd"],
        false => &["code", "codium"],
    };
    let found = names.iter().find_map(|name| {
        let mut places = std::env::split_paths(&paths).map(|place| place.join(name));
        places.find(|place| place.is_file())
    });
    let mut command = match found {
        Some(program) => {
            // With its folder, so that it finds the types of the engine.
            let mut command = std::process::Command::new(program);
            command.arg(folder).arg(file);
            command
        }
        None if cfg!(windows) => {
            let mut command = std::process::Command::new("notepad");
            command.arg(file);
            command
        }
        None if cfg!(target_os = "macos") => {
            let mut command = std::process::Command::new("open");
            command.arg("-t").arg(file);
            command
        }
        None => return open_file(file),
    };
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    if let Err(error) = command.spawn() {
        log::error!("could not open {}: {error}", file.display());
    }
}

impl Workspace {
    pub fn open_script(&mut self, name: &str) {
        if ScriptLanguage::of(name) == ScriptLanguage::Nodes {
            self.open_nodes(name);
            return;
        }
        if self.silent {
            return;
        }
        let path: PathBuf = self.project.path(name).components().collect();
        match ScriptLanguage::of(name).is_javascript() {
            true => open_javascript(&self.project.folder, &path),
            false => open_file(&path),
        }
    }

    /// Whether a file has this class for C#, as "BigEnemy.cs" or "big enemy.cs".
    fn has_script_class(&self, class: &str) -> bool {
        let mut files = self.assets.iter().filter(|(_, name)| is_csharp(name));
        files.any(|(_, file)| {
            let name = Path::new(file).file_stem().unwrap_or_default();
            class_name(&name.to_string_lossy()).eq_ignore_ascii_case(class)
        })
    }

    /// Creates a script file, and gives it to an object if there is one.
    pub fn new_script(
        &mut self,
        name: &str,
        owner: Option<Id>,
        language: ScriptLanguage,
    ) -> Option<String> {
        let (file, text) = if language == ScriptLanguage::CSharp {
            // The file is named like its class, as is usual in C#.
            let (folder, name) = match name.rsplit_once('/') {
                Some((folder, name)) => (format!("scripts/{folder}"), name),
                None => ("scripts".into(), name),
            };
            let mut class = class_name(name);
            if TAKEN.contains(&&*class) {
                class.insert_str(0, "My");
            }
            // Two classes cannot have the same name, and neither can files.
            let mut free = class.clone();
            let mut number = 2;
            while self.has_script_class(&free) {
                free = format!("{class}{number}");
                number += 1;
            }
            let file = format!("{folder}/{free}{CSHARP_END}");
            (file, CSHARP.replace("NAME", &free))
        } else {
            let file = self.free_name("scripts", name, language.end());
            // Names in Lua only have simple letters.
            let simple = name.replace(|c: char| !c.is_ascii(), " ");
            let mut class = class_name(&simple);
            if language.is_javascript() && TAKEN.contains(&&*class) {
                class.insert_str(0, "My");
            }
            let text = match language {
                ScriptLanguage::Nodes => NODES,
                ScriptLanguage::JavaScript => JAVASCRIPT,
                ScriptLanguage::TypeScript => TYPESCRIPT,
                _ => LUA,
            };
            let text = match language {
                ScriptLanguage::Nodes => crate::nodes::in_order(text, &self.node_catalogue()),
                _ => text.replace("NAME", &class),
            };
            (file, text)
        };
        if let Err(error) = self.project.write(&file, &text) {
            log::error!("{error}");
            return None;
        }
        self.refresh();
        self.prepare_scripts();
        if let Some(id) = owner {
            self.add_script(id, &file);
        }
        self.open_script(&file);
        Some(file)
    }

    /// What to suggest for a new script. Without a choice the presets come with Lua,
    /// so any other language is there because the user wanted it.
    pub fn usual_language(&self) -> ScriptLanguage {
        let scripts = self.assets.iter();
        let scripts = scripts.filter(|(kind, _)| *kind == AssetKind::Script);
        let used: Vec<_> = scripts.map(|(_, name)| ScriptLanguage::of(name)).collect();
        // Small scripts in Lua often stand beside those made of nodes.
        let order = [ScriptLanguage::Lua, ScriptLanguage::Nodes].into_iter();
        let others = ScriptLanguage::ALL.into_iter().skip(2).rev();
        let mut order = others.chain(order.rev());
        order
            .find(|language| used.contains(language))
            .unwrap_or(ScriptLanguage::Lua)
    }

    /// Makes code editors know the engine's functions, for the languages that
    /// the project uses.
    pub fn prepare_scripts(&mut self) {
        self.prepare_csharp();
        self.prepare_javascript();
    }

    fn prepare_javascript(&self) {
        let is_javascript = |name: &str| {
            AssetKind::of(name) == Some(AssetKind::Script)
                && ScriptLanguage::of(name).is_javascript()
        };
        if !self.assets.iter().any(|(_, name)| is_javascript(name)) {
            return;
        }
        let types = real_script::type_definitions(self.live.app.world.resource());
        let known = std::fs::read_to_string(self.project.path(TYPES_FILE));
        let mut files = Vec::new();
        if known.ok().as_deref() != Some(&*types) {
            files.push((TYPES_FILE, &*types));
        }
        if !self.project.path(CODE_EDITOR_FILE).exists() {
            files.push((CODE_EDITOR_FILE, CODE_EDITOR));
        }
        for (name, text) in files {
            if let Err(problem) = self.project.write(name, text) {
                log::warn!("{problem}");
            }
        }
    }

    /// Makes code editors know the engine, and compiles the scripts so that
    /// the game starts faster.
    fn prepare_csharp(&mut self) {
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
                let icon = icons::of_script(&file);
                let button = widgets::entry_with(ui, icon, YELLOW, &name, "", true);
                if button.on_hover_text(&file).clicked() {
                    self.add_script(id, &file);
                }
            }
            ui.separator();
            if widgets::entry(ui, icons::PLUS_CIRCLE, GOOD, "New script…") {
                self.dialog = Some(Dialog::NewScript(
                    "new script".into(),
                    Some(id),
                    self.usual_language(),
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
                        let label = widgets::label(icons::of_script(&script.file), YELLOW, &name);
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
