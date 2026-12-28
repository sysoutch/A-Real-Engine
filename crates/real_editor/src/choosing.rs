//! Files and folders that the user chooses in a window of the system.
//!
//! The editor goes on drawing meanwhile. If it stood still until the user has
//! chosen, some systems would say that it does not respond, and offer to end it.

use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::mpsc::{channel, Receiver, TryRecvError};

use egui::Context;
use rfd::{AsyncFileDialog, FileHandle};

use crate::icons;
use crate::theme::*;
use crate::widgets;

/// What can be chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    File,
    Files,
    Folder,
}

/// One window of the system at a time, and what its answer is for.
pub struct Chooser<W> {
    open: Option<(W, Receiver<Vec<PathBuf>>)>,
}

impl<W> Default for Chooser<W> {
    fn default() -> Self {
        Self { open: None }
    }
}

fn paths(chosen: impl IntoIterator<Item = FileHandle>) -> Vec<PathBuf> {
    let paths = chosen.into_iter().map(|file| file.path().to_path_buf());
    paths.collect()
}

impl<W> Chooser<W> {
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// Opens the window. [`Chooser::answer`] gives what was chosen in it.
    pub fn ask(&mut self, wish: W, kind: What, window: AsyncFileDialog) {
        if self.is_open() {
            return;
        }
        // Begun here and only waited for elsewhere, because macOS opens
        // windows on the main thread only.
        let chosen: Pin<Box<dyn Future<Output = Vec<PathBuf>> + Send>> = match kind {
            What::File => {
                let chosen = window.pick_file();
                Box::pin(async { paths(chosen.await) })
            }
            What::Files => {
                let chosen = window.pick_files();
                Box::pin(async { paths(chosen.await.unwrap_or_default()) })
            }
            What::Folder => {
                let chosen = window.pick_folder();
                Box::pin(async { paths(chosen.await) })
            }
        };
        let (sender, receiver) = channel();
        std::thread::spawn(move || sender.send(pollster::block_on(chosen)).ok());
        self.open = Some((wish, receiver));
    }

    /// As if the user had chosen this.
    #[cfg(test)]
    pub fn choose(&mut self, wish: W, chosen: Vec<PathBuf>) {
        let (sender, receiver) = channel();
        sender.send(chosen).ok();
        self.open = Some((wish, receiver));
    }

    /// What was chosen, once. Nothing if the user closed the window.
    pub fn answer(&mut self) -> Option<(W, Vec<PathBuf>)> {
        let (_, receiver) = self.open.as_ref()?;
        let chosen = match receiver.try_recv() {
            Ok(chosen) => chosen,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Vec::new(),
        };
        let (wish, _) = self.open.take()?;
        (!chosen.is_empty()).then_some((wish, chosen))
    }

    /// Covers the editor while the window is open, which can be behind it.
    pub fn cover(&mut self, context: &Context) {
        if !self.is_open() {
            return;
        }
        let stays = cover(context, |ui| {
            widgets::title(ui, icons::FOLDER_OPEN, AMBER, "Choose in the other window");
            ui.label("The editor goes on as soon as you have chosen there.");
            ui.add_space(14.0);
            !widgets::secondary(ui, "", "Cancel").clicked()
        });
        if !stays {
            self.open = None;
        }
    }
}

/// A window in front of everything, also of other questions.
pub fn cover<R>(context: &Context, contents: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let frame = egui::Frame::popup(&context.global_style()).inner_margin(20);
    let modal = egui::Modal::new(egui::Id::unique("cover")).frame(frame);
    let shown = modal.show(context, |ui| {
        ui.set_width(360.0);
        contents(ui)
    });
    shown.inner
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_comes_once_and_a_closed_window_gives_none() {
        let mut chooser = Chooser::default();
        let (sender, receiver) = channel();
        chooser.open = Some(("import", receiver));
        assert!(chooser.answer().is_none());
        assert!(chooser.is_open());
        sender.send(vec!["a.png".into()]).unwrap();
        assert_eq!(chooser.answer(), Some(("import", vec!["a.png".into()])));
        assert!(!chooser.is_open());

        // Closed without choosing, or the window never came.
        for answer in [Some(Vec::new()), None] {
            let (sender, receiver) = channel();
            chooser.open = Some(("import", receiver));
            if let Some(answer) = answer {
                sender.send(answer).unwrap();
            }
            drop(sender);
            assert!(chooser.answer().is_none());
            assert!(!chooser.is_open());
        }
    }
}
