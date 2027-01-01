//! Writes geometry nodes that are described in Markdown as files for projects:
//! `cargo run --example geometry_files -- games/tools/library/geometry`.

use std::path::Path;

fn main() -> Result<(), String> {
    let folder = std::env::args().nth(1).ok_or("name a folder")?;
    for entry in std::fs::read_dir(&folder).map_err(|error| error.to_string())? {
        let path = entry.map_err(|error| error.to_string())?.path();
        if path.extension().is_some_and(|end| end == "md") {
            write(&path)?;
        }
    }
    Ok(())
}

fn write(path: &Path) -> Result<(), String> {
    let text = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
    let name = path.display();
    let read = real_geometry::from_markdown(&text).map_err(|problems| {
        let lines = problems
            .iter()
            .map(|one| format!("{}: {}", one.line, one.text));
        format!("{name}:\n{}", lines.collect::<Vec<_>>().join("\n"))
    })?;
    let mistakes = real_geometry::mistakes(&read.graph);
    if !mistakes.is_empty() {
        return Err(format!("{name}: {mistakes:?}"));
    }
    let mut cache = real_geometry::Cache::default();
    let usual = real_geometry::Settings::new();
    let full = cache
        .build(&read.graph, &usual)
        .map_err(|mistakes| format!("{name}: {mistakes:?}"))?;
    let simple = cache.build_simple(&read.graph, &usual);
    let simple = simple.map_or(full.triangle_count(), |shape| shape.triangle_count());
    println!(
        "{name}: {} triangles, {simple} in the low-poly look",
        full.triangle_count()
    );
    let file = path.with_extension("geometry.ron");
    std::fs::write(file, read.graph.write()).map_err(|error| error.to_string())
}
