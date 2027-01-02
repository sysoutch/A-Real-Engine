//! Reads what Via built: a folder with a `manifest.json`, number files and
//! lists. In it, x is east, y is north and z is up, in meters.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;

const FORMAT: &str = "via-build-1";
/// More posts than this do not fit a game, or the file is broken.
const MOST_POSTS: usize = 64_000_000;

#[derive(Deserialize)]
struct Manifest {
    format: String,
    frame: Frame,
    #[serde(default)]
    fields: BTreeMap<String, Field>,
    #[serde(default)]
    materials: BTreeMap<String, GroundMaterial>,
    #[serde(default)]
    assets: BTreeMap<String, Asset>,
    #[serde(default)]
    chunks: Vec<Chunk>,
    instances: Option<Columns>,
    #[serde(default)]
    meshes: Vec<Made>,
    features: Option<String>,
    #[serde(default)]
    locations: Locations,
}

#[derive(Deserialize)]
struct Frame {
    extent: [f64; 4],
    posts: [usize; 2],
    resolution: f64,
}

#[derive(Deserialize)]
struct Field {
    file: Option<String>,
    cut: Option<String>,
    role: Option<String>,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(rename = "type")]
    kind: String,
}

#[derive(Deserialize)]
struct GroundMaterial {
    colour: Option<[f32; 3]>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Asset {
    /// `primitive`, `model` or `engine`.
    pub source: String,
    pub primitive: Option<String>,
    pub bounds: [f32; 6],
    pub colour: Option<[f32; 3]>,
    pub footprint: Vec<[f32; 2]>,
    /// What it is, such as `plant/tree`.
    pub taxon: Option<String>,
    pub solidity: Option<String>,
    pub collision: Option<String>,
    pub stand_in: bool,
    pub(super) files: Vec<AssetFile>,
    /// From the model's own directions to those of the world, row by row.
    pub(super) to_asset: Vec<f32>,
    pub(super) pack: Option<String>,
    /// The model's file, if it has one that could be found.
    #[serde(skip)]
    pub model: Option<PathBuf>,
}

impl Asset {
    /// The three rows of the matrix that turns the model upright.
    pub fn rows(&self) -> [[f32; 4]; 3] {
        let at = |row: usize| {
            let part = self.to_asset.get(row * 4..row * 4 + 4)?;
            part.try_into().ok()
        };
        match (at(0), at(1), at(2)) {
            (Some(a), Some(b), Some(c)) => [a, b, c],
            _ => [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
            ],
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct AssetFile {
    path: String,
}

#[derive(Deserialize)]
struct Chunk {
    posts: [usize; 4],
    #[serde(default)]
    instances: BTreeMap<String, [usize; 2]>,
    #[serde(default)]
    weights: BTreeMap<String, Weights>,
}

#[derive(Deserialize)]
struct Weights {
    file: Option<String>,
    #[serde(default)]
    materials: Vec<String>,
}

#[derive(Deserialize)]
struct Columns {
    count: usize,
    #[serde(default)]
    x: String,
    #[serde(default)]
    y: String,
    #[serde(default)]
    z: String,
    #[serde(default)]
    face: String,
    #[serde(default)]
    scale: String,
    #[serde(default)]
    names: String,
}

#[derive(Deserialize)]
struct Made {
    name: String,
    file: String,
    #[serde(default)]
    collides: bool,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Locations {
    pack_root: Option<String>,
    pack_roots: BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct Lists {
    #[serde(default)]
    features: Vec<Listed>,
}

#[derive(Deserialize)]
struct Listed {
    name: String,
    kind: String,
    at: Option<[Option<f64>; 3]>,
    #[serde(default)]
    points: Vec<[Option<f64>; 3]>,
    #[serde(default)]
    attrs: serde_json::Map<String, serde_json::Value>,
}

/// Something that stands in the world.
#[derive(Debug, Clone)]
pub struct Placed {
    pub name: String,
    pub asset: String,
    pub at: [f64; 3],
    /// Degrees, clockwise from north.
    pub face: f64,
    pub scale: f32,
}

/// A road, a stream or another line through the world.
#[derive(Debug, Clone)]
pub struct Way {
    pub kind: String,
    pub width: f64,
    pub points: Vec<[f64; 2]>,
}

/// A place with a name.
#[derive(Debug, Clone)]
pub struct Place {
    pub name: String,
    pub at: [f64; 3],
}

/// A mesh that a step of the world made, such as a bridge.
#[derive(Debug, Clone)]
pub struct Mesh {
    pub name: String,
    pub file: PathBuf,
    pub solid: bool,
}

/// A whole world in memory.
#[derive(Debug, Default)]
pub struct Built {
    /// The corner in the south-west.
    pub corner: [f64; 2],
    /// Posts from west to east and from south to north.
    pub posts: [usize; 2],
    /// Meters between two posts.
    pub step: f64,
    /// Row by row, the southern one first.
    pub height: Vec<f32>,
    /// Places without ground, such as the mouth of a cave. One less each way.
    pub cut: Vec<u8>,
    pub water: Vec<f32>,
    /// The color of the ground at every post, where the world paints it.
    pub paint: Vec<Option<[f32; 3]>>,
    pub assets: BTreeMap<String, Asset>,
    pub placed: Vec<Placed>,
    pub ways: Vec<Way>,
    pub places: Vec<Place>,
    pub meshes: Vec<Mesh>,
}

/// A number file: its shape, what its numbers are, and the numbers.
struct Numbers<'a> {
    shape: Vec<usize>,
    kind: &'a str,
    bytes: &'a [u8],
}

fn numbers(bytes: &[u8]) -> Option<Numbers<'_>> {
    if !bytes.starts_with(b"\x93NUMPY\x01") {
        return None;
    }
    let length = u16::from_le_bytes(bytes.get(8..10)?.try_into().ok()?) as usize;
    let header = std::str::from_utf8(bytes.get(10..10 + length)?).ok()?;
    let kind = header.split("'descr':").nth(1)?.split('\'').nth(1)?;
    if header
        .split("'fortran_order':")
        .nth(1)?
        .trim_start()
        .starts_with("True")
    {
        return None;
    }
    let shape = header.split("'shape':").nth(1)?;
    let shape = shape.split('(').nth(1)?.split(')').next()?;
    let shape = shape
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(|part| part.parse().ok())
        .collect::<Option<Vec<usize>>>()?;
    Some(Numbers {
        shape,
        kind,
        bytes: &bytes[10 + length..],
    })
}

/// Files are named inside the folder. Nothing may point out of it.
fn is_inside(name: &str) -> bool {
    let odd = |part: &str| matches!(part, "" | "." | "..") || part.contains([':', '\\']);
    !name.split('/').any(odd)
}

struct Reader<'a>(&'a Path);

impl Reader<'_> {
    fn bytes(&self, name: &str) -> Result<Vec<u8>, String> {
        if !is_inside(name) {
            return Err(format!("`{name}` is not a file of the build."));
        }
        std::fs::read(self.0.join(name)).map_err(|error| format!("{name}: {error}"))
    }

    fn four<T>(
        &self,
        name: &str,
        shape: &[usize],
        kind: &str,
        turn: fn([u8; 4]) -> T,
    ) -> Result<Vec<T>, String> {
        let bytes = self.bytes(name)?;
        let found = numbers(&bytes).ok_or(format!("{name} is not a number file."))?;
        let count: usize = shape.iter().product();
        if found.shape != shape || found.kind != kind || found.bytes.len() < count * 4 {
            return Err(format!("{name} has another shape than the build says."));
        }
        let each = found.bytes.as_chunks::<4>().0.iter().take(count);
        Ok(each
            .map(|four| turn([four[0], four[1], four[2], four[3]]))
            .collect())
    }

    fn floats(&self, name: &str, shape: &[usize]) -> Result<Vec<f32>, String> {
        self.four(name, shape, "<f4", f32::from_le_bytes)
    }

    fn whole(&self, name: &str, shape: &[usize]) -> Result<Vec<i32>, String> {
        self.four(name, shape, "<i4", i32::from_le_bytes)
    }

    fn small(&self, name: &str, shape: &[usize]) -> Result<Vec<u8>, String> {
        let bytes = self.bytes(name)?;
        let found = numbers(&bytes).ok_or(format!("{name} is not a number file."))?;
        let count: usize = shape.iter().product();
        if found.shape != shape || found.bytes.len() < count {
            return Err(format!("{name} has another shape than the build says."));
        }
        Ok(found.bytes[..count].to_vec())
    }
}

pub fn read(folder: &Path) -> Result<Built, String> {
    let reader = Reader(folder);
    let manifest: Manifest = serde_json::from_slice(&reader.bytes("manifest.json")?)
        .map_err(|error| format!("manifest.json: {error}"))?;
    if manifest.format != FORMAT {
        return Err(format!(
            "This world has the format {}, and only {FORMAT} is known.",
            manifest.format
        ));
    }
    let [wide, deep] = manifest.frame.posts;
    if wide < 2 || deep < 2 || wide.saturating_mul(deep) > MOST_POSTS {
        return Err(format!(
            "A ground of {wide} by {deep} posts cannot be used."
        ));
    }
    let shape = [deep, wide];
    let mut built = Built {
        corner: [manifest.frame.extent[0], manifest.frame.extent[1]],
        posts: [wide, deep],
        step: manifest.frame.resolution,
        ..Default::default()
    };
    for field in manifest.fields.values() {
        let Some(file) = field.file.as_deref().filter(|_| field.kind == "scalar") else {
            continue;
        };
        if field.role.as_deref() == Some("surface") {
            built.height = reader.floats(file, &shape)?;
            if let Some(cut) = &field.cut {
                built.cut = reader.small(cut, &[deep - 1, wide - 1])?;
            }
        } else if field.tags.iter().any(|tag| tag == "water_level") {
            built.water = reader.floats(file, &shape)?;
        }
    }
    if built.height.is_empty() {
        return Err("This world has no ground.".into());
    }
    read_paint(&reader, &manifest.chunks, &manifest.materials, &mut built)?;

    for (name, mut asset) in manifest.assets {
        let root = match &asset.pack {
            Some(pack) => manifest.locations.pack_roots.get(pack),
            None => manifest.locations.pack_root.as_ref(),
        };
        let file = asset.files.first().filter(|file| is_inside(&file.path));
        if let (Some(root), Some(file), "model", false) =
            (root, file, &*asset.source, asset.stand_in)
        {
            let path = folder.join(root).join(&file.path);
            asset.model = path.is_file().then_some(path);
        }
        built.assets.insert(name, asset);
    }
    if let Some(columns) = manifest.instances.filter(|columns| columns.count > 0) {
        read_placed(&reader, &columns, &manifest.chunks, &mut built)?;
    }
    for made in manifest.meshes {
        if !is_inside(&made.file) {
            return Err(format!("`{}` is not a file of the build.", made.file));
        }
        built.meshes.push(Mesh {
            name: made.name,
            file: folder.join(made.file),
            solid: made.collides,
        });
    }
    if let Some(file) = manifest.features {
        let lists: Lists = serde_json::from_slice(&reader.bytes(&file)?)
            .map_err(|error| format!("{file}: {error}"))?;
        read_features(lists, &mut built);
    }
    Ok(built)
}

fn read_paint(
    reader: &Reader,
    chunks: &[Chunk],
    materials: &BTreeMap<String, GroundMaterial>,
    built: &mut Built,
) -> Result<(), String> {
    let [wide, deep] = built.posts;
    for chunk in chunks {
        let Some(weights) = chunk.weights.values().next() else {
            continue;
        };
        let (Some(file), [i0, j0, i1, j1]) = (&weights.file, chunk.posts) else {
            continue;
        };
        if i1 >= wide || j1 >= deep || i0 > i1 || j0 > j1 {
            return Err("A part of the ground lies outside of the world.".into());
        }
        let (columns, rows) = (i1 - i0 + 1, j1 - j0 + 1);
        let planes = reader.small(file, &[weights.materials.len(), rows, columns])?;
        let colors: Vec<Option<[f32; 3]>> = weights
            .materials
            .iter()
            .map(|name| materials.get(name)?.colour)
            .collect();
        if built.paint.is_empty() {
            built.paint = vec![None; wide * deep];
        }
        for post in 0..rows * columns {
            let mut sum = [0.0; 3];
            let mut total = 0.0;
            for (plane, color) in colors.iter().enumerate() {
                let share = planes[plane * rows * columns + post] as f32;
                if let Some(color) = color {
                    total += share;
                    (0..3).for_each(|part| sum[part] += color[part] * share);
                }
            }
            if total > 0.0 {
                let at = (j0 + post / columns) * wide + i0 + post % columns;
                built.paint[at] = Some(sum.map(|part| part / total));
            }
        }
    }
    Ok(())
}

fn read_placed(
    reader: &Reader,
    columns: &Columns,
    chunks: &[Chunk],
    built: &mut Built,
) -> Result<(), String> {
    let shape = [columns.count];
    let x = reader.whole(&columns.x, &shape)?;
    let y = reader.whole(&columns.y, &shape)?;
    let z = reader.floats(&columns.z, &shape)?;
    let face = reader.whole(&columns.face, &shape)?;
    let scale = reader.floats(&columns.scale, &shape)?;
    let names = String::from_utf8_lossy(&reader.bytes(&columns.names)?).into_owned();
    let names: Vec<&str> = names.lines().collect();
    for chunk in chunks {
        for (asset, [first, count]) in &chunk.instances {
            for row in *first..first.saturating_add(*count).min(columns.count) {
                built.placed.push(Placed {
                    name: names.get(row).copied().unwrap_or(asset).to_string(),
                    asset: asset.clone(),
                    at: [x[row] as f64 / 1e3, y[row] as f64 / 1e3, z[row] as f64],
                    face: face[row] as f64 / 1e3,
                    scale: scale[row],
                });
            }
        }
    }
    Ok(())
}

fn read_features(lists: Lists, built: &mut Built) {
    for one in lists.features {
        if let Some([Some(x), Some(y), z]) = one.at {
            let z = z.unwrap_or_else(|| built.height_at(x, y));
            built.places.push(Place {
                name: one.name,
                at: [x, y, z],
            });
            continue;
        }
        let points = one.points.iter();
        let points: Vec<[f64; 2]> = points
            .filter_map(|[x, y, _]| Some([(*x)?, (*y)?]))
            .collect();
        let width = one.attrs.get("width").and_then(|width| width.as_f64());
        if let (Some(width), true) = (width, points.len() > 1) {
            built.ways.push(Way {
                kind: one.kind,
                width,
                points,
            });
        }
    }
}

impl Built {
    /// The size of the world from west to east and from south to north.
    pub fn size(&self) -> [f64; 2] {
        self.posts.map(|posts| (posts - 1) as f64 * self.step)
    }

    /// The height of the ground between the posts.
    pub fn height_at(&self, x: f64, y: f64) -> f64 {
        let [wide, deep] = self.posts;
        let place = |value: f64, corner: f64, posts: usize| {
            let at = ((value - corner) / self.step).clamp(0.0, (posts - 1) as f64);
            let low = (at as usize).min(posts - 2);
            (low, at - low as f64)
        };
        let (i, u) = place(x, self.corner[0], wide);
        let (j, v) = place(y, self.corner[1], deep);
        let at = |i: usize, j: usize| self.height[j * wide + i] as f64;
        let south = at(i, j) * (1.0 - u) + at(i + 1, j) * u;
        let north = at(i, j + 1) * (1.0 - u) + at(i + 1, j + 1) * u;
        south * (1.0 - v) + north * v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_files_are_read() {
        let header = "{'descr': '<f4', 'fortran_order': False, 'shape': (1, 2), }\n";
        let mut bytes = b"\x93NUMPY\x01\x00".to_vec();
        bytes.extend((header.len() as u16).to_le_bytes());
        bytes.extend(header.as_bytes());
        bytes.extend([1.5_f32, 2.0].map(f32::to_le_bytes).concat());
        let read = numbers(&bytes).unwrap();
        assert_eq!((read.shape, read.kind), (vec![1, 2], "<f4"));
        assert_eq!(read.bytes.len(), 8);
        assert!(numbers(b"something else").is_none());
    }

    #[test]
    fn names_never_lead_out_of_the_folder() {
        assert!(is_inside("fields/height.npy"));
        for name in ["../x", "/x", "C:/x", "a/../../x", "a\\..\\x", ""] {
            assert!(!is_inside(name), "{name}");
        }
    }
}
