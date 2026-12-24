//! Makes sailing ships from a few settings. Drag to look around, and turn the wheel to
//! come closer.

use real_demos::{launch, makers};

fn main() {
    launch(
        "A Real Engine: ship maker",
        makers::ships,
        makers::ship_bot,
        &makers::SHIP_PICTURES,
    );
}
