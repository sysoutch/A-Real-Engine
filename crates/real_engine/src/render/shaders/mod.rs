//! The shaders, one file for each job. They are joined into whole programs here, so
//! every file can use what is in the others, in any order.

use std::borrow::Cow;

mod needed;

pub use needed::needed_by;

/// What every program begins with: the engine's surfaces and passes.
macro_rules! base {
    () => {
        concat!(
            include_str!("frame.wgsl"),
            include_str!("helpers.wgsl"),
            include_str!("sky.wgsl"),
            include_str!("fog.wgsl"),
            include_str!("lamps.wgsl"),
            include_str!("shadows.wgsl"),
            include_str!("reflections.wgsl"),
            include_str!("lighting.wgsl"),
            include_str!("depth.wgsl"),
            include_str!("surfaces/lines.wgsl"),
            include_str!("surfaces/lit.wgsl"),
            include_str!("surfaces/fur.wgsl"),
            include_str!("surfaces/views.wgsl"),
            include_str!("surfaces/toon.wgsl"),
            include_str!("surfaces/water.wgsl"),
            include_str!("surfaces/snow_ice.wgsl"),
            include_str!("surfaces/ground_look.wgsl"),
            include_str!("surfaces/ground_relief.wgsl"),
            include_str!("surfaces/ground.wgsl"),
            include_str!("surfaces/simple.wgsl"),
            include_str!("surfaces/grass.wgsl"),
            include_str!("surfaces/sprites.wgsl"),
            include_str!("surfaces/tiles.wgsl"),
            include_str!("screen/ambient_occlusion.wgsl"),
            include_str!("screen/soft_edges.wgsl"),
            include_str!("screen/bloom.wgsl"),
            include_str!("screen/volumetric_light.wgsl"),
            include_str!("screen/auto_exposure.wgsl"),
            include_str!("screen/depth_of_field.wgsl"),
            include_str!("screen/letters.wgsl"),
            include_str!("screen/finish.wgsl"),
        )
    };
}

const BASE: &str = base!();
/// All of the engine's own programs.
pub const ENGINE: &str = concat!(
    base!(),
    include_str!("surfaces/terrain.wgsl"),
    include_str!("surfaces/melt.wgsl"),
);
/// Interfaces, on top of the finished picture. A program of its own.
pub const OVERLAY: &str = include_str!("overlay.wgsl");

/// These surround a shader file of a project.
pub const SURFACE: &str = include_str!("own/surface.wgsl");
pub const SURFACE_PICTURE: &str = include_str!("own/surface_picture.wgsl");
pub const SURFACE_DEPTH: &str = include_str!("own/surface_depth.wgsl");
/// These surround a whole program that a script brings.
pub const PROGRAM: &str = include_str!("own/program.wgsl");
pub const PROGRAM_PICTURE: &str = include_str!("own/program_picture.wgsl");
pub const PROGRAM_DEPTH: &str = include_str!("own/program_depth.wgsl");

/// All of the engine's own programs. WebGL never shows the relief of the ground, and
/// phones refuse programs that are too long.
pub fn engine(for_webgl: bool) -> Cow<'static, str> {
    match for_webgl {
        true => without_relief(ENGINE).into(),
        false => ENGINE.into(),
    }
}

/// The shader without the parts between `relief{` and `}relief`.
fn without_relief(shader: &str) -> String {
    let mut inside = false;
    let mut kept = String::with_capacity(shader.len());
    for line in shader.lines() {
        inside |= line.trim_start().starts_with("// relief{");
        if !inside {
            kept += line;
        }
        // Empty lines keep the numbers in messages right.
        kept.push('\n');
        inside &= !line.trim_start().starts_with("// }relief");
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file that nobody joins would be forgotten without a word.
    #[test]
    fn no_shader_file_is_left_out() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/render/shaders");
        let joined = [
            ENGINE,
            OVERLAY,
            SURFACE,
            SURFACE_PICTURE,
            SURFACE_DEPTH,
            PROGRAM,
            PROGRAM_PICTURE,
            PROGRAM_DEPTH,
        ]
        .concat()
        .replace("\r\n", "\n");
        for part in ["", "surfaces", "screen", "own"] {
            for file in std::fs::read_dir(folder.join(part)).unwrap() {
                let path = file.unwrap().path();
                if path.extension().is_some_and(|end| end == "wgsl") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    assert!(joined.contains(&text.replace("\r\n", "\n")), "{path:?}");
                }
            }
        }
    }

    #[test]
    fn the_shader_for_browsers_carries_no_relief() {
        let short = without_relief(BASE);
        assert_eq!(BASE.lines().count(), short.lines().count());
        for (call, there) in [
            ("top = relief_top(", false),
            ("hit = ground_hit(", false),
            ("fn fs_ground(", true),
        ] {
            assert!(BASE.contains(call));
            assert_eq!(short.contains(call), there, "{call}");
        }
    }

    /// It cannot say how many sizes an image has, and the game stays black.
    #[test]
    fn webgl_is_not_asked_for_what_it_lacks() {
        assert!(!BASE.contains("textureNumLevels"));
    }
}
