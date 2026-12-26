//! Finds .NET, compiles C# with it, and starts it inside this program.
//!
//! The compiler is called directly instead of through `dotnet build`: that is
//! faster, never downloads anything, and leaves the project's folder alone.

use std::collections::HashMap;
use std::ffi::c_void;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::ptr::null;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Condvar, LazyLock, Mutex, OnceLock};

use crate::csharp::Enter;

/// The oldest .NET that knows everything the engine's C# files use.
const OLDEST: u32 = 10;
const MISSING: &str = "C# scripts need the .NET SDK 10 or newer, from https://dotnet.microsoft.com/download. Install it and start again";

/// For a game that brings its compiled scripts along.
const MISSING_RUNTIME: &str = "This game needs .NET 10 or newer, which is free: https://dotnet.microsoft.com/download. Install the \".NET Runtime\" and start the game again";

/// How C# reaches the engine on computers.
const NATIVE: [(&str, &str); 1] = [("Native.cs", include_str!("../csharp/Native.cs"))];
/// The same in browsers.
const BROWSER: [(&str, &str); 2] = [
    ("Browser.cs", include_str!("../csharp/Browser.cs")),
    ("BrowserStart.cs", include_str!("../csharp/BrowserStart.cs")),
];

const ENGINE: [(&str, &str); 22] = [
    ("Values.cs", include_str!("../csharp/Values.cs")),
    ("Api.cs", include_str!("../csharp/Api.cs")),
    ("Script.cs", include_str!("../csharp/Script.cs")),
    ("Host.cs", include_str!("../csharp/Host.cs")),
    // Names that scripts from Unity use, for the functions of this engine.
    (
        "unity/Attributes.cs",
        include_str!("../csharp/unity/Attributes.cs"),
    ),
    ("unity/Events.cs", include_str!("../csharp/unity/Events.cs")),
    ("unity/Fields.cs", include_str!("../csharp/unity/Fields.cs")),
    ("unity/Game.cs", include_str!("../csharp/unity/Game.cs")),
    ("unity/Input.cs", include_str!("../csharp/unity/Input.cs")),
    ("unity/Mathf.cs", include_str!("../csharp/unity/Mathf.cs")),
    (
        "unity/Missing.cs",
        include_str!("../csharp/unity/Missing.cs"),
    ),
    (
        "unity/MonoBehaviour.cs",
        include_str!("../csharp/unity/MonoBehaviour.cs"),
    ),
    (
        "unity/Navigation.cs",
        include_str!("../csharp/unity/Navigation.cs"),
    ),
    ("unity/Object.cs", include_str!("../csharp/unity/Object.cs")),
    ("unity/Parts.cs", include_str!("../csharp/unity/Parts.cs")),
    (
        "unity/Physics.cs",
        include_str!("../csharp/unity/Physics.cs"),
    ),
    (
        "unity/Quaternion.cs",
        include_str!("../csharp/unity/Quaternion.cs"),
    ),
    ("unity/Render.cs", include_str!("../csharp/unity/Render.cs")),
    ("unity/Run.cs", include_str!("../csharp/unity/Run.cs")),
    ("unity/Shapes.cs", include_str!("../csharp/unity/Shapes.cs")),
    (
        "unity/Transform.cs",
        include_str!("../csharp/unity/Transform.cs"),
    ),
    (
        "unity/Vectors.cs",
        include_str!("../csharp/unity/Vectors.cs"),
    ),
];

/// Added to the scripts of every game.
const USINGS: &str = "\
global using System;
global using System.Collections;
global using System.Collections.Generic;
global using System.Linq;
global using RealEngine;
global using static RealEngine.Engine;
";

/// So that code editors know the engine's functions. They never compile the
/// game, but may want a place for files of their own.
const PROJECT: &str = r#"<Project>
  <!-- Made by A Real Engine, for code editors. The engine compiles scripts itself. -->
  <PropertyGroup>
    <BaseIntermediateOutputPath>.editor/csharp/obj/</BaseIntermediateOutputPath>
    <BaseOutputPath>.editor/csharp/bin/</BaseOutputPath>
  </PropertyGroup>
  <Import Project="Sdk.props" Sdk="Microsoft.NET.Sdk" />
  <PropertyGroup>
    <TargetFramework>netVERSION.0</TargetFramework>
    <ImplicitUsings>disable</ImplicitUsings>
    <Nullable>disable</Nullable>
    <AllowUnsafeBlocks>true</AllowUnsafeBlocks>
  </PropertyGroup>
  <ItemGroup>
    <Using Include="System" />
    <Using Include="System.Collections" />
    <Using Include="System.Collections.Generic" />
    <Using Include="System.Linq" />
    <Using Include="RealEngine" />
    <Using Include="RealEngine.Engine" Static="true" />
    <Reference Include="RealEngine">
      <HintPath>.editor/csharp/RealEngine.dll</HintPath>
    </Reference>
  </ItemGroup>
  <Import Project="Sdk.targets" Sdk="Microsoft.NET.Sdk" />
</Project>
"#;

struct Dotnet {
    root: PathBuf,
    /// The compiler, and the folder with descriptions of .NET's own libraries.
    /// Only the SDK has them. A game that was compiled before runs without.
    tools: Option<(PathBuf, PathBuf)>,
    version: u32,
}

/// The newest version in a folder that has one folder for each.
fn newest(folder: &Path) -> Option<(PathBuf, u32)> {
    let entries = std::fs::read_dir(folder).ok()?.flatten();
    let versions = entries.filter_map(|entry| {
        let name = entry.file_name().into_string().ok()?;
        // Previews are left out: "11.0.0-preview.1".
        let parts: Result<Vec<u32>, _> = name.split('.').map(str::parse).collect();
        let parts = parts.ok().filter(|parts| parts[0] >= OLDEST)?;
        Some((parts, entry.path()))
    });
    let (parts, path) = versions.max()?;
    Some((path, parts[0]))
}

static DOTNET: LazyLock<Option<Dotnet>> = LazyLock::new(|| {
    let home = std::env::var_os("USERPROFILE").or(std::env::var_os("HOME"));
    let program = format!("dotnet{}", std::env::consts::EXE_SUFFIX);
    let path = std::env::var_os("PATH").unwrap_or_default();
    // On Linux, the one on the path is often only a link to the real place.
    let on_path = std::env::split_paths(&path)
        .filter_map(|folder| folder.join(&program).canonicalize().ok())
        .filter_map(|program| Some(plain(program.parent()?)));
    let usual = [
        std::env::var_os("ProgramFiles").map(|folder| PathBuf::from(folder).join("dotnet")),
        home.map(|folder| PathBuf::from(folder).join(".dotnet")),
        Some("/usr/share/dotnet".into()),
        Some("/usr/lib/dotnet".into()),
        Some("/usr/local/share/dotnet".into()),
    ];
    let own = std::env::var_os("DOTNET_ROOT").map(PathBuf::from);
    let all = own.into_iter().chain(on_path);
    let found: Vec<Dotnet> = all
        .chain(usual.into_iter().flatten())
        .filter(|root| root.join(&program).is_file())
        .filter_map(|root| {
            let (_, version) = newest(&root.join("shared/Microsoft.NETCore.App"))?;
            let compiler = newest(&root.join("sdk")).map(|(sdk, _)| sdk);
            let compiler = compiler.map(|sdk| sdk.join("Roslyn/bincore/csc.dll"));
            let library = newest(&root.join("packs/Microsoft.NETCore.App.Ref"));
            let tools = compiler.filter(|file| file.is_file()).zip(library);
            Some(match tools {
                Some((compiler, (library, version))) => Dotnet {
                    tools: Some((compiler, library.join(format!("ref/net{version}.0")))),
                    root,
                    version,
                },
                None => Dotnet {
                    root,
                    tools: None,
                    version,
                },
            })
        })
        .collect();
    let complete = found.iter().position(|dotnet| dotnet.tools.is_some());
    found.into_iter().nth(complete.unwrap_or(0))
});

/// Without the `\\?\` that Windows puts in front, which .NET does not like.
fn plain(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    text.strip_prefix(r"\\?\").unwrap_or(&text).into()
}

/// Whether this computer can compile C#.
pub fn can_compile() -> bool {
    DOTNET.as_ref().is_some_and(|dotnet| dotnet.tools.is_some())
}

/// Where compiled files are kept, so that a game starts faster the next time.
fn cache() -> Result<PathBuf, String> {
    let folder = |name| std::env::var_os(name).map(PathBuf::from);
    let base = if cfg!(windows) {
        folder("LOCALAPPDATA")
    } else if cfg!(target_os = "macos") {
        folder("HOME").map(|home| home.join("Library/Caches"))
    } else {
        folder("XDG_CACHE_HOME").or_else(|| folder("HOME").map(|home| home.join(".cache")))
    };
    let base = base.ok_or("there is no folder for compiled scripts")?;
    Ok(base.join("RealEngine").join("csharp"))
}

fn hash(value: impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

fn engine_files(wire: &[(&str, &str)]) -> Vec<(String, Arc<str>)> {
    let all = ENGINE.iter().chain(wire);
    all.map(|(name, text)| (name.to_string(), (*text).into()))
        .collect()
}

/// Compiles files into a library, for the .NET whose own libraries are in
/// `library`, or for the one on this computer. The problems name file and line. In error
/// messages of running code, `label` is the folder of the files.
fn compile(
    files: &[(String, Arc<str>)],
    options: &[String],
    library: Option<&Path>,
    label: &str,
    output: &Path,
) -> Result<(), Vec<String>> {
    let failed = |error: std::io::Error| vec![format!("could not compile C#: {error}")];
    let tools = DOTNET.as_ref().and_then(|dotnet| {
        let (compiler, own) = dotnet.tools.as_ref()?;
        Some((dotnet, compiler, library.unwrap_or(own)))
    });
    let (dotnet, compiler, library) = tools.ok_or_else(|| vec![MISSING.to_string()])?;

    // Other threads and programs may be compiling as well.
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let number = COUNT.fetch_add(1, Ordering::Relaxed);
    let base = output.parent().unwrap_or(output);
    let work = base.join(format!("work-{}-{number}", std::process::id()));
    let source = work.join("source");
    let mut arguments: Vec<String> = [
        "-nologo",
        "-noconfig",
        "-nostdlib",
        "-target:library",
        "-optimize+",
        "-debug:embedded",
        "-deterministic",
        "-langversion:latest",
        "-nullable:disable",
        "-unsafe+",
        "-warn:0",
        "-utf8output",
        "-preferreduilang:en",
    ]
    .map(String::from)
    .into();
    arguments.extend_from_slice(options);
    arguments.push(format!("-pathmap:{}={label}", source.display()));
    // The library is called like its file.
    let result = work.join(output.file_name().unwrap_or_default());
    arguments.push(format!("-out:{}", result.display()));
    let mut run = || -> std::io::Result<std::process::Output> {
        std::fs::create_dir_all(&source)?;
        for entry in std::fs::read_dir(library)?.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|end| end == "dll") {
                arguments.push(format!("-r:{}", path.display()));
            }
        }
        for (name, text) in files {
            let path = Path::new(name);
            let inside = path
                .components()
                .all(|part| matches!(part, Component::Normal(_)));
            if !inside {
                continue;
            }
            let path = source.join(path);
            std::fs::create_dir_all(path.parent().unwrap_or(&source))?;
            std::fs::write(&path, text.as_bytes())?;
            arguments.push(path.display().to_string());
        }
        let list: String = arguments.iter().map(|one| format!("\"{one}\"\n")).collect();
        std::fs::write(work.join("arguments.rsp"), list)?;
        let mut command = Command::new(dotnet.root.join("dotnet"));
        command
            .arg("exec")
            .arg(compiler)
            .arg(format!("@{}", work.join("arguments.rsp").display()))
            .current_dir(&source);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        command.output()
    };
    let done = run().map_err(failed).and_then(|done| {
        if !done.status.success() {
            return Err(problems(&done, &source));
        }
        // Someone else may have been faster with the same files.
        std::fs::rename(&result, output)
            .or_else(|error| if output.exists() { Ok(()) } else { Err(error) })
            .map_err(failed)
    });
    std::fs::remove_dir_all(&work).ok();
    done
}

/// Turns "scripts/a.cs(12,5): error CS1002: ; expected" into
/// "scripts/a.cs:12: ; expected (CS1002)".
fn problems(output: &std::process::Output, source: &Path) -> Vec<String> {
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    let folder = source.display().to_string();
    let mut problems: Vec<String> = Vec::new();
    for line in text.lines() {
        let Some((place, problem)) = line.split_once(": error ") else {
            continue;
        };
        let (code, problem) = problem.split_once(": ").unwrap_or(("", problem));
        let place = place.strip_prefix(&folder).unwrap_or(place);
        let place = place.replace('\\', "/");
        let place = place.strip_prefix("/project").unwrap_or(&place);
        let place = place.trim_start_matches('/');
        let (file, position) = place.rsplit_once('(').unwrap_or((place, ""));
        let line = position.split(',').next().unwrap_or_default();
        let line = if line.is_empty() {
            file.to_string()
        } else {
            format!("{file}:{line}")
        };
        let problem = format!("{line}: {problem} ({code})");
        if !problems.contains(&problem) {
            problems.push(problem);
        }
    }
    if problems.is_empty() {
        let error = String::from_utf8_lossy(&output.stderr);
        problems.push(format!("could not compile C#: {text}{error}"));
    }
    problems
}

/// The folder of an exported game with what [`export`] wrote. Such a game
/// never compiles anything.
static COMPILED: OnceLock<PathBuf> = OnceLock::new();

/// The files of a game whose scripts were compiled before.
const ENGINE_LIBRARY: &str = "RealEngine.dll";
const ENGINE_SETTINGS: &str = "RealEngine.runtimeconfig.json";
const GAME_LIBRARY: &str = "Game.dll";

/// Makes this program use scripts that were compiled when the game was
/// exported, from the folder that [`export`] wrote. Then the computer needs
/// .NET to run them, but not the SDK. Call it before the game starts.
pub fn use_compiled(folder: &Path) -> Result<(), String> {
    let missing = [ENGINE_LIBRARY, ENGINE_SETTINGS, GAME_LIBRARY]
        .into_iter()
        .find(|name| !folder.join(name).is_file());
    if let Some(name) = missing {
        return Err(format!(
            "{} is missing. The game's folder is not complete",
            folder.join(name).display()
        ));
    }
    if DOTNET.is_none() {
        return Err(MISSING_RUNTIME.into());
    }
    COMPILED.set(plain(folder)).ok();
    // Now, so that a game that cannot run says so before it opens.
    start().map(|_| ())
}

/// The version of .NET on this computer, which exported games ask for.
pub fn version() -> Option<u32> {
    DOTNET.as_ref().map(|dotnet| dotnet.version)
}

/// What to tell when .NET is not there.
fn missing() -> &'static str {
    if COMPILED.get().is_some() {
        MISSING_RUNTIME
    } else {
        MISSING
    }
}

/// Compiles the C# scripts of a game and writes what a computer without the
/// SDK needs to run them into `folder`. `files` are the names and texts of
/// the scripts.
pub fn export(files: Vec<(String, Arc<str>)>, folder: &Path) -> Result<(), Vec<String>> {
    let game = build(files).result(true).expect("it waited")?;
    let engine = library().map_err(|problem| vec![problem])?;
    let copy = || -> std::io::Result<()> {
        std::fs::create_dir_all(folder)?;
        std::fs::copy(&game, folder.join(GAME_LIBRARY))?;
        for name in [ENGINE_LIBRARY, ENGINE_SETTINGS] {
            std::fs::copy(engine.join(name), folder.join(name))?;
        }
        Ok(())
    };
    copy().map_err(|error| vec![format!("could not write {}: {error}", folder.display())])
}

/// The folder with the engine's own library, compiled if needed.
fn library() -> Result<&'static Path, String> {
    if let Some(folder) = COMPILED.get() {
        return Ok(folder);
    }
    static FOLDER: OnceLock<Result<PathBuf, String>> = OnceLock::new();
    let folder = FOLDER.get_or_init(|| {
        let version = DOTNET.as_ref().ok_or(MISSING)?.version;
        let folder = cache()?.join(format!("engine-{:016x}", hash((ENGINE, NATIVE, version))));
        let library = folder.join("RealEngine.dll");
        let describe = |error: std::io::Error| format!("could not prepare C#: {error}");
        std::fs::create_dir_all(&folder).map_err(describe)?;
        if !library.exists() {
            let files = engine_files(&NATIVE);
            let help = format!("-doc:{}", folder.join("RealEngine.xml").display());
            compile(&files, &[help], None, "/engine", &library).map_err(|all| all.join("\n"))?;
        }
        // "Invariant": numbers look the same on every computer, as in Lua.
        let settings = format!(
            r#"{{"runtimeOptions": {{
                "tfm": "net{version}.0", "rollForward": "LatestMajor",
                "framework": {{"name": "Microsoft.NETCore.App", "version": "{version}.0.0"}},
                "configProperties": {{"System.Globalization.Invariant": true}}
            }}}}"#
        );
        std::fs::write(folder.join("RealEngine.runtimeconfig.json"), settings).map_err(describe)?;
        Ok(folder)
    });
    folder.as_deref().map_err(String::clone)
}

/// The scripts of a game in one state, compiled in the background.
#[derive(Default)]
pub(crate) struct Build {
    result: Mutex<Option<BuildResult>>,
    done: Condvar,
    /// Several worlds use the same scripts, but problems are shown once.
    pub reported: AtomicBool,
}

type BuildResult = Result<PathBuf, Vec<String>>;

impl Build {
    /// `None` if it is not done yet and should not wait.
    pub fn result(&self, wait: bool) -> Option<BuildResult> {
        let mut result = self
            .result
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        while wait && result.is_none() {
            let next = self.done.wait(result);
            result = next.unwrap_or_else(|error| error.into_inner());
        }
        result.clone()
    }
}

pub(crate) fn build(files: Vec<(String, Arc<str>)>) -> Arc<Build> {
    static BUILDS: LazyLock<Mutex<HashMap<u64, Arc<Build>>>> = LazyLock::new(Mutex::default);
    let key = hash(&files);
    let mut builds = BUILDS.lock().unwrap_or_else(|error| error.into_inner());
    if let Some(build) = builds.get(&key) {
        return build.clone();
    }
    let build = Arc::new(Build::default());
    builds.insert(key, build.clone());
    let own = build.clone();
    std::thread::spawn(move || {
        let result = std::panic::catch_unwind(|| build_game(files, key));
        let result = result.unwrap_or_else(|_| Err(vec!["the C# compiler crashed".into()]));
        *own.result.lock().unwrap_or_else(|error| error.into_inner()) = Some(result);
        own.done.notify_all();
    });
    build
}

/// Names that both the engine or .NET and `UnityEngine` have. A script that
/// says `using UnityEngine;` means those of Unity.
const SHARED: [&str; 9] = [
    "Camera", "Input", "Material", "Object", "Physics", "Random", "Ray", "Terrain", "Time",
];

fn uses(text: &str, namespace: &str) -> bool {
    let mut lines = text.lines();
    lines.any(|line| {
        // Several of them can be in one line.
        let mut parts = line.split_inclusive(';');
        parts.any(|part| {
            let part = part.trim_start_matches(['\u{feff}', ' ', '\t']);
            let name = part.strip_prefix("using ");
            let name = name.and_then(|rest| rest.strip_suffix(';'));
            name.is_some_and(|name| name.trim() == namespace)
        })
    })
}

/// Whether a file has a type or an alias of its own with this name.
fn declares(text: &str, name: &str) -> bool {
    let mut words = text
        .split(|letter: char| !letter.is_alphanumeric() && letter != '_')
        .filter(|word| !word.is_empty());
    let mut before = words.next().unwrap_or_default();
    words.any(|word| {
        let is_type = matches!(before, "class" | "struct" | "enum" | "interface" | "record");
        before = word;
        is_type && word == name
    })
}

/// Lets scripts from Unity mean its own `Time`, `Input` and so on, although the
/// engine has types with these names too. All lines keep their numbers.
fn prefer_unity(files: &mut [(String, Arc<str>)]) {
    let own: Vec<&str> = SHARED
        .into_iter()
        .chain(["Scene"])
        .filter(|name| files.iter().any(|(_, text)| declares(text, name)))
        .collect();
    for (_, text) in files {
        let mut names = Vec::new();
        if uses(text, "UnityEngine") {
            names.extend(SHARED.map(|name| (name, "UnityEngine")));
        }
        if uses(text, "UnityEngine.SceneManagement") {
            names.push(("Scene", "UnityEngine.SceneManagement"));
        }
        let taken = |name: &str| {
            let alias = |line: &str| {
                let rest = line.trim_start().strip_prefix("using ");
                let rest = rest.and_then(|rest| rest.trim_start().strip_prefix(name));
                rest.is_some_and(|rest| rest.trim_start().starts_with('='))
            };
            own.contains(&name) || text.lines().any(alias)
        };
        let added: String = names
            .into_iter()
            .filter(|(name, _)| !taken(name))
            .map(|(name, place)| format!("using {name} = {place}.{name}; "))
            .collect();
        if added.is_empty() {
            continue;
        }
        let mut start = 0;
        for line in text.split_inclusive('\n') {
            let code = line.trim_start_matches(['\u{feff}', ' ', '\t']);
            if code.starts_with("using ") {
                start += line.len() - code.len();
                break;
            }
            start += line.len();
        }
        *text = format!("{}{added}{}", &text[..start], &text[start..]).into();
    }
}

/// Says more about what a script from Unity asked for in vain.
fn explain(problem: String, files: &[(String, Arc<str>)]) -> String {
    let from_unity = files.iter().any(|(name, text)| {
        let place = problem.strip_prefix(name.as_str());
        place.is_some_and(|rest| rest.starts_with(':')) && text.contains("using Unity")
    });
    if !from_unity {
        return problem;
    }
    if let Some(problem) = problem.strip_suffix(" (CS0619)") {
        // file:1: 'Material.color' is obsolete: 'Use another material.'
        if let Some((name, help)) = problem.split_once("' is obsolete: '") {
            if let Some((place, name)) = name.rsplit_once(": '") {
                let help = help.trim_end_matches('\'');
                return format!("{place}: A Real Engine has no `{name}`. {help}");
            }
        }
    }
    if problem.contains("UnityEditor") {
        return format!("{problem}. Scripts for Unity's editor do not run here. Remove the file, or put these lines between #if UNITY_EDITOR and #endif");
    }
    let unknown = [
        "CS0103", "CS0117", "CS0234", "CS0246", "CS1061", "CS1501", "CS1739",
    ];
    if unknown.iter().any(|code| problem.contains(code)) {
        return format!("{problem}. If this is a name of UnityEngine, the engine does not have it. Its own functions are in the list of script functions");
    }
    problem
}

fn build_game(files: Vec<(String, Arc<str>)>, key: u64) -> BuildResult {
    if let Some(folder) = COMPILED.get() {
        return Ok(folder.join(GAME_LIBRARY));
    }
    let engine = library().map_err(|problem| vec![problem])?;
    let output = engine.join(format!("game-{key:016x}.dll"));
    if output.exists() {
        return Ok(output);
    }
    forget_old(engine);
    compile_game(files, &engine.join(ENGINE_LIBRARY), None, &output)?;
    Ok(output)
}

/// Compiles the scripts of a game, which use the engine's library.
fn compile_game(
    mut files: Vec<(String, Arc<str>)>,
    engine: &Path,
    library: Option<&Path>,
    output: &Path,
) -> Result<(), Vec<String>> {
    prefer_unity(&mut files);
    files.push(("(engine).cs".into(), USINGS.into()));
    let engine = format!("-r:{}", engine.display());
    compile(&files, &[engine], library, "/project", output).map_err(|problems| {
        let explained = problems.into_iter();
        explained.map(|one| explain(one, &files)).collect()
    })
}

/// The folder with .NET's own libraries in what [`export_web`] takes.
pub const WEB_LIBRARIES: &str = "libraries";

/// Compiles the C# scripts of a game for browsers. `runtime` is the folder with
/// .NET for browsers that comes with the editor. Returns all libraries that the
/// page has to load, with their names.
pub fn export_web(
    files: Vec<(String, Arc<str>)>,
    runtime: &Path,
) -> Result<Vec<(String, Vec<u8>)>, Vec<String>> {
    let failed = |problem: String| vec![problem];
    let libraries = runtime.join(WEB_LIBRARIES);
    let core = libraries.join("System.Private.CoreLib.dll");
    // Another version of .NET needs its own.
    let version = std::fs::read(&core)
        .map(hash)
        .map_err(|error| failed(format!("{}: {error}", core.display())))?;
    let key = hash((ENGINE, BROWSER, version));
    let folder = cache().map_err(failed)?.join(format!("browser-{key:016x}"));
    std::fs::create_dir_all(&folder)
        .map_err(|error| failed(format!("could not prepare C#: {error}")))?;
    let engine = folder.join(ENGINE_LIBRARY);
    if !engine.exists() {
        let files = engine_files(&BROWSER);
        compile(&files, &[], Some(&libraries), "/engine", &engine)?;
    }
    // In a folder of its own, because a library is called like its file.
    let own = folder.join(format!("game-{:016x}", hash(&files)));
    let game = own.join(GAME_LIBRARY);
    std::fs::create_dir_all(&own)
        .map_err(|error| failed(format!("could not prepare C#: {error}")))?;
    let built = compile_game(files, &engine, Some(&libraries), &game).and_then(|()| {
        let needed = crate::csharp::needs(&libraries, &[&engine, &game]).map_err(failed)?;
        let needed = needed
            .iter()
            .map(|name| libraries.join(format!("{name}.dll")));
        [engine, game]
            .into_iter()
            .chain(needed)
            .map(|path| {
                let name = path.file_name().unwrap_or_default();
                let name = name.to_string_lossy().into_owned();
                let bytes = std::fs::read(&path);
                bytes
                    .map(|bytes| (name, bytes))
                    .map_err(|error| failed(format!("{}: {error}", path.display())))
            })
            .collect()
    });
    std::fs::remove_dir_all(&own).ok();
    built
}

/// Every change makes a new file, so remove those that nobody needs any more.
fn forget_old(folder: &Path) {
    const MONTH: u64 = 30 * 24 * 60 * 60;
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let age = entry.metadata().and_then(|data| data.modified());
        let age = age.ok().and_then(|time| time.elapsed().ok());
        let old = age.is_some_and(|age| age.as_secs() > MONTH);
        if old && name.starts_with("game-") && name.ends_with(".dll") {
            std::fs::remove_file(entry.path()).ok();
        }
    }
}

/// Writes what code editors need to help with the scripts of a project. An
/// existing project file stays as it is.
pub fn prepare_folder(folder: &Path) -> Result<(), String> {
    let version = DOTNET.as_ref().ok_or(MISSING)?.version;
    let from = library()?;
    let to = folder.join(".editor/csharp");
    let write = || -> std::io::Result<()> {
        std::fs::create_dir_all(&to)?;
        for name in ["RealEngine.dll", "RealEngine.xml"] {
            let new = std::fs::read(from.join(name))?;
            // A code editor may be using it, so leave it alone if possible.
            if std::fs::read(to.join(name)).ok().as_ref() != Some(&new) {
                std::fs::write(to.join(name), new)?;
            }
        }
        let project = folder.join("Scripts.csproj");
        if !project.exists() {
            std::fs::write(project, PROJECT.replace("VERSION", &version.to_string()))?;
        }
        Ok(())
    };
    write().map_err(|error| format!("could not prepare the project for C#: {error}"))
}

// ------------------------------------------------------------- starting .NET

#[cfg(windows)]
fn wide(path: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    path.as_os_str().encode_wide().chain([0]).collect()
}
#[cfg(windows)]
type Letter = u16;
#[cfg(not(windows))]
fn wide(path: &Path) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt;
    path.as_os_str()
        .as_bytes()
        .iter()
        .copied()
        .chain([0])
        .collect()
}
#[cfg(not(windows))]
type Letter = u8;

#[repr(C)]
struct Parameters {
    size: usize,
    host_path: *const Letter,
    dotnet_root: *const Letter,
}

type Initialize = unsafe extern "C" fn(*const Letter, *const Parameters, *mut *mut c_void) -> i32;
type GetDelegate = unsafe extern "C" fn(*mut c_void, i32, *mut *const c_void) -> i32;
type Close = unsafe extern "C" fn(*mut c_void) -> i32;
type LoadFunction = unsafe extern "system" fn(
    *const Letter,
    *const Letter,
    *const Letter,
    *const c_void,
    *mut c_void,
    *mut *const c_void,
) -> i32;

/// Starts .NET once for the whole program.
pub(crate) fn start() -> Result<Enter, String> {
    STARTED.get_or_init(load).clone()
}

static STARTED: OnceLock<Result<Enter, String>> = OnceLock::new();

/// Whether [`start`] returns at once. If not, it is made ready meanwhile.
pub(crate) fn is_ready() -> bool {
    static ASKED: AtomicBool = AtomicBool::new(false);
    let ready = STARTED.get().is_some();
    if !ready && !ASKED.swap(true, Ordering::Relaxed) {
        std::thread::spawn(start);
    }
    ready
}

fn load() -> Result<Enter, String> {
    let dotnet = DOTNET.as_ref().ok_or_else(missing)?;
    let folder = library()?;
    let (host, _) = newest(&dotnet.root.join("host/fxr")).ok_or_else(missing)?;
    let name = format!(
        "{}hostfxr{}",
        std::env::consts::DLL_PREFIX,
        std::env::consts::DLL_SUFFIX
    );
    let problem = |step: &str, code: i32| format!(".NET did not start ({step}, {code:#x})");
    // Safety: these are Microsoft's documented functions for this purpose, with
    // the types they have in `hostfxr.h` and `coreclr_delegates.h`.
    unsafe {
        let host = libloading::Library::new(host.join(name)).map_err(|error| error.to_string())?;
        // It can never be unloaded.
        let host = Box::leak(Box::new(host));
        let missing = |error: libloading::Error| error.to_string();
        let initialize: libloading::Symbol<Initialize> = host
            .get(b"hostfxr_initialize_for_runtime_config")
            .map_err(missing)?;
        let get_delegate: libloading::Symbol<GetDelegate> =
            host.get(b"hostfxr_get_runtime_delegate").map_err(missing)?;
        let close: libloading::Symbol<Close> = host.get(b"hostfxr_close").map_err(missing)?;

        let program = wide(&std::env::current_exe().unwrap_or_default());
        let root = wide(&dotnet.root);
        let parameters = Parameters {
            size: size_of::<Parameters>(),
            host_path: program.as_ptr(),
            dotnet_root: root.as_ptr(),
        };
        let settings = wide(&folder.join("RealEngine.runtimeconfig.json"));
        let mut handle = std::ptr::null_mut();
        let code = initialize(settings.as_ptr(), &parameters, &mut handle);
        if code < 0 || handle.is_null() {
            return Err(problem("settings", code));
        }
        const LOAD_FUNCTION: i32 = 5;
        let mut load = null();
        let code = get_delegate(handle, LOAD_FUNCTION, &mut load);
        close(handle);
        if code < 0 || load.is_null() {
            return Err(problem("functions", code));
        }
        let load: LoadFunction = std::mem::transmute(load);

        let library = wide(&folder.join("RealEngine.dll"));
        let class = wide(Path::new("RealEngine.Internal.Host, RealEngine"));
        let method = wide(Path::new("Enter"));
        // Says that the function is made for being called from here.
        let unmanaged = usize::MAX as *const c_void;
        let mut enter = null();
        let code = load(
            library.as_ptr(),
            class.as_ptr(),
            method.as_ptr(),
            unmanaged,
            std::ptr::null_mut(),
            &mut enter,
        );
        if code < 0 || enter.is_null() {
            return Err(problem("engine", code));
        }
        Ok(std::mem::transmute::<*const c_void, Enter>(enter))
    }
}
