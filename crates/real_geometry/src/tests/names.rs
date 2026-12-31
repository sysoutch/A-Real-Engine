use crate::{from_markdown, Names};

#[test]
fn a_text_is_offered_what_its_sockets_want() {
    let text = "## Variables\n- wood: text = \"#8a5a2b\"\n- top: text\n- on: text = \"faces\"\n\
        - free: text\n\n## Steps\n- painted = paint(shape: box(), color: wood, on: on)\n\
        - result(shape: material(shape: painted, material: top))";
    let graph = from_markdown(text).unwrap().graph;
    assert_eq!(graph.names_of("wood"), Names::Color);
    assert_eq!(graph.names_of("top"), Names::Material);
    let sides = ["places", "faces"].map(String::from).to_vec();
    assert_eq!(graph.names_of("on"), Names::Choices(sides));
    assert_eq!(graph.names_of("free"), Names::None);
}
