//! Makes cars and sailing ships from a few settings. Drag to look around, and
//! turn the wheel to come closer.

use real_demos::{launch, vehicle_maker};

fn main() {
    launch(
        "A Real Engine: vehicle maker",
        vehicle_maker::game,
        vehicle_maker::bot,
        &vehicle_maker::PICTURES,
    );
}
