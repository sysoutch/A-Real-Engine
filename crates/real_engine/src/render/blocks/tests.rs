use super::*;

/// A slope in all colors with some grain, and an edge in what is see-through.
fn picture(clear: bool) -> Vec<u8> {
    let pixel = |index: u32| {
        let (x, y) = (index % 32, index / 32);
        let grain = (x * 7 + y * 13) % 5;
        let alpha = if clear && x + y / 2 > 21 { 0 } else { 255 };
        [
            40 + x * 4 + grain,
            60 + y * 5,
            200 - x * 3 - y + grain,
            alpha,
        ]
        .map(|c| c as u8)
    };
    (0..32 * 32).flat_map(pixel).collect()
}

fn packed(kind: Kind, rgba: &[u8]) -> (Vec<u8>, f64) {
    let (mut bytes, mut loss) = (Vec::new(), Loss::default());
    pack(kind, rgba, (32, 32), 0..8, &mut bytes, &mut loss);
    assert_eq!(bytes.len(), 64 * kind.bytes());
    (bytes, loss.mean())
}

#[test]
fn blocks_stay_close_to_the_image() {
    let (solid, clear) = (picture(false), picture(true));
    for (kind, most) in [
        (Kind::Bc7, 3.5),
        (Kind::Astc, 3.5),
        (Kind::Etc2, 3.5),
        (Kind::Bc5, 1.0),
        (Kind::Eac, 1.0),
    ] {
        let loss = packed(kind, &solid).1;
        assert!(loss < most, "{kind:?} is off by {loss}");
    }
    for kind in [Kind::Bc7, Kind::Astc, Kind::Etc2Clear] {
        let loss = packed(kind, &clear).1;
        assert!(loss < 6.0, "{kind:?} is off by {loss}");
    }
}

/// How the blocks are written was compared with what others read out of them:
/// Pillow for BC, and SwiftShader in Chrome for ASTC, ETC2 and EAC. This only
/// notices when it changes. Compare again before writing other numbers here.
#[test]
fn blocks_are_written_as_other_programs_read_them() {
    let clear = picture(true);
    let sums = [
        Kind::Bc7,
        Kind::Bc5,
        Kind::Astc,
        Kind::Etc2,
        Kind::Etc2Clear,
        Kind::Eac,
    ]
    .map(|kind| {
        let (bytes, _) = packed(kind, &clear);
        bytes.iter().fold(0xCBF2_9CE4_8422_2325u64, |sum, byte| {
            (sum ^ *byte as u64).wrapping_mul(0x100_0000_01B3)
        })
    });
    let known = [
        0x3f97_a560_de0a_0ffb,
        0x840a_2f72_a43e_ef05,
        0xf3db_35b8_4514_df91,
        0x3c9e_670b_d77d_e33d,
        0x7893_44e4_2422_6e69,
        0xbe37_6050_b21f_622a,
    ];
    assert_eq!(sums, known, "{sums:#x?}");
}

#[test]
fn images_end_with_their_last_pixels() {
    // Smaller than a block, as the last levels are.
    let mut bytes = Vec::new();
    let mut loss = Loss::default();
    pack(
        Kind::Bc7,
        &[9, 90, 200, 255],
        (1, 1),
        0..1,
        &mut bytes,
        &mut loss,
    );
    assert_eq!(bytes.len(), 16);
    assert!(loss.mean() < 1.0);
}
