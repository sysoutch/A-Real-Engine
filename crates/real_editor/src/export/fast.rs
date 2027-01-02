//! Fast JavaScript in exported games: the editor brings a second player, which
//! compiles scripts while they run. It is larger, so only games that need it
//! get it.

use std::path::{Path, PathBuf};

use real_runtime::{AssetKind, FastJavaScript, Project, JAVASCRIPT_END, TYPESCRIPT_END};

use crate::workspace::Workspace;

pub(super) const NO_FAST_PLAYER: &str =
    "JavaScript is slower than it could be, because the player that compiles it is missing. \
    An installed editor downloads it. Built from source, make it as docs/projects.md says under Fast JavaScript.";

/// What JavaScript there is in a project, TypeScript included.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct JavaScript {
    pub any: bool,
    /// Some of it uses three.js, which calculates a lot for each picture.
    pub three: bool,
}

impl JavaScript {
    pub fn of(project: &Project, assets: &[(AssetKind, String)]) -> Self {
        let ends = [JAVASCRIPT_END, TYPESCRIPT_END];
        let is_script = |name: &str| {
            let name = name.to_ascii_lowercase();
            ends.iter().any(|end| name.ends_with(end))
        };
        let mut scripts = assets
            .iter()
            .filter(|(kind, name)| *kind == AssetKind::Script && is_script(name))
            .peekable();
        Self {
            any: scripts.peek().is_some(),
            three: scripts.any(|(_, name)| {
                let code = std::fs::read(project.path(name)).unwrap_or_default();
                real_script::uses_three(&String::from_utf8_lossy(&code))
            }),
        }
    }

    /// Whether an exported game compiles it.
    pub fn is_fast(self, wish: FastJavaScript) -> bool {
        self.any
            && match wish {
                FastJavaScript::Auto => self.three,
                FastJavaScript::On => true,
                FastJavaScript::Off => false,
            }
    }

    /// What to keep in the settings after a choice. The usual one stays
    /// automatic, so it follows when the scripts change.
    pub fn wish(self, fast: bool) -> FastJavaScript {
        match fast {
            fast if fast == self.three => FastJavaScript::Auto,
            true => FastJavaScript::On,
            false => FastJavaScript::Off,
        }
    }
}

/// The player with fast JavaScript, which lies next to the usual one.
pub(super) fn beside(player: &Path) -> PathBuf {
    let end = player.extension().unwrap_or_default();
    player
        .with_file_name("real_player_fast")
        .with_extension(end)
}

/// Whether the game of a project gets that player.
pub(super) fn is_wanted(project: &Project) -> bool {
    let wish = project.settings.fast_javascript;
    wish != FastJavaScript::Off && JavaScript::of(project, &project.assets()).is_fast(wish)
}

impl Workspace {
    /// What JavaScript the project has. Read once, until scripts change.
    pub fn javascript(&mut self) -> JavaScript {
        *self
            .javascript
            .get_or_insert_with(|| JavaScript::of(&self.project, &self.assets))
    }

    /// Keeps whether exported games have fast JavaScript.
    pub fn set_fast_javascript(&mut self, fast: bool) {
        self.project.settings.fast_javascript = self.javascript().wish(fast);
        if let Err(error) = self.project.save() {
            log::error!("{error}");
        }
    }
}
