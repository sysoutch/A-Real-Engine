//! Every ready-made part of interfaces, in every state and theme. Open
//! `games/interface_parts` in the editor to see how it is made.
//!
//! `--tour <folder> <size> <fingers>` saves pictures of all of it, such as
//! `--tour shots 390x844 fingers`.

use real_demos::{interface_parts, launch};

fn main() {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let arguments: Vec<String> = std::env::args().collect();
        let argument = |index: usize| arguments.get(index).map(String::as_str);
        if argument(1) == Some("--tour") {
            let size = argument(3).and_then(|size| size.split_once('x'));
            let size = size.and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?)));
            let fingers = argument(4) == Some("fingers");
            let folder = argument(2).unwrap_or("shots");
            return interface_parts::tour::pictures(folder, size.unwrap_or((1280, 720)), fingers);
        }
    }
    launch(
        "A Real Engine: Interface parts",
        interface_parts::game,
        |_, _| {},
        &[(0.5, "interface-parts")],
    );
}
