//! Worlds from text, with Via: https://github.com/softmarshmallow/via
//!
//! A world is a text file in the project's folder `worlds`. Via, a program of
//! its own, turns it into ground, water and places for things. The editor makes
//! a prefab of that. Finished games contain only the prefab, never Via.

mod built;
mod glb;
mod make;
mod program;
mod shapes;
mod window;

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::time::{Duration, Instant};

pub use make::FOLDER;
pub use program::VERSION;
pub use window::show;

use crate::document::{Id, Node};
use crate::workspace::{file_label, Workspace};

const WORLD_END: &str = ".toml";
const STARTER: &str = include_str!("starter.toml");

pub fn is_installed() -> bool {
    program::find().is_some()
}

/// What is going on in the background.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Work {
    Installing,
    Building(String),
}

enum Ready {
    Installed,
    Built(String, Box<make::Made>),
}

/// The worlds of a project, and what is being done with them.
#[derive(Default)]
pub struct Worlds {
    work: Option<(Work, Receiver<Result<Ready, String>>)>,
    /// How the last work ended.
    pub news: Option<Result<String, String>>,
    /// The name of a new world, while it is typed.
    pub new_name: String,
    installed: Option<bool>,
}

impl Worlds {
    pub fn work(&self) -> Option<&Work> {
        self.work.as_ref().map(|(work, _)| work)
    }

    /// Whether Via is there. Looked up once, not for every picture.
    pub fn installed(&mut self) -> bool {
        *self.installed.get_or_insert_with(is_installed)
    }

    /// For pictures of the window.
    pub fn pretend(&mut self, installed: bool) {
        self.installed = Some(installed);
    }

    /// Looks again, for when the window opens.
    pub fn look_again(&mut self) {
        self.installed = None;
        if self.work.is_none() {
            self.news = None;
        }
    }

    fn start(&mut self, work: Work, run: impl FnOnce() -> Result<Ready, String> + Send + 'static) {
        let (sender, receiver) = channel();
        std::thread::spawn(move || sender.send(run()).ok());
        self.news = None;
        self.work = Some((work, receiver));
    }

    /// Downloads and installs Via. Only after the user said so.
    pub fn install(&mut self) {
        self.start(Work::Installing, || {
            program::install().map(|()| Ready::Installed)
        });
    }
}

/// A name that is also a good file name.
fn world_name(name: &str) -> Result<String, String> {
    let name = name.trim().trim_end_matches(WORLD_END);
    let good = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-');
    if name.is_empty() || name.len() > 60 || !name.chars().all(good) {
        return Err("A world's name is made of letters, digits, _ and -.".into());
    }
    Ok(name.into())
}

/// Builds a world in a folder of its own outside of the project.
fn build(source: &Path, world: &str) -> Result<Ready, String> {
    let folder = std::env::temp_dir().join(format!("real_via_{}_{world}", std::process::id()));
    let result = program::build(source, &folder.join("out")).and_then(|remarks| {
        let built = built::read(&folder.join("out"))?;
        let mut made = make::make(&built, world)?;
        made.notes.extend(remarks);
        Ok(made)
    });
    std::fs::remove_dir_all(&folder).ok();
    result.map(|made| Ready::Built(world.into(), Box::new(made)))
}

impl Workspace {
    /// The names of the project's worlds.
    pub fn worlds_there(&self) -> Vec<String> {
        let entries = std::fs::read_dir(self.project.path(FOLDER));
        let mut names: Vec<String> = entries
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                name.strip_suffix(WORLD_END).map(String::from)
            })
            .collect();
        names.sort();
        names
    }

    pub fn world_file(&self, name: &str) -> PathBuf {
        self.project.path(&format!("{FOLDER}/{name}{WORLD_END}"))
    }

    /// Writes the text of a world. Without a text, a new world gets one to
    /// start from. Returns its name.
    pub fn write_world(&mut self, name: &str, text: Option<&str>) -> Result<String, String> {
        let name = world_name(name)?;
        let there = self.world_file(&name).exists();
        if there && text.is_none() {
            return Err(format!("There already is a world named {name}."));
        }
        let first = STARTER.replace("\"meadow\"", &format!("\"{name}\""));
        let file = format!("{FOLDER}/{name}{WORLD_END}");
        self.project.write(&file, text.unwrap_or(&first))?;
        Ok(name)
    }

    /// Starts to build a world. [`Workspace::follow_worlds`] brings it in.
    pub fn build_world(&mut self, name: &str) -> Result<(), String> {
        let name = world_name(name)?;
        if self.worlds.work.is_some() {
            return Err("Something is still being built or installed.".into());
        }
        if self.play.is_some() {
            return Err("Stop the game first.".into());
        }
        let source = self.world_file(&name);
        if !source.is_file() {
            return Err(format!("There is no world named {name}."));
        }
        let work = Work::Building(name.clone());
        self.worlds.start(work, move || build(&source, &name));
        Ok(())
    }

    /// Brings in what was finished in the background. Called for every picture.
    pub fn follow_worlds(&mut self) {
        let Some((_, receiver)) = &self.worlds.work else {
            return;
        };
        let result = match receiver.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("It stopped without an answer.".into()),
        };
        self.worlds.work = None;
        self.worlds.installed = None;
        self.worlds.news = Some(match result {
            Ok(Ready::Installed) => Ok("Via is installed.".into()),
            Ok(Ready::Built(name, made)) => self.bring_in(&name, &made),
            Err(problem) => Err(problem),
        });
    }

    /// Waits for the work in the background, for an assistant.
    pub fn wait_for_worlds(&mut self, longest: Duration) {
        let start = Instant::now();
        while self.worlds.work.is_some() && start.elapsed() < longest {
            std::thread::sleep(Duration::from_millis(20));
            self.follow_worlds();
        }
    }

    fn bring_in(&mut self, name: &str, made: &make::Made) -> Result<String, String> {
        let kept = make::write(made, &self.project.folder)?;
        self.refresh();
        // While a prefab is open, the scene waits below it.
        if self.prefab().is_some() {
            return Ok(format!(
                "{name} is built. Go back to the scene and drag {} into it, if it is not there yet.",
                file_label(&made.prefab)
            ));
        }
        let used = |workspace: &Self| {
            let mut ids = workspace.document.ids().iter().copied();
            ids.find(|id| {
                let node = workspace.document.get(*id);
                node.is_some_and(|node| node.prefab.as_deref() == Some(&made.prefab))
            })
        };
        let place: Id = match used(self) {
            Some(id) => id,
            None => self.document.add(Node {
                name: name.into(),
                parent: None,
                prefab: Some(made.prefab.clone()),
                components: Default::default(),
            }),
        };
        self.selection = vec![place];
        self.material = None;
        self.commit();
        let [wide, deep] = made.size;
        let mut text = format!(
            "{name} is in the scene: {wide:.0} by {deep:.0} meters, {} things, {} triangles of ground and water.",
            made.things, made.triangles
        );
        if !kept.is_empty() {
            let count = kept.len();
            text += &format!(
                "\n{count} materials and prefabs that you may have changed were left as they are."
            );
        }
        for note in &made.notes {
            text += &format!("\n{note}");
        }
        log::info!("built the world {name}");
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_of_worlds_are_file_names() {
        assert_eq!(world_name(" valley.toml ").unwrap(), "valley");
        for name in ["", "a/b", "..", "a b", "C:x"] {
            assert!(world_name(name).is_err(), "{name}");
        }
    }

    /// Needs Via, so it only runs where that is installed.
    #[test]
    fn the_starter_world_can_be_built() {
        if !is_installed() {
            return;
        }
        let folder = std::env::temp_dir().join(format!("real_via_test_{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let source = folder.join("meadow.toml");
        std::fs::write(&source, STARTER).unwrap();
        let ready = build(&source, "meadow");
        std::fs::remove_dir_all(&folder).ok();
        let Ok(Ready::Built(_, made)) = ready else {
            panic!("{}", ready.err().unwrap_or_default());
        };
        assert!(made.things > 20, "{}", made.things);
        assert!(made.notes.is_empty(), "{:?}", made.notes);
        assert!(made
            .files
            .iter()
            .any(|file| file.name.ends_with("water.material.ron")));
    }
}
