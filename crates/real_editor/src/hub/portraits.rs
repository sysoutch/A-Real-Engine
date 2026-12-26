//! A picture of the scene that was open last in each project. They are kept
//! in the user's settings folder, so they are never part of a project.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use egui::TextureHandle;
use image::RgbaImage;

use super::recent::settings_folder;

/// Twice as large as the list shows them, for screens with small pixels.
pub const SIZE: (u32, u32) = (384, 216);
const FOLDER: &str = "pictures";
const QUALITY: u8 = 88;

#[derive(Default)]
pub struct Portraits(HashMap<PathBuf, Option<Portrait>>);

struct Portrait {
    picture: RgbaImage,
    texture: Option<TextureHandle>,
}

impl From<RgbaImage> for Portrait {
    fn from(picture: RgbaImage) -> Self {
        Self {
            picture,
            texture: None,
        }
    }
}

/// The file for a project. Its name comes from the project's folder, and has
/// to stay the same in later versions.
fn file(project: &Path) -> Option<PathBuf> {
    let place = project.to_string_lossy();
    let mix = |hash: u64, byte: u8| (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01B3);
    let hash = place.bytes().fold(0xCBF2_9CE4_8422_2325, mix);
    Some(
        settings_folder()?
            .join(FOLDER)
            .join(format!("{hash:016x}.jpg")),
    )
}

fn write(file: &Path, picture: &RgbaImage) -> Result<(), String> {
    let mut bytes = Vec::new();
    let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, QUALITY);
    let colors = image::DynamicImage::from(picture.clone()).into_rgb8();
    colors
        .write_with_encoder(encoder)
        .map_err(|error| error.to_string())?;
    let folder = file.parent().unwrap_or(Path::new(""));
    std::fs::create_dir_all(folder)
        .and_then(|()| std::fs::write(file, bytes))
        .map_err(|error| error.to_string())
}

impl Portraits {
    /// Takes over a new picture. With `quiet`, nothing is written.
    pub fn keep(&mut self, project: &Path, picture: RgbaImage, quiet: bool) {
        if let (false, Some(file)) = (quiet, file(project)) {
            if let Err(error) = write(&file, &picture) {
                log::warn!("could not keep the project's picture: {error}");
            }
        }
        self.0.insert(project.into(), Some(picture.into()));
    }

    /// The project is not in the list any more.
    pub fn forget(&mut self, project: &Path, quiet: bool) {
        self.0.remove(project);
        if let (false, Some(file)) = (quiet, file(project)) {
            std::fs::remove_file(file).ok();
        }
    }

    /// The picture itself, if the project has one.
    pub fn picture(&mut self, project: &Path, quiet: bool) -> Option<&RgbaImage> {
        let known = self.0.entry(project.into()).or_insert_with(|| {
            let bytes = std::fs::read(file(project).filter(|_| !quiet)?).ok()?;
            let picture = image::load_from_memory(&bytes).ok()?.to_rgba8();
            Some(picture.into())
        });
        known.as_ref().map(|known| &known.picture)
    }

    pub fn of(
        &mut self,
        context: &egui::Context,
        project: &Path,
        quiet: bool,
    ) -> Option<egui::TextureId> {
        self.picture(project, quiet)?;
        let Portrait { picture, texture } = self.0.get_mut(project)?.as_mut()?;
        let texture = texture.get_or_insert_with(|| {
            let size = [picture.width() as usize, picture.height() as usize];
            let picture = egui::ColorImage::from_rgba_unmultiplied(size, picture);
            let name = format!("project {}", project.display());
            context.load_texture(name, picture, egui::TextureOptions::LINEAR)
        });
        Some(texture.id())
    }
}
