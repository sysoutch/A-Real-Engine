use real_engine::glam::{IVec2, Vec2};

use crate::looks::Sheet;
use crate::map::{Cell, Layer, TileMap, Turn, SIDE};
use crate::solids::{shades, solids};
use crate::tileset::{Joins, Solid, TileInfo, Tileset};

const MAP: &str = r##########"(
    tileset: "tiles/meadow.tileset.ron",
    size: 1.0,
    tiles: {
        '#': "grass",
        '/': "slope",
        '=': "plank",
        '\\': "slope, mirrored",
    },
    layers: [
        (
            name: "Back",
            z: -5.0,
            solid: false,
            shadows: false,
        ),
        (
            name: "Ground",
            z: 0.0,
            at: (-4, 2),
            rows: [
                ".....===",
                "",
                "../##\\",
                "########",
            ],
        ),
    ],
)
"##########;

fn set() -> Tileset {
    let tile = |name: &str, solid| TileInfo {
        solid,
        ..TileInfo::new(name, (0, 0))
    };
    Tileset {
        image: "meadow.png".into(),
        tiles: vec![
            tile("grass", Solid::Full),
            tile("slope", Solid::Slope(0.0, 1.0)),
            tile("plank", Solid::OneWay),
        ],
        ..Default::default()
    }
}

fn looks(map: &TileMap) -> Vec<Option<crate::Look>> {
    let sheet = Sheet::new(&set(), []);
    let names = map.names().iter();
    names.map(|name| sheet.looks.get(name).cloned()).collect()
}

#[test]
fn a_map_is_a_text_that_stays_the_same() {
    let map = TileMap::from_ron(MAP).unwrap();
    assert_eq!(map.to_ron(), MAP);
    let ground = &map.layers[1];
    assert_eq!(
        map.say(ground.get(IVec2::new(1, 0))).unwrap(),
        "slope, mirrored"
    );
    assert_eq!(map.say(ground.get(IVec2::new(-4, -1))).unwrap(), "grass");
    assert!(ground.get(IVec2::new(-4, 0)).is_empty());
    assert_eq!(map.bounds(), Some((IVec2::new(-4, -1), IVec2::new(3, 2))));
    assert_eq!(ground.count(), 15);
    // New tiles get a sign that nobody else has.
    let mut more = map.clone();
    let other = more.cell_from("3,1, turned").unwrap();
    more.layers[0].set(IVec2::new(200, -90), other);
    let again = TileMap::from_ron(&more.to_ron()).unwrap();
    let far = again.layers[0].get(IVec2::new(200, -90));
    assert_eq!(again.say(far).unwrap(), "3,1, turned");
    for wrong in [
        MAP.replace("'#': \"grass\"", "'#': \"gr,ass\""),
        MAP.replace("../##", "..?##"),
        MAP.replace("'#':", "'.':"),
        MAP.replace("size: 1.0", "size: 0.0"),
    ] {
        assert!(TileMap::from_ron(&wrong).is_err());
    }
}

#[test]
fn a_tileset_is_one_line_per_tile() {
    let mut set = set();
    set.tiles[0].joins = Joins::Quarters;
    set.tiles[0].joins_with = vec!["slope".into()];
    set.tiles[2].frames = 4;
    let text = set.to_ron();
    assert_eq!(Tileset::from_ron(&text).unwrap(), set);
    assert_eq!(text.lines().count(), 9, "{text}");
    set.tiles[1].name = "grass".into();
    assert!(Tileset::from_ron(&set.to_ron()).is_err());
    assert_eq!(set.info("4,2").unwrap().at, (4, 2));
    assert!(set.info("sky").is_none());
    set.margin = 1;
    set.gap = 2;
    assert_eq!((set.grid(136, 34), set.pixel((2, 0))), ((4, 1), (69, 1)));
}

#[test]
fn turning_four_times_changes_nothing() {
    for bits in 0..8 {
        let turn = Turn::from_bits(bits);
        assert_eq!(turn.right().right().right().right(), turn);
        // Turned to the right, what was at (x, y) gets to (y, 1 - x).
        let (x, y) = turn.place((0.2, 0.3));
        let (a, b) = turn.right().place((0.2, 0.3));
        assert!((a - y).abs() + (b - (1.0 - x)).abs() < 1e-6);
    }
}

#[test]
fn solid_tiles_are_joined() {
    let map = TileMap::from_ron(MAP).unwrap();
    let looks = looks(&map);
    let ground = &map.layers[1];
    let right = solids(ground, &looks, IVec2::ZERO);
    let left = solids(ground, &looks, IVec2::new(-1, 0));
    assert_eq!(right.cells, [IVec2::ZERO]);
    assert_eq!(left.cells, [IVec2::new(-1, 0)]);
    // One plank, and the two sides of the hill.
    assert_eq!(right.ledges.len(), 1);
    assert_eq!(right.ledges[0].1, Vec2::new(4.0, 3.0));
    let hill = [
        Vec2::new(1.0, 0.0),
        Vec2::new(2.0, 0.0),
        Vec2::new(1.0, 1.0),
    ];
    assert_eq!(right.slopes, [hill]);
    // The tiles below, the one to the left, and the side of the slope.
    let border = |x, y| right.border.contains(&IVec2::new(x, y));
    assert!(border(-1, 0) && border(0, -1) && border(3, -1) && border(1, 0));
    assert_eq!(right.border.len(), 6);

    let below = shades(ground, &looks, IVec2::new(-1, -1), Vec2::ONE);
    assert_eq!(below.len(), 1);
    assert_eq!(below[0].right, Vec2::new(4.0, 0.0));
}

#[test]
fn gentle_slopes_go_on_as_one() {
    let mut set = set();
    set.tiles[0].solid = Solid::Slope(0.0, 0.5);
    set.tiles[1].solid = Solid::Slope(0.5, 1.0);
    let sheet = Sheet::new(&set, []);
    let mut map = TileMap::new("x", 1.0);
    map.layers.push(Layer::default());
    let (a, b) = (
        map.cell_from("grass").unwrap(),
        map.cell_from("slope").unwrap(),
    );
    map.layers[0].set(IVec2::ZERO, a);
    map.layers[0].set(IVec2::X, b);
    let looks: Vec<_> = map
        .names()
        .iter()
        .map(|n| sheet.looks.get(n).cloned())
        .collect();
    let found = solids(&map.layers[0], &looks, IVec2::ZERO);
    let whole = [Vec2::ZERO, Vec2::new(2.0, 0.0), Vec2::new(2.0, 1.0)];
    assert_eq!(found.slopes, [whole]);
}

#[test]
fn changes_come_back_from_a_saved_game() {
    let start = TileMap::from_ron(MAP).unwrap();
    let mut map = start.clone();
    map.fill(1, IVec2::new(-4, -1), IVec2::new(3, -1), Cell::EMPTY);
    let brick = map.cell_from("brick").unwrap();
    map.layers[0].set(IVec2::new(SIDE, 0), brick);
    let saved = map.changes_since(&start);
    assert_eq!(saved, "0:64,0,1=brick;1:-4,-1,4=;1:0,-1,4=");
    assert_eq!(start.with_changes(&saved).unwrap(), map);
    assert!(start.with_changes("0:1,2=x").is_err());
    assert_eq!(start.changes_since(&start), "");
}

#[test]
fn filling_stops_at_other_tiles() {
    let map = TileMap::from_ron(MAP).unwrap();
    // The ground, then the air to the left of the hill, which reaches the rim.
    let ground = map.same_around(1, IVec2::new(-1, 0)).unwrap();
    assert_eq!(ground.len(), 10);
    assert!(map.same_around(1, IVec2::new(-20, 0)).is_none());
    assert!(!map.same_around(1, IVec2::new(-4, 1)).unwrap().is_empty());
}
