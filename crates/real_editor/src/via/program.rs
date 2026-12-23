//! The program Via: finding it, installing it, and building a world with it.
//!
//! The engine does not bring it along. It is installed only after a click, into
//! a folder of its own.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The version this import was made for.
pub const VERSION: &str = "1.0.0a2";
/// Names a folder with another installation of Via.
const FOLDER_VARIABLE: &str = "REAL_ENGINE_VIA";
/// Building a world takes seconds. Longer than this, something hangs.
const LONGEST_BUILD: Duration = Duration::from_secs(300);
const LONGEST_INSTALL: Duration = Duration::from_secs(900);

/// Where the editor installs Via.
pub fn own_folder() -> Option<PathBuf> {
    if let Some(folder) = std::env::var_os(FOLDER_VARIABLE) {
        return Some(folder.into());
    }
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("XDG_DATA_HOME"))
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/share")))?;
    Some(base.join("RealEngine").join("via"))
}

/// A program inside a Python environment.
fn inside(folder: &Path, name: &str) -> PathBuf {
    let programs = if cfg!(windows) { "Scripts" } else { "bin" };
    folder
        .join(programs)
        .join(format!("{name}{}", std::env::consts::EXE_SUFFIX))
}

/// The installed program: the editor's own, or one that is on the PATH.
pub fn find() -> Option<PathBuf> {
    let own = own_folder().map(|folder| inside(&folder, "via"));
    let name = format!("via{}", std::env::consts::EXE_SUFFIX);
    let others = std::env::var_os("PATH")
        .map(|path| std::env::split_paths(&path).collect::<Vec<_>>())
        .unwrap_or_default();
    own.into_iter()
        .chain(others.into_iter().map(|folder| folder.join(&name)))
        .find(|path| path.is_file())
}

/// What a program printed, and whether it ended well.
struct Ran {
    good: bool,
    text: String,
}

/// Runs a program without a window. Nobody can answer its questions, so they
/// all end at once.
fn run(command: &mut Command, longest: Duration) -> Result<Ran, String> {
    let name = command.get_program().to_string_lossy().into_owned();
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = command
        .spawn()
        .map_err(|error| format!("{name} could not be started: {error}"))?;
    // Read while it runs, or a program that prints much would wait forever.
    let read = |stream: Option<Box<dyn std::io::Read + Send>>| {
        std::thread::spawn(move || {
            let mut text = Vec::new();
            if let Some(mut stream) = stream {
                stream.read_to_end(&mut text).ok();
            }
            String::from_utf8_lossy(&text).into_owned()
        })
    };
    let out = read(child.stdout.take().map(|stream| Box::new(stream) as _));
    let problems = read(child.stderr.take().map(|stream| Box::new(stream) as _));
    let started = Instant::now();
    let status = loop {
        match child.try_wait().map_err(|error| error.to_string())? {
            Some(status) => break status,
            None if started.elapsed() > longest => {
                child.kill().ok();
                child.wait().ok();
                return Err(format!(
                    "{name} did not finish within {} seconds and was stopped.",
                    longest.as_secs()
                ));
            }
            None => std::thread::sleep(Duration::from_millis(30)),
        }
    };
    let text = [out, problems]
        .map(|reader| reader.join().unwrap_or_default())
        .join("\n");
    Ok(Ran {
        good: status.success(),
        text: text.trim().into(),
    })
}

/// The last lines of a long text, which say what went wrong.
fn end_of(text: &str) -> String {
    let lines: Vec<&str> = text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    lines[lines.len().saturating_sub(12)..].join("\n")
}

/// A Python that is new enough, and how to start it.
fn python() -> Option<Vec<&'static str>> {
    let ways: [&[&str]; 4] = [&["py", "-3"], &["python3"], &["python"], &["py"]];
    let test = "import sys; sys.exit(0 if sys.version_info >= (3, 11) else 1)";
    ways.into_iter()
        .find(|way| {
            let mut command = Command::new(way[0]);
            command.args(&way[1..]).args(["-c", test]);
            run(&mut command, Duration::from_secs(20)).is_ok_and(|ran| ran.good)
        })
        .map(<[&str]>::to_vec)
}

/// Downloads Via from PyPI into the editor's own folder. Takes a while.
pub fn install() -> Result<(), String> {
    let folder = own_folder().ok_or("There is no folder to install Via into.")?;
    let python = python().ok_or(
        "Via needs Python 3.11 or newer, which was not found. Install it from python.org and try again.",
    )?;
    let good = |ran: Ran| match ran.good {
        true => Ok(()),
        false => Err(end_of(&ran.text)),
    };
    let mut make = Command::new(python[0]);
    make.args(&python[1..]).args(["-m", "venv"]).arg(&folder);
    run(&mut make, LONGEST_INSTALL).and_then(good)?;
    let mut get = Command::new(inside(&folder, "python"));
    // Only finished packages, so that nothing is compiled or run on the way.
    get.args(["-m", "pip", "install", "--only-binary=:all:"])
        .arg("--disable-pip-version-check")
        .arg(format!("libvia=={VERSION}"));
    run(&mut get, LONGEST_INSTALL).and_then(good)?;
    match inside(&folder, "via").is_file() {
        true => Ok(()),
        false => Err("Via was installed, but its program is missing.".into()),
    }
}

/// Builds a world into a folder. Returns what Via has to say about it.
///
/// A world can bring programs of its own. Via skips those until the user has
/// read and trusted them with `via trust`, and the editor never does that.
pub fn build(world: &Path, to: &Path) -> Result<Vec<String>, String> {
    let via = find().ok_or("Via is not installed.")?;
    let mut command = Command::new(via);
    command.arg("build").arg(world).arg("--out").arg(to);
    let ran = run(&mut command, LONGEST_BUILD)?;
    match ran.good {
        true => Ok(remarks(&ran.text)),
        false => Err(end_of(&ran.text)),
    }
}

/// The warnings in what Via printed, without where they come from.
fn remarks(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| line.strip_prefix("warning["))
        .filter_map(|line| line.split_once("]: ").or_else(|| line.split_once("] ")))
        .map(|(_, what)| what.trim().to_string())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warnings_are_picked_out() {
        let text = "warning[protocol.untrusted_skipped] step.checks: skipped\n  --> world.toml:69:1\n0 errors, 1 warnings";
        assert_eq!(remarks(text), ["step.checks: skipped"]);
    }
}
