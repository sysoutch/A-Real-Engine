//! Keeps a list of the shaders that a game needed, in the file `shaders.list` of its project. An
//! exported game brings it along and builds them while its menu is open, so that a level does
//! not wait for the graphics driver when it is played for the first time.
//!
//! Only games whose scripts bring shaders have one, such as those made with three.js. The
//! engine knows those of other games from their materials.

use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Mutex;

use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
use flate2::Compression;
use real_engine::prelude::*;
use real_scene::SaveStore;

use crate::pack::Files;

/// In the folder of the project.
pub const SHADER_LIST: &str = "shaders.list";

/// Seconds between two looks for something new.
const EVERY: f32 = 5.0;
/// Nothing that this engine writes is larger. A damaged file could be.
const LARGEST: u64 = 64 << 20;

#[derive(Resource)]
struct Follows {
    /// Read and checked on a thread, because the game does not wait for it. Until it is there,
    /// nothing is written.
    coming: Option<Mutex<Receiver<Checked>>>,
    file: PathBuf,
    written: u32,
    since: f32,
}

struct Checked {
    list: ShaderList,
    ahead: ShadersAhead,
}

/// The file of an exported game, for what the one that it brought does not have.
pub(crate) fn file_of_game(name: &str) -> Option<PathBuf> {
    let store = SaveStore::of_game(name)?;
    Some(store.folder()?.parent()?.join(SHADER_LIST))
}

/// Takes the list out of the files of a game.
pub(crate) fn take(files: &mut Files) -> Vec<u8> {
    let at = files.iter().position(|(name, _)| name == SHADER_LIST);
    at.map_or_else(Vec::new, |at| files.swap_remove(at).1)
}

/// Builds the shaders of the list `brought` and of that in `file` ahead, and writes everything
/// that the game needs besides into `file`.
pub fn follow(app: &mut App, brought: Vec<u8>, file: PathBuf) {
    app.insert_resource(UsedShaders::default());
    let (to, coming) = channel();
    let own = file.clone();
    let work = move || {
        let own = std::fs::read(own).ok().filter(|own| *own != brought);
        let mut list = ShaderList::default();
        for one in [Some(brought), own].into_iter().flatten() {
            // One from before an update has nothing to add.
            list.add(&read(&one).unwrap_or_default());
        }
        let ahead = list.check();
        to.send(Checked { list, ahead }).ok();
    };
    std::thread::Builder::new().spawn(work).ok();
    app.insert_resource(Follows {
        coming: Some(Mutex::new(coming)),
        file,
        written: 0,
        since: 0.0,
    });
    app.add_systems(Stage::Update, go_on);
}

fn go_on(
    mut commands: Commands,
    mut follows: ResMut<Follows>,
    mut used: ResMut<UsedShaders>,
    time: Res<Time>,
) {
    let answer = (follows.coming.as_mut()).and_then(|coming| coming.get_mut().ok());
    match answer.map(|coming| coming.try_recv()) {
        Some(Err(TryRecvError::Empty)) => return,
        Some(Ok(Checked { list, ahead })) => {
            let so_far = std::mem::replace(&mut used.list, list);
            match used.list.add(&so_far) {
                true => used.changes += 1,
                false => follows.written = used.changes,
            }
            commands.insert_resource(ahead);
        }
        // If the thread broke off, there is a new list.
        _ => {}
    }
    follows.coming = None;
    follows.since += time.delta;
    if follows.since < EVERY {
        return;
    }
    follows.since = 0.0;
    if used.changes == follows.written || used.list.is_empty() {
        return;
    }
    follows.written = used.changes;
    let (list, file) = (used.list.clone(), follows.file.clone());
    std::thread::Builder::new()
        .spawn(move || {
            if let Err(problem) = write(&list, &file) {
                log::warn!("{}: {problem}", file.display());
            }
        })
        .ok();
}

/// None if it is damaged or from another version of the format.
fn read(bytes: &[u8]) -> Option<ShaderList> {
    let mut text = Vec::new();
    let mut from = DeflateDecoder::new(bytes).take(LARGEST);
    from.read_to_end(&mut text).ok()?;
    serde_json::from_slice(&text).ok()
}

fn write(list: &ShaderList, file: &std::path::Path) -> std::io::Result<()> {
    let mut to = DeflateEncoder::new(Vec::new(), Compression::default());
    to.write_all(&serde_json::to_vec(list)?)?;
    let bytes = to.finish()?;
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    // Written next to it first, so a crash never leaves half a file.
    let temporary = file.with_extension("tmp");
    std::fs::write(&temporary, bytes)?;
    std::fs::rename(&temporary, file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn damaged_lists_are_left_out() {
        assert!(read(b"").is_none() && read(b"no list").is_none());
        let file = std::env::temp_dir().join(format!("real_shaders_{}.list", std::process::id()));
        write(&ShaderList::default(), &file).unwrap();
        let bytes = std::fs::read(&file).unwrap();
        std::fs::remove_file(&file).unwrap();
        assert!(read(&bytes).is_some_and(|list| list.is_empty()));
        assert!(read(&bytes[..bytes.len() / 2]).is_none());
    }
}
