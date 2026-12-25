//! The MCP server of A Real Engine. An assistant starts this program and
//! talks to it over standard input and output. It passes tool calls on to
//! the open editor, and can open the editor itself.
//!
//! ```text
//! real_mcp [--project <folder>] [--editor <program>]
//! ```
//!
//! Without `--project`, the folder it is started in is the project, if it has
//! a `project.ron`. Without `--editor`, the editor is the program named in the
//! environment variable `REAL_EDITOR`, or the `real_editor` next to this one.

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    server::run();
}

#[cfg(not(target_arch = "wasm32"))]
mod server {
    use std::cell::Cell;
    use std::io::{BufRead, Write};
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    use real_mcp::{same_folder, text_result, tools_file, Door, Update};
    use serde_json::{json, Value};

    const INSTRUCTIONS: &str = "Works in the open editor of A Real Engine, where the user \
        watches. Call editor_status first. If no editor is open, call editor_open. Then \
        scene_objects shows what is in the scene. Read the project's real-engine skill \
        for how scenes, components, materials and scripts work.";

    /// How long the editor may take to start. A first start builds shaders.
    const START: Duration = Duration::from_secs(120);

    struct Server {
        project: Option<PathBuf>,
        editor: Option<String>,
        /// The process of the editor talked to last. With several open, the
        /// assistant stays with it.
        talking: Cell<Option<u32>>,
        /// The tool list the assistant saw last, to tell it when it changes.
        listed: Option<Value>,
    }

    pub fn run() {
        let mut server = Server {
            project: None,
            editor: std::env::var("REAL_EDITOR").ok(),
            listed: None,
            talking: Cell::new(None),
        };
        let mut arguments = std::env::args().skip(1);
        while let Some(argument) = arguments.next() {
            match argument.as_str() {
                "--project" => server.project = arguments.next().map(PathBuf::from),
                "--editor" => server.editor = arguments.next(),
                other => {
                    eprintln!("real_mcp: unknown argument `{other}`");
                    eprintln!("usage: real_mcp [--project <folder>] [--editor <program>]");
                    std::process::exit(2);
                }
            }
        }
        if server.project.is_none() {
            let here = std::env::current_dir().ok();
            server.project = here.filter(|folder| folder.join("project.ron").exists());
        }
        let input = std::io::stdin();
        for line in input.lock().lines() {
            let Ok(line) = line else {
                break;
            };
            if line.trim().is_empty() {
                continue;
            }
            match serde_json::from_str::<Value>(&line) {
                Ok(message) => {
                    if let Some(answer) = server.handle(&message) {
                        send(&answer);
                    }
                }
                Err(error) => send(&json!({
                    "jsonrpc": "2.0",
                    "id": null,
                    "error": { "code": -32700, "message": format!("not JSON: {error}") },
                })),
            }
        }
    }

    fn send(message: &Value) {
        let mut output = std::io::stdout().lock();
        // If nobody listens any more, there is nothing left to do.
        if writeln!(output, "{message}")
            .and_then(|()| output.flush())
            .is_err()
        {
            std::process::exit(0);
        }
    }

    fn own_tools() -> Value {
        json!([
            {
                "name": "editor_open",
                "description": "Opens the editor of A Real Engine, so that the user can \
                    watch. Opens the project of the folder this server runs in, or the one \
                    given. Does nothing if that editor is open already. Call it when \
                    editor_status says that no editor is open.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "project": {
                            "type": "string",
                            "description": "The folder of a project, which has a project.ron. \
                                Leave it out for this folder's project, or for the hub."
                        }
                    }
                }
            },
            {
                "name": "editor_status",
                "description": "Says whether the editor is open, which project and scene it \
                    shows, whether the scene has unsaved changes, whether the game is \
                    running, what is selected, and whether a newer version of the engine \
                    is out. Only the user can install that one. Call it first.",
                "inputSchema": { "type": "object", "properties": {} }
            }
        ])
    }

    impl Server {
        /// The editor that belongs to this project: the one that has it open,
        /// else one that shows the hub. Without a project, any editor.
        fn door(&self, project: Option<&Path>) -> Result<Door, String> {
            let door = self.choose(Door::all(), project)?;
            self.talking.set(Some(door.process));
            Ok(door)
        }

        fn choose(&self, mut doors: Vec<Door>, project: Option<&Path>) -> Result<Door, String> {
            // The one talked to last comes first, the others newest first.
            doors.sort_by_key(|door| Some(door.process) != self.talking.get());
            let Some(project) = project else {
                return doors.into_iter().next().ok_or_else(why_closed);
            };
            let shows = |door: &Door, folder: Option<&Path>| match (&door.project, folder) {
                (Some(open), Some(folder)) => same_folder(Path::new(open), folder),
                (None, None) => true,
                _ => false,
            };
            if let Some(door) = doors.iter().find(|door| shows(door, Some(project))) {
                return Ok(door.clone());
            }
            if let Some(door) = doors.iter().find(|door| shows(door, None)) {
                return Ok(door.clone());
            }
            Err(match doors.first().and_then(|door| door.project.clone()) {
                Some(other) => format!(
                    "An editor is open, but with another project: {other}. Call editor_open \
                     to open {} in an editor of its own.",
                    project.display()
                ),
                None => why_closed(),
            })
        }

        fn tools(&self) -> Value {
            let mut tools = own_tools();
            let live = self
                .door(self.project.as_deref())
                .and_then(|door| door.call("tools/list", &json!({})));
            let editor = match live {
                Ok(answer) => answer.get("tools").cloned(),
                Err(_) => std::fs::read_to_string(tools_file())
                    .ok()
                    .and_then(|text| serde_json::from_str::<Value>(&text).ok()),
            };
            let own: Vec<String> = names(&tools);
            if let (Some(all), Some(Value::Array(more))) = (tools.as_array_mut(), editor) {
                let new = more.into_iter().filter(|tool| {
                    let name = tool.get("name").and_then(Value::as_str);
                    name.is_some_and(|name| !own.iter().any(|known| known == name))
                });
                all.extend(new);
            }
            tools
        }

        fn handle(&mut self, message: &Value) -> Option<Value> {
            let method = message.get("method").and_then(Value::as_str)?;
            // Without an id it is a notification, which gets no answer.
            let id = message.get("id")?.clone();
            let params = message.get("params").cloned().unwrap_or(json!({}));
            let result = match method {
                "initialize" => Ok(json!({
                    "protocolVersion": params
                        .get("protocolVersion")
                        .cloned()
                        .unwrap_or(json!("2025-06-18")),
                    "capabilities": { "tools": { "listChanged": true } },
                    "serverInfo": {
                        "name": "real-engine",
                        "title": "A Real Engine",
                        "version": env!("CARGO_PKG_VERSION"),
                    },
                    "instructions": INSTRUCTIONS,
                })),
                "ping" => Ok(json!({})),
                "tools/list" => {
                    let tools = self.tools();
                    self.listed = Some(tools.clone());
                    Ok(json!({ "tools": tools }))
                }
                "tools/call" => {
                    let name = params.get("name").and_then(Value::as_str).unwrap_or("");
                    let arguments = params.get("arguments").cloned().unwrap_or(json!({}));
                    Ok(self.call(name, &arguments))
                }
                other => Err(json!({
                    "code": -32601,
                    "message": format!("unknown method `{other}`"),
                })),
            };
            Some(match result {
                Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
                Err(error) => json!({ "jsonrpc": "2.0", "id": id, "error": error }),
            })
        }

        fn call(&mut self, name: &str, arguments: &Value) -> Value {
            let result = match name {
                "editor_open" => self.open(arguments).map(|text| text_result(text, false)),
                "editor_status" => match self.door(self.project.as_deref()) {
                    Ok(door) => door.call(name, arguments),
                    Err(problem) => Ok(text_result(problem, false)),
                },
                _ => self
                    .door(self.project.as_deref())
                    .and_then(|door| door.call(name, arguments)),
            };
            let answer = result.unwrap_or_else(|problem| text_result(problem, true));
            self.tell_about_new_tools();
            answer
        }

        /// An editor that was just opened, or rebuilt, may know other tools
        /// than the assistant was told about.
        fn tell_about_new_tools(&mut self) {
            let Some(listed) = &self.listed else {
                return;
            };
            let tools = self.tools();
            if names(&tools) != names(listed) {
                self.listed = Some(tools);
                send(&json!({
                    "jsonrpc": "2.0",
                    "method": "notifications/tools/list_changed",
                }));
            }
        }

        fn open(&mut self, arguments: &Value) -> Result<String, String> {
            let asked = arguments.get("project").and_then(Value::as_str);
            let project = asked.map(PathBuf::from).or_else(|| self.project.clone());
            if let Some(folder) = &project {
                if !folder.join("project.ron").exists() {
                    return Err(format!(
                        "There is no project in {}. A project is a folder with a project.ron \
                         in it. To make one, open the editor without a project and call \
                         project_create.",
                        folder.display()
                    ));
                }
            }
            let shows = |door: &Door| match (&door.project, &project) {
                (Some(open), Some(folder)) => same_folder(Path::new(open), folder),
                (_, None) => true,
                _ => false,
            };
            if Door::all().iter().any(shows) {
                if asked.is_some() {
                    self.project = project;
                }
                return Ok("The editor is open already.".into());
            }
            // An editor that shows the hub can open the project itself.
            if let (Some(folder), Ok(door)) = (&project, self.door(project.as_deref())) {
                if door.project.is_none() {
                    let folder = folder.to_string_lossy();
                    let answer = door.call("project_open", &json!({ "folder": folder }))?;
                    self.project = project;
                    return Ok(text_of(&answer));
                }
            }
            if updating().is_some() {
                // The installer opens it. Another one would be in its way.
                return self.wait_for_update(project.as_deref());
            }
            let program = self.program()?;
            let mut command = Command::new(&program);
            if let Some(folder) = &project {
                command.arg(folder);
            }
            command
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                // Of its own, so that it stays open when the assistant ends.
                const DETACHED_PROCESS: u32 = 0x8;
                const CREATE_NEW_PROCESS_GROUP: u32 = 0x200;
                command.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
            }
            keep_own_pipes();
            let before: Vec<u32> = Door::all().iter().map(|door| door.process).collect();
            command
                .spawn()
                .map_err(|error| format!("could not start the editor `{program}`: {error}"))?;
            let started = Instant::now();
            while started.elapsed() < START {
                std::thread::sleep(Duration::from_millis(300));
                // At its first start the editor opens in a second process.
                let mut doors = Door::all().into_iter().map(|door| door.process);
                if let Some(process) = doors.find(|process| !before.contains(process)) {
                    if asked.is_some() {
                        self.project = project;
                    }
                    self.talking.set(Some(process));
                    return Ok("The editor is open now. The user can watch.".into());
                }
            }
            Err("The editor was started, but did not answer in time. Look at its window.".into())
        }

        /// Waits until the installer opened the new editor, with the project
        /// that was open before.
        fn wait_for_update(&self, project: Option<&Path>) -> Result<String, String> {
            let started = Instant::now();
            while started.elapsed() < START && updating().is_some() {
                std::thread::sleep(Duration::from_millis(300));
            }
            let door = self.door(project)?;
            Ok(match (door.project, project) {
                (None, Some(_)) => "The editor was updated and is open again, without a project. \
                     Call editor_open once more to open it."
                    .into(),
                _ => "The editor was updated and is open again.".into(),
            })
        }

        fn program(&self) -> Result<String, String> {
            if let Some(program) = &self.editor {
                return Ok(program.clone());
            }
            let name = format!("real_editor{}", std::env::consts::EXE_SUFFIX);
            let next_to_this = std::env::current_exe()
                .ok()
                .and_then(|path| Some(path.parent()?.join(&name)))
                .filter(|path| path.exists());
            next_to_this
                .map(|path| path.to_string_lossy().into_owned())
                .ok_or_else(|| {
                    format!(
                        "The editor was not found. Put `{name}` next to this program, or name \
                         it in the environment variable REAL_EDITOR, or start this server \
                         with --editor <program>. In the engine's own repository, run \
                         `cargo build -p real_editor` first."
                    )
                })
        }
    }

    /// On Windows a started program gets every handle that can be passed on,
    /// also the pipes this server talks to the assistant through. The editor
    /// would hold them open for as long as it runs, and the assistant would
    /// never see this server end.
    #[cfg(windows)]
    fn keep_own_pipes() {
        use std::os::windows::io::AsRawHandle;
        const HANDLE_FLAG_INHERIT: u32 = 1;
        #[link(name = "kernel32")]
        extern "system" {
            fn SetHandleInformation(handle: *mut std::ffi::c_void, mask: u32, flags: u32) -> i32;
        }
        let handles = [
            std::io::stdin().as_raw_handle(),
            std::io::stdout().as_raw_handle(),
            std::io::stderr().as_raw_handle(),
        ];
        for handle in handles {
            // SAFETY: the handles are this program's own and stay open. The
            // call only clears a flag, and failing is harmless.
            unsafe {
                SetHandleInformation(handle.cast(), HANDLE_FLAG_INHERIT, 0);
            }
        }
    }

    #[cfg(not(windows))]
    fn keep_own_pipes() {}

    /// The new version that is being installed right now.
    fn updating() -> Option<Update> {
        Update::read().filter(Update::is_under_way)
    }

    /// Why no editor answers, and what to do about it.
    fn why_closed() -> String {
        match updating() {
            Some(update) => format!(
                "The user is updating the editor to version {}. It is closed for about a minute \
                 and opens again by itself. Call editor_open to wait for it. Everything goes on \
                 as before then.",
                update.to
            ),
            None => "The editor is not open. Call editor_open first.".into(),
        }
    }

    fn names(tools: &Value) -> Vec<String> {
        let tools = tools.as_array().map(Vec::as_slice).unwrap_or_default();
        let name = |tool: &Value| Some(tool.get("name")?.as_str()?.to_string());
        tools.iter().filter_map(name).collect()
    }

    fn text_of(answer: &Value) -> String {
        let first = answer.get("content").and_then(|content| content.get(0));
        let text = first
            .and_then(|part| part.get("text"))
            .and_then(Value::as_str);
        text.unwrap_or("Done.").to_string()
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn door(process: u32, project: Option<&str>) -> Door {
            Door {
                port: 0,
                key: String::new(),
                project: project.map(String::from),
                process,
                program: None,
            }
        }

        #[test]
        fn the_editor_talked_to_is_kept_when_another_one_is_newer() {
            let server = Server {
                project: None,
                editor: None,
                listed: None,
                talking: Cell::new(Some(1)),
            };
            let doors = vec![door(2, Some("b")), door(1, Some("a"))];
            assert_eq!(server.choose(doors, None).unwrap().process, 1);
            // Gone: the newest takes over.
            let doors = vec![door(3, None), door(2, None)];
            assert_eq!(server.choose(doors, None).unwrap().process, 3);
        }
    }
}
