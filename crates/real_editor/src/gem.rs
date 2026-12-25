//! Written by website/tools/gem.mjs, which has the shape of the gem. Change it
//! there, then run `node website/tools/update.mjs`.

use super::logo::{Face, Seam};

pub(super) const FACES: [Face; 7] = [
    Face {
        points: &[
            [43.09, 16.52],
            [46.52, 8.45],
            [37.26, 3.83],
            [22.28, 6.14],
            [12.88, 13.64],
            [16.11, 20.69],
            [29.56, 21.97],
        ],
        saturation: 0.92,
        lightness: 0.76,
        turn: 1.0,
    },
    Face {
        points: &[
            [43.09, 16.52],
            [55.1, 29.81],
            [61.0, 15.89],
            [46.52, 8.45],
        ],
        saturation: 0.85,
        lightness: 0.5,
        turn: 7.0,
    },
    Face {
        points: &[
            [12.88, 13.64],
            [3.0, 24.84],
            [8.58, 36.99],
            [16.11, 20.69],
        ],
        saturation: 0.94,
        lightness: 0.85,
        turn: 0.0,
    },
    Face {
        points: &[
            [16.11, 20.69],
            [8.58, 36.99],
            [31.77, 39.19],
            [29.56, 21.97],
        ],
        saturation: 0.89,
        lightness: 0.67,
        turn: 2.0,
    },
    Face {
        points: &[
            [29.56, 21.97],
            [31.77, 39.19],
            [55.1, 29.81],
            [43.09, 16.52],
        ],
        saturation: 0.87,
        lightness: 0.59,
        turn: 4.0,
    },
    Face {
        points: &[
            [8.58, 36.99],
            [39.69, 60.17],
            [31.77, 39.19],
        ],
        saturation: 0.82,
        lightness: 0.41,
        turn: 9.0,
    },
    Face {
        points: &[
            [31.77, 39.19],
            [39.69, 60.17],
            [55.1, 29.81],
        ],
        saturation: 0.8,
        lightness: 0.32,
        turn: 12.0,
    },
];

pub(super) const SEAMS: [Seam; 10] = [
    Seam {
        ends: [[42.93, 16.89], [46.05, 9.55]],
        faces: [0, 1],
    },
    Seam {
        ends: [[13.38, 14.73], [16.28, 21.05]],
        faces: [0, 2],
    },
    Seam {
        ends: [[15.71, 20.65], [29.96, 22.01]],
        faces: [0, 3],
    },
    Seam {
        ends: [[29.19, 22.12], [43.46, 16.37]],
        faces: [0, 4],
    },
    Seam {
        ends: [[42.82, 16.22], [54.3, 28.92]],
        faces: [1, 4],
    },
    Seam {
        ends: [[9.08, 35.9], [16.28, 20.33]],
        faces: [2, 3],
    },
    Seam {
        ends: [[9.77, 37.1], [32.17, 39.23]],
        faces: [3, 5],
    },
    Seam {
        ends: [[31.82, 39.59], [29.51, 21.57]],
        faces: [3, 4],
    },
    Seam {
        ends: [[31.4, 39.34], [53.99, 30.26]],
        faces: [4, 6],
    },
    Seam {
        ends: [[39.27, 59.05], [31.63, 38.82]],
        faces: [5, 6],
    },
];

pub(super) const SMALL: [[&str; 2]; 4] = [
    ["  S###?* ", "  000011 "],
    ["?%##SSS? ", "22334441 "],
    [" ?*#***  ", " 353566  "],
    ["   +**   ", "   556   "],
];

pub(super) const LARGE: [[&str; 2]; 12] = [
    ["        OKKXNNNN0x       ", "        0000000000       "],
    ["     kNNNNNNNNNNNNkkxd   ", "     00000000000001111   "],
    ["   OMNNNNNNNNNNNNkkkkkkkd", "   2200000000000011111111"],
    [" kMMMMNNNNNNN000000kkkkk ", " 22222000000044444411111 "],
    ["KMMMMKKKKKKK00000000kkko ", "222223333333444444441111 "],
    [" MMMKKKKKKKK0000000000d  ", " 2223333333344444444441  "],
    ["  MKKKKKKKKK000000oooc   ", "  23333333334444446666   "],
    ["   oxxxxxxxK0oooooooc    ", "   555555553466666666    "],
    ["      dxxxxxxooooooc     ", "      55555556666666     "],
    ["        odxxxxooooc      ", "        55555566666      "],
    ["           oxxxooc       ", "           5555666       "],
    ["              doc        ", "              566        "],
];
