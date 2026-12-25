//! Hands over to the installer.
//!
//! The editor starts it and stays open until the installer says that it runs,
//! which may take a moment if Windows asks for permission first. Then the
//! editor closes. The installer waits for that, replaces the files and opens
//! the editor again, also if something went wrong. `installer/real-engine.iss`
//! has the other half.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

use real_mcp::{Door, Update};

use super::download::{checked, Problem, SPARE};
use super::release::{own_version, Release};
use super::system::{free_space, own_folder, quietly, For};

/// An installer that is being started.
pub struct Start(Receiver<Result<(), Problem>>);

impl Start {
    pub fn result(&self) -> Option<Result<(), Problem>> {
        self.0.try_recv().ok()
    }
}

/// The project of another window of this very editor, if there is one. Its
/// program could not be replaced.
fn other_window(folder: &Path) -> Option<Option<String>> {
    let other = Door::all().into_iter().find(|door| {
        let program = door.program.as_ref().map(Path::new);
        let beside = program.and_then(Path::parent);
        door.process != std::process::id()
            && beside.is_some_and(|beside| real_mcp::same_folder(beside, folder))
    })?;
    let name = |project: String| {
        let name = Path::new(&project).file_name()?.to_string_lossy();
        Some(name.into_owned())
    };
    Some(other.project.and_then(name))
}

/// Starts the installer and waits in the background until it runs.
pub fn start(setup: PathBuf, release: Release, whom: For) -> Start {
    let (sender, receiver) = channel();
    std::thread::spawn(move || sender.send(run(&setup, &release, whom)).ok());
    Start(receiver)
}

fn run(setup: &Path, release: &Release, whom: For) -> Result<(), Problem> {
    let other = |error: std::io::Error| Problem::Other(error.to_string());
    let folder = own_folder().ok_or(Problem::NotStarted)?;
    if let Some(project) = other_window(&folder) {
        return Err(Problem::OtherWindow(project));
    }
    if free_space(&folder).is_some_and(|free| free < SPARE) {
        return Err(Problem::NoRoom(SPARE));
    }
    let ready = setup.with_file_name("ready");
    std::fs::remove_file(&ready).ok();
    // Checked again right before it runs, and closed to others until it does.
    let unchanged = checked(setup, release)?;
    let option = |name: &str, path: &Path| format!("/{name}={}", path.display());
    let mut child = quietly(setup)
        .args(["/SILENT", "/SP-", "/SUPPRESSMSGBOXES", "/NORESTART"])
        .args(["/NOCANCEL", "/NOCLOSEAPPLICATIONS"])
        .arg(match whom {
            For::Me => "/CURRENTUSER",
            For::Everyone => "/ALLUSERS",
        })
        .arg(option("DIR", &folder))
        .arg(option("LOG", &log_file(setup)))
        .arg(option("UPDATE", &ready))
        .spawn()
        .map_err(other)?;
    drop(unchanged);
    // As long as it takes: Windows may be asking the user something.
    loop {
        if ready.exists() {
            std::fs::remove_file(&ready).ok();
            return Ok(());
        }
        if child.try_wait().map_err(other)?.is_some() {
            return Err(Problem::NotStarted);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn log_file(setup: &Path) -> PathBuf {
    setup.with_file_name("install.log")
}

/// Leaves a note for the editor that opens next, and for assistants that
/// wonder where the editor is.
pub fn leave_note(release: &Release, project: Option<&Path>) {
    let note = Update {
        from: own_version().into(),
        to: release.version.clone(),
        project: project.map(|folder| folder.display().to_string()),
        started: super::now(),
    };
    if let Err(problem) = note.write() {
        log::warn!("{problem}");
    }
}

/// Deletes programs that the installer had to set aside, because assistants
/// were still using them. Those that are still used stay until next time.
pub fn tidy() {
    let folder = own_folder();
    let entries = folder.and_then(|folder| std::fs::read_dir(folder).ok());
    for entry in entries.into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with("real_") && name.contains(".old") && name.ends_with(".exe") {
            std::fs::remove_file(entry.path()).ok();
        }
    }
}
