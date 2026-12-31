//! What a graph of geometry nodes offers in the inspector, set with the mouse.

use std::path::Path;

use real_engine::prelude::{Transform, Vec3};
use real_scene::RawValue;

use super::nodes::Done;
use super::{Robot, PANEL_SIZES};
use crate::document::Node;
use crate::templates::{Game, Kind, Recipe};
use crate::workspace::Tab;

/// A value of each kind, one that is not shown, and names that are too long.
const FENCE: &str = r##"
## Variables
- where: curve = [[-3, 0, 0], [0, 0, 1], [3, 0, 0]], shown: "Where the fence goes"
- height: number = 1.2, shown: "How high the posts are, in meters"
- rails: yes or no = true, shown
- paint_of_the_posts: text = "#8a5a2b", shown: "The color of the wood"
- metal: text = "", shown
- top: place = [0.3, 0.1, 0.3], shown
- depth: number = 0.2

## Steps
- post = box(size: [0.2, height * 2, depth])
- cap = transform(shape: box(size: top), move: [0, height, 0])
- one = join shapes(shape_1: post, shape_2: cap)
- posts = place copies(points: points along(curve: where, apart: 1), shape_1: one)
- result(shape: material(shape: paint(shape: posts, color: paint_of_the_posts, where: rails), material: metal))
"##;
const PLAIN: &str = "## Steps\n- result(shape: box())";
const FILE: &str = "models/fence.geometry.ron";

fn component(robot: &mut Robot, id: u64, text: &str) {
    let text = RawValue::from_boxed_ron(text.into()).expect("it is written well");
    robot.workspace().document.edit(id, |node| {
        node.components.insert("GeometryNodes".into(), text);
    });
    robot.wait(10);
}

pub fn tour(robot: &mut Robot, folder: &Path) -> Done {
    let project = folder.join(format!("project-{}-geometry", std::process::id()));
    let recipe = Recipe::new("Geometry", Kind::ThreeD, Game::Empty);
    robot.editor.create(&project, &recipe);
    robot.wait(3);
    let name = |what: &str| folder.join(format!("{what}.png"));

    let mut node = Node {
        name: "Fence".into(),
        ..Node::default()
    };
    node.set_transform(&Transform::from_translation(Vec3::new(0.0, 1.0, 0.0)));
    let fence = robot.workspace().document.add(node);
    robot.workspace().select(fence, false);
    robot.workspace().show = Some(Tab::Scene);
    component(robot, fence, "()");
    robot.save_picture(&name("01-no-files"))?;

    for (file, text) in [(FILE, FENCE), ("models/plain.geometry.ron", PLAIN)] {
        let read = real_geometry::from_markdown(text);
        let graph = read
            .map_err(|problems| format!("{file}: {problems:?}"))?
            .graph;
        let project = &robot.workspace().project;
        project
            .write(file, graph.write())
            .map_err(|error| error.to_string())?;
    }
    robot.workspace().refresh();
    robot.wait(10);
    robot.save_picture(&name("02-no-file-chosen"))?;
    component(robot, fence, &format!("(file: {FILE:?})"));
    robot.wait(20);
    robot.save_picture(&name("03-fields"))?;

    let label = robot.spot("field height")?;
    robot.point(label);
    robot.wait(60);
    robot.save_picture(&name("04-tooltip"))?;
    let height = robot.spot("value height")?;
    robot.drag(height, height + egui::vec2(60.0, 0.0));
    let rails = robot.spot("value rails")?;
    robot.click(rails);
    let add = robot.spot("add to where")?;
    robot.click(add);
    let place = robot.spot("place where 1")?;
    robot.drag(place, place + egui::vec2(30.0, 0.0));
    robot.wait(30);
    robot.save_picture(&name("05-changed"))?;
    let color = robot.workspace().spot("value paint_of_the_posts");
    let color = color.ok_or("no color")?.left_center() + egui::vec2(12.0, 0.0);
    robot.click(color);
    robot.wait(20);
    robot.save_picture(&name("06-color"))?;
    robot.press(egui::Key::Escape, egui::Modifiers::NONE);
    robot.wait(3);
    let material = robot.spot("value metal")?;
    robot.click(material);
    robot.wait(20);
    robot.save_picture(&name("07-materials"))?;
    robot.press(egui::Key::Escape, egui::Modifiers::NONE);

    for &(width, height) in &PANEL_SIZES {
        robot.size = (width, height);
        robot.wait(20);
        robot.save_picture(&name(&format!("08-changed-{width}")))?;
    }
    robot.size = super::SIZE;

    let many: Vec<String> = (0..40).map(|x| format!("({x}.0, 0.0, 0.0)")).collect();
    let many = many.join(", ");
    let odd = format!(
        "(file: {FILE:?}, settings: {{\"where\": Curve((points: [{many}], closed: true)), \
         \"height\": Number(-123456.789), \"paint_of_the_posts\": Text(\"brown\"), \
         \"a value with a long name that is gone\": Number(1.0)}})"
    );
    component(robot, fence, &odd);
    robot.wait(20);
    robot.save_picture(&name("09-odd-values"))?;
    component(robot, fence, "(file: \"models/plain.geometry.ron\")");
    robot.save_picture(&name("10-no-values"))?;
    component(robot, fence, "(file: \"models/gone.geometry.ron\")");
    robot.save_picture(&name("11-missing"))
}
