//! Jump and run: platforms in a row, coins above them.

use crate::templates::build::{Build, Button, Plan, Rig, FOUR_WAY, TWO_WAY};
use crate::templates::looks::Look;
use crate::templates::options::{Angle, Camera};

const THICKNESS: f32 = 0.5;
/// Middle, height of the top, and width.
const PLATFORMS: [(f32, f32, f32); 3] = [(6.0, 1.6, 3.0), (11.5, 3.0, 3.0), (17.0, 2.2, 4.0)];
/// Middle and width of the two stretches of ground, with a gap between them.
const GROUND: [(f32, f32); 2] = [(1.0, 18.0), (26.0, 10.0)];
const COIN_ABOVE: f32 = 1.2;
/// A lower jump than in 3D, because a 2D player is smaller on the screen.
const JUMP_2D: f32 = 9.0;

pub fn build(build: &mut Build) {
    build.lay_out(Plan::Side);
    for (middle, width) in GROUND {
        build.solid("Ground", Look::Ground, [middle, -0.5], [width, 1.0], 0.0);
        build.verge(middle - width * 0.5, middle + width * 0.5);
    }
    build.hills();
    for (middle, top, width) in PLATFORMS {
        let at = [middle, top - THICKNESS * 0.5];
        build.solid("Platform", Look::Stone, at, [width, THICKNESS], 0.0);
        build.pickup("Coin", Look::Gold, [middle, top + COIN_ABOVE]);
    }
    build.pickup("Coin", Look::Gold, [28.0, COIN_ABOVE]);

    let player = build.player([-4.0, 0.0]);
    if build.flat() {
        build
            .scene
            .get(player)
            .set_value("run", "jump", JUMP_2D.into());
    }
    build.camera(Rig::Walker, player);

    let recipe = build.recipe;
    let sideways = build.flat()
        || (recipe.camera == Some(Camera::ThirdPerson) && recipe.angle == Some(Angle::Side));
    let mut buttons: Vec<Button> = match sideways {
        true => TWO_WAY.into(),
        false => FOUR_WAY.into(),
    };
    buttons.push(Button::Jump);
    build.help(
        "Move",
        if sideways {
            "A and D, or arrows"
        } else {
            "WASD or arrows"
        },
    );
    build.help("Jump", "Space");
    build.status("Coins", "Coins left: 4", Some(("counter", &[])));
    build.touch(&buttons);
}
