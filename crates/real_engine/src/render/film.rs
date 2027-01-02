//! Films as files: the pictures go straight to ffmpeg, which packs them on other cores while
//! the next one is drawn. A file for each picture took longer than drawing it.

use super::Image;
use std::io::Write;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{sync_channel, SyncSender};
use std::thread::JoinHandle;

/// Pictures per second.
pub const FILM_RATE: u32 = 30;
/// So many pictures may wait for ffmpeg. More would only fill the memory.
const WAITING: usize = 8;

/// A film that grows picture by picture. Nothing in it is lost, so whatever it becomes in the
/// end is made from it. Needs the program ffmpeg.
pub struct Film {
    size: (u32, u32),
    pictures: Option<SyncSender<Vec<u8>>>,
    writer: Option<JoinHandle<std::io::Result<()>>>,
    ffmpeg: Child,
}

impl Film {
    /// Begins a film, as a rule with the ending `mkv`. Makes its folder too.
    pub fn new(path: &Path, size: (u32, u32)) -> Result<Self, String> {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
        }
        let mut ffmpeg = Command::new("ffmpeg")
            .args(["-y", "-v", "error", "-f", "rawvideo", "-pix_fmt", "rgba"])
            .args(["-s", &format!("{}x{}", size.0, size.1)])
            .args(["-r", &FILM_RATE.to_string(), "-i", "-"])
            .args(["-c:v", "libx264rgb", "-qp", "0", "-preset", "ultrafast"])
            .arg(path)
            .stdin(Stdio::piped())
            .spawn()
            .map_err(|error| format!("ffmpeg does not start: {error}"))?;
        let mut into = ffmpeg.stdin.take().ok_or("ffmpeg takes no pictures")?;
        let (pictures, waiting) = sync_channel::<Vec<u8>>(WAITING);
        let writer = std::thread::spawn(move || {
            for picture in waiting {
                into.write_all(&picture)?;
            }
            Ok(())
        });
        Ok(Self {
            size,
            pictures: Some(pictures),
            writer: Some(writer),
            ffmpeg,
        })
    }

    /// The next picture.
    pub fn add(&mut self, picture: Image) -> Result<(), String> {
        if (picture.width, picture.height) != self.size {
            return Err("all pictures of a film have the same size".into());
        }
        let pictures = self.pictures.as_ref().ok_or("the film is finished")?;
        pictures
            .send(picture.rgba)
            .map_err(|_| "ffmpeg stopped, see what it says above".into())
    }

    /// Waits until the file is complete.
    pub fn finish(mut self) -> Result<(), String> {
        self.pictures = None;
        if let Some(writer) = self.writer.take() {
            let written = writer.join().map_err(|_| "the film could not be written")?;
            written.map_err(|error| error.to_string())?;
        }
        let done = self.ffmpeg.wait().map_err(|error| error.to_string())?;
        match done.success() {
            true => Ok(()),
            false => Err("ffmpeg could not write the film".into()),
        }
    }
}
