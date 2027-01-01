//! The names that every shader of three.js can use, and what they are in
//! `real_engine/src/render/shaders/own/program.wgsl`.

use super::{vector, Stage, Type, BOOL, FLOAT};

pub(super) struct Known {
    pub code: &'static str,
    pub kind: Type,
    /// It counts even where the page declares the name itself, because it
    /// comes from three.js there too.
    pub always: bool,
    /// In the part for pixels, it needs the place of the object.
    pub of_model: bool,
}

pub(super) fn known(stage: Stage, name: &str) -> Option<Known> {
    let made = |code, kind| Known {
        code,
        kind,
        always: true,
        of_model: false,
    };
    let of_model = |code, kind| Known {
        of_model: stage == Stage::Pixel,
        ..made(code, kind)
    };
    let usual = |code, kind| Known {
        always: false,
        ..made(code, kind)
    };
    Some(match (name, stage) {
        ("viewMatrix", _) => made("page_view", Type::Matrix(4)),
        ("projectionMatrix", _) => made("page_projection", Type::Matrix(4)),
        ("cameraPosition", _) => made("globals.camera.xyz", vector(3)),
        ("isOrthographic", _) => made("page_is_flat()", BOOL),
        ("modelMatrix", _) => of_model("page_model", Type::Matrix(4)),
        ("modelViewMatrix", _) => of_model("(page_view * page_model)", Type::Matrix(4)),
        ("normalMatrix", _) => of_model("page_normal_matrix()", Type::Matrix(3)),
        ("position", Stage::Corner) => made("page_position", vector(3)),
        ("normal", Stage::Corner) => made("page_normal", vector(3)),
        ("uv", Stage::Corner) => made("page_uv", vector(2)),
        ("color", Stage::Corner) => made("page_color", vector(3)),
        ("instanceMatrix", Stage::Corner) => made("page_instance", Type::Matrix(4)),
        ("instanceColor", Stage::Corner) => made("page_tint.rgb", vector(3)),
        ("gl_Position", Stage::Corner) => made("page_clip", vector(4)),
        // Points are drawn as something else.
        ("gl_PointSize", Stage::Corner) => made("page_point", FLOAT),
        ("gl_FragColor" | "pc_fragColor", Stage::Pixel) => made("page_pixel", vector(4)),
        ("gl_FragCoord", Stage::Pixel) => made("page_place()", vector(4)),
        ("gl_FrontFacing", Stage::Pixel) => made("page_front", BOOL),
        ("vNormal", Stage::Pixel) => usual("page_view_normal()", vector(3)),
        ("vViewPosition" | "vClipPosition", Stage::Pixel) => {
            usual("page_view_position()", vector(3))
        }
        ("vColor", Stage::Pixel) => usual("page_in.color.rgb", vector(3)),
        _ if stage == Stage::Pixel && is_place_on_image(name) => usual("page_map_uv()", vector(2)),
        _ => return None,
    })
}

/// All images of a material are at the same place here, see `page_map_uv` in the
/// module above.
fn is_place_on_image(name: &str) -> bool {
    matches!(
        name,
        "vUv"
            | "vMapUv"
            | "vNormalMapUv"
            | "vEmissiveMapUv"
            | "vRoughnessMapUv"
            | "vMetalnessMapUv"
            | "vAoMapUv"
            | "vAlphaMapUv"
    )
}

/// What the programs in `three/chunks.js` ask the engine for.
pub(super) fn engine(name: &str) -> Option<(&'static str, Vec<Type>, Type)> {
    const V2: Type = vector(2);
    const V3: Type = vector(3);
    const V4: Type = vector(4);
    Some(match name {
        "engineMap" => ("page_map", vec![], V4),
        "engineSurface" => ("page_surface", vec![V2], V4),
        "engineGlow" => ("page_glow", vec![V2], V4),
        "engineBump" => ("page_bump", vec![V2], V3),
        "engineBend" => ("page_bend", vec![V3, V2, V3], V3),
        "engineLight" => ("page_light", vec![V3, V3, V4, FLOAT, FLOAT, V3], V3),
        "engineFinish" => ("page_finish", vec![V3], V3),
        "engineFilm" => ("page_film", vec![V3], V3),
        "engineScreen" => ("page_screen", vec![V3], V3),
        "engineIsCut" => ("page_is_cut", vec![], BOOL),
        "enginePlace" => ("page_put", vec![V3], Type::Void),
        _ => return None,
    })
}
