//! Which graphics library draws the game, such as Vulkan or DirectX 12. It can only change
//! when the program starts, so a choice is kept for the next start.

use bevy_ecs::prelude::Resource;

/// What a game can offer in its settings. In the editor there is nothing to choose, because
/// the game shares the editor's window there.
#[derive(Resource, Debug, Clone, Default)]
pub struct GraphicsChoice {
    /// The one that draws now, such as `vulkan`. Empty until there is a window.
    pub running: &'static str,
    /// Those that one can ask for here. Empty where there is no choice.
    pub offered: &'static [&'static str],
    /// The one that was asked for. It counts from the next start on.
    pub wanted: &'static str,
    /// Somebody chose another one since the last picture.
    changed: bool,
    /// Ends the program and starts it again.
    pub restart: bool,
}

/// The engine picks what works best.
pub const AUTO: &str = "auto";

#[cfg(not(target_arch = "wasm32"))]
pub(crate) const OFFERED: &[&str] = &[AUTO, "vulkan", "directx", "opengl"];
/// Browsers without WebGPU take WebGL whatever is asked for.
#[cfg(target_arch = "wasm32")]
pub(crate) const OFFERED: &[&str] = &["webgpu", "webgl"];

pub(crate) fn name_of(backend: wgpu::Backend) -> &'static str {
    match backend {
        wgpu::Backend::Vulkan => "vulkan",
        wgpu::Backend::Dx12 => "directx",
        wgpu::Backend::Metal => "metal",
        wgpu::Backend::Gl if cfg!(target_arch = "wasm32") => "webgl",
        wgpu::Backend::Gl => "opengl",
        wgpu::Backend::BrowserWebGpu => "webgpu",
        wgpu::Backend::Noop => "",
    }
}

impl GraphicsChoice {
    /// Asks for one from the next start on.
    pub fn want(&mut self, name: &str) -> Result<(), String> {
        if self.offered.is_empty() {
            // The same script runs in the editor and where there is no choice.
            return Ok(());
        }
        let found = self.offered.iter().find(|one| **one == name);
        let wanted = found
            .ok_or_else(|| format!("`{name}` cannot draw here. Use {}", self.offered.join(", ")))?;
        self.changed |= *wanted != self.wanted;
        self.wanted = wanted;
        Ok(())
    }

    /// Called when the window has its graphics.
    pub(crate) fn opened(&mut self, backend: wgpu::Backend) {
        self.running = name_of(backend);
        if self.offered.is_empty() {
            (self.offered, self.wanted) = kept();
        }
    }

    /// Called after each picture: keeps a new choice.
    pub(crate) fn keep(&mut self) {
        if std::mem::take(&mut self.changed) {
            keep(self.wanted);
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn kept() -> (&'static [&'static str], &'static str) {
    crate::starting::wanted().map_or((&[], AUTO), |wanted| (OFFERED, wanted))
}

#[cfg(not(target_arch = "wasm32"))]
fn keep(wanted: &str) {
    crate::starting::want(wanted);
}

/// The page reads it before the game starts, and hides WebGPU from it.
#[cfg(target_arch = "wasm32")]
const KEPT: &str = "a-real-engine.graphics";

#[cfg(target_arch = "wasm32")]
fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

#[cfg(target_arch = "wasm32")]
fn kept() -> (&'static [&'static str], &'static str) {
    let kept = storage().and_then(|storage| storage.get_item(KEPT).ok()?);
    let wanted = OFFERED.iter().find(|one| Some(**one) == kept.as_deref());
    (OFFERED, wanted.unwrap_or(&OFFERED[0]))
}

#[cfg(target_arch = "wasm32")]
fn keep(wanted: &str) {
    if let Some(storage) = storage() {
        // A private window may refuse. Then it lasts for this visit.
        let _ = storage.set_item(KEPT, wanted);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_offered_can_be_chosen() {
        let mut choice = GraphicsChoice::default();
        // In the editor it says nothing and does nothing.
        assert_eq!(choice.want("directx"), Ok(()));
        assert_eq!(choice.wanted, "");
        (choice.offered, choice.wanted) = (OFFERED, AUTO);
        assert!(choice.want("glide").unwrap_err().contains("vulkan"));
        choice.want(AUTO).unwrap();
        assert!(!choice.changed, "it was that already");
        choice.want("directx").unwrap();
        assert!(choice.changed);
        assert_eq!(choice.wanted, "directx");
    }
}
