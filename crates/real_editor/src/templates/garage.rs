//! Where players choose their car. `garage.lua` does the rest.

use super::build::Build;
use super::figure::CAR_SCALE_2D;
use super::scene::{color, Object};

/// Name and icon. The names are those in `garage.lua`.
const KINDS: [(&str, &str); 6] = [
    ("Kart", "steering-wheel"),
    ("Small", "car-simple"),
    ("Sports", "car-profile"),
    ("Off-road", "jeep"),
    ("Pickup", "truck"),
    ("Van", "van"),
];
/// The same colors as in `garage.lua`.
const COLORS: [[u8; 3]; 8] = [
    [208, 42, 30],
    [240, 122, 24],
    [244, 194, 28],
    [74, 148, 66],
    [25, 163, 163],
    [36, 83, 180],
    [232, 112, 156],
    [36, 40, 46],
];
const STATS: [&str; 3] = ["Speed", "Acceleration", "Turning"];

impl Build<'_> {
    pub fn garage(&mut self) {
        let flat = self.flat();
        let root = Object::interface("Garage", "(fill: (1, 1))");
        let root = match flat {
            true => root.script(
                "garage",
                &[("two_d", true.into()), ("size", CAR_SCALE_2D.into())],
            ),
            false => root.script("garage", &[]),
        };
        let root = self.scene.add(root);
        let choice = Object::interface("Choice", "(fill: (1, 1))").inside(root);
        let choice = self.scene.add(choice);
        let title = Object::interface("Title", "(anchor: Top, position: (0, 28))")
            .part(
                "UiText",
                "(text: \"Choose your car\", size: 46, outline: 2)",
            )
            .inside(choice);
        self.scene.add(title);

        let list = "(direction: Down, gap: 14)";
        let panel = "(anchor: Bottom, position: (0, -24), padding: (18, 18))";
        let panel = Object::interface("Cars", panel)
            .part("UiStyle", "(look: Window)")
            .part("UiList", list)
            .inside(choice);
        let panel = self.scene.add(panel);
        let row = "(direction: Right, gap: 10, wrap: true)";
        let kinds = Object::interface("Kinds", "(size: (1152, 0))")
            .part("UiList", row)
            .inside(panel);
        let kinds = self.scene.add(kinds);
        for (name, icon) in KINDS {
            let button = Object::interface(name, "(size: (183, 76))")
                .part("UiStyle", "(look: Secondary)")
                .part("UiToggle", "(one_of_many: true)")
                .part("UiText", format!("(text: {name:?}, size: 25)"))
                .part(
                    "UiIcon",
                    format!("(name: {icon:?}, filled: true, size: 34)"),
                )
                .inside(kinds);
            self.scene.add(button);
        }

        let rest = Object::interface("Rest", "(size: (1152, 0))")
            .part("UiList", "(direction: Right, gap: 24, wrap: true)")
            .inside(panel);
        let rest = self.scene.add(rest);
        let colors = Object::interface("Colors", "()")
            .part("UiList", "(direction: Right, gap: 10)")
            .inside(rest);
        let colors = self.scene.add(colors);
        for (index, tone) in COLORS.into_iter().enumerate() {
            let tone = tone.map(|part| part as f32 / 255.0);
            let swatch = Object::interface(&format!("Color {}", index + 1), "(size: (56, 56))")
                .part("UiButton", "()")
                .part("UiToggle", "(one_of_many: true)")
                .part(
                    "UiPanel",
                    format!(
                        "(color: {}, corner: 14, border: 2, border_color: (1, 1, 1, 0.3))",
                        color(tone)
                    ),
                )
                .part("UiIcon", "(name: \"\", size: 32, outline: 2)")
                .inside(colors);
            self.scene.add(swatch);
        }
        let stats = Object::interface("Stats", "()")
            .part("UiList", "(direction: Right, gap: 18)")
            .inside(rest);
        let stats = self.scene.add(stats);
        for name in STATS {
            let stat = Object::interface(&format!("{name} of the car"), "(size: (124, 56))");
            let stat = self.scene.add(stat.inside(stats));
            let label = Object::interface("Label", "(anchor: TopLeft, position: (0, 2))")
                .part("UiStyle", "(look: Note)")
                .part("UiText", format!("(text: {name:?}, size: 20)"))
                .inside(stat);
            self.scene.add(label);
            let bar = Object::interface(
                &format!("{name} bar"),
                "(anchor: BottomLeft, position: (0, -8), size: (124, 12))",
            )
            .part("UiStyle", "(look: Bar)")
            .part("UiBar", "()")
            .inside(stat);
            self.scene.add(bar);
        }
        let drive = Object::interface("Drive", "(size: (176, 62))")
            .part("UiStyle", "(look: Primary)")
            .part("UiButton", "()")
            .part("UiText", "(text: \"Drive\", size: 28)")
            .part(
                "UiIcon",
                "(name: \"flag-checkered\", filled: true, size: 32)",
            )
            .inside(rest);
        self.scene.add(drive);

        let again = "(anchor: TopRight, position: (-28, 72), padding: (16, 12), visible: false)";
        let again = Object::interface("Change car", again)
            .part("UiStyle", "(look: Secondary)")
            .part("UiButton", "(keyboard: false)")
            .part("UiText", "(text: \"Change car\", size: 22)")
            .part("UiIcon", "(name: \"garage\", filled: true, size: 28)")
            .inside(root);
        self.scene.add(again);
        self.help("Another car", "C");
    }
}
