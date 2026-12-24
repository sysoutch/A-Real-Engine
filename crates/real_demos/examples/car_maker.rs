//! Makes cars from a few settings. Drag to look around, and turn the wheel to
//! come closer.

use real_demos::{launch, makers};

fn main() {
    launch(
        "A Real Engine: car maker",
        makers::cars,
        makers::car_bot,
        &makers::CAR_PICTURES,
    );
}
