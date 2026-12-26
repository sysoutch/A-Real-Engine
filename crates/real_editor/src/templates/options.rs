//! What can be chosen for a new project, and which choices fit together.

pub use real_runtime::Platform;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    TwoD,
    ThreeD,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Game {
    Empty,
    Platformer,
    Shooter,
    Kart,
    Flying,
    Blocks,
    Adventure,
    Puzzle,
    /// One world that looks 3D, low poly, 2D and like pixel art, and changes while
    /// it is played.
    Hybrid,
}

/// Whose eyes the player looks through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Camera {
    FirstPerson,
    ThirdPerson,
    /// Both, with a key to change between them.
    Both,
}

/// Where a camera that is not in the player's head looks from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Angle {
    /// Behind the player, turned with the mouse.
    Free,
    Side,
    TopDown,
    Isometric,
}

impl Kind {
    pub const ALL: [Self; 2] = [Self::TwoD, Self::ThreeD];

    pub fn label(self) -> &'static str {
        match self {
            Self::TwoD => "2D",
            Self::ThreeD => "3D",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Self::TwoD => "Flat pictures, seen from the side or from above",
            Self::ThreeD => "Models, light and shadows in a world with depth",
        }
    }
}

pub const PLATFORMS: [Platform; 3] = [Platform::Desktop, Platform::Web, Platform::Mobile];

pub fn platform_label(platform: Platform) -> &'static str {
    match platform {
        Platform::Desktop => "Desktop",
        Platform::Web => "Web",
        Platform::Mobile => "Mobile",
    }
}

pub fn platform_about(platform: Platform) -> &'static str {
    match platform {
        Platform::Desktop => "Keyboard, mouse and gamepad",
        Platform::Web => "Runs in a browser, with the same controls",
        Platform::Mobile => "Adds buttons on the screen for fingers",
    }
}

impl Game {
    pub const ALL: [Self; 9] = [
        Self::Empty,
        Self::Platformer,
        Self::Shooter,
        Self::Kart,
        Self::Flying,
        Self::Blocks,
        Self::Adventure,
        Self::Puzzle,
        Self::Hybrid,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Empty => "Empty",
            Self::Platformer => "Jump and run",
            Self::Shooter => "Shooter",
            Self::Kart => "Kart",
            Self::Flying => "Flying",
            Self::Blocks => "Blocks",
            Self::Adventure => "Adventure",
            Self::Puzzle => "Puzzle",
            Self::Hybrid => "Hybrid",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Self::Empty => "A camera, a light and boxes that fall. No scripts",
            Self::Platformer => "Run, jump from platform to platform, collect coins",
            Self::Shooter => "Aim, shoot and clear the targets",
            Self::Kart => "Accelerate, steer and drive around a track",
            Self::Flying => "Take off, fly through rings and land again",
            Self::Blocks => "Put blocks on a grid and take them away again",
            Self::Adventure => "Walk around, read signs and find gems",
            Self::Puzzle => "Push crates onto marks, one square at a time",
            Self::Hybrid => "3D, low poly, 2D and pixel art in one world, or ASCII",
        }
    }

    /// What suits this game best, and is chosen first.
    pub fn usual(self, kind: Kind) -> (Option<Camera>, Option<Angle>) {
        let three_d = match self {
            Self::Empty => (None, None),
            Self::Platformer
            | Self::Kart
            | Self::Flying
            | Self::Shooter
            | Self::Blocks
            | Self::Hybrid => (Some(Camera::Both), Some(Angle::Free)),
            Self::Adventure => (Some(Camera::Both), Some(Angle::TopDown)),
            Self::Puzzle => (None, Some(Angle::TopDown)),
        };
        let two_d = match self {
            Self::Empty => None,
            Self::Platformer | Self::Shooter | Self::Blocks | Self::Flying | Self::Hybrid => {
                Some(Angle::Side)
            }
            Self::Kart | Self::Adventure | Self::Puzzle => Some(Angle::TopDown),
        };
        match kind {
            Kind::ThreeD => three_d,
            Kind::TwoD => (None, two_d),
        }
    }

    /// What a game with both cameras starts with.
    fn starts_with(self) -> Camera {
        match self {
            Self::Shooter | Self::Blocks => Camera::FirstPerson,
            _ => Camera::ThirdPerson,
        }
    }
}

impl Camera {
    pub const ALL: [Self; 3] = [Self::FirstPerson, Self::ThirdPerson, Self::Both];
    /// What a game with both can start with.
    pub const ONES: [Self; 2] = [Self::FirstPerson, Self::ThirdPerson];

    pub fn label(self) -> &'static str {
        match self {
            Self::FirstPerson => "First person",
            Self::ThirdPerson => "Third person",
            Self::Both => "Both",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Self::FirstPerson => "Through the eyes of the player",
            Self::ThirdPerson => "The player is in the picture",
            Self::Both => "V changes between the two while playing",
        }
    }

    /// `None` if a game can have this camera, else why not.
    pub fn problem(self, kind: Kind, game: Game) -> Option<&'static str> {
        match (kind, game) {
            (Kind::TwoD, _) => Some("A 2D game is flat, so nobody can look out of the player."),
            (_, Game::Empty) => Some("An empty project has one camera that stands still."),
            (_, Game::Puzzle) => Some("A puzzle shows the whole board at once."),
            (_, Game::Hybrid) if self != Self::Both => {
                Some("This world has every camera. Choose below which one it starts with.")
            }
            _ => None,
        }
    }
}

impl Angle {
    pub const ALL: [Self; 4] = [Self::Free, Self::Side, Self::TopDown, Self::Isometric];

    pub fn label(self) -> &'static str {
        match self {
            Self::Free => "Free",
            Self::Side => "Sidescroller",
            Self::TopDown => "Top-down",
            Self::Isometric => "Isometric",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Self::Free => "Behind the player, turned with the mouse",
            Self::Side => "From the side, moving left and right",
            Self::TopDown => "From above",
            Self::Isometric => "From a corner above, at a slant",
        }
    }

    /// `None` if a game can be seen from this angle, else why not.
    pub fn problem(self, kind: Kind, game: Game, camera: Option<Camera>) -> Option<&'static str> {
        if game == Game::Empty {
            return Some("An empty project has one camera that stands still.");
        }
        if camera == Some(Camera::FirstPerson) {
            return Some("First person always looks out of the player. Choose third person or both to set an angle.");
        }
        match (kind, self) {
            (Kind::TwoD, Self::Free) => return Some("A 2D camera cannot turn around the player."),
            (Kind::TwoD, Self::Isometric) => {
                return Some("Isometric needs depth. Choose 3D for it.")
            }
            _ => {}
        }
        match (game, self, kind) {
            (Game::Platformer, Self::TopDown, _) => {
                Some("From above, nobody sees how high a jump is.")
            }
            (Game::Flying, Self::TopDown | Self::Isometric, _) => {
                Some("From above, nobody sees how high a plane flies.")
            }
            (Game::Flying, Self::Side, Kind::ThreeD) => {
                Some("Flying from the side is a 2D game here. Choose 2D for it.")
            }
            (Game::Shooter, Self::Side, Kind::ThreeD) => {
                Some("A shooter from the side is a 2D game here. Choose 2D for it.")
            }
            (Game::Kart | Game::Adventure, Self::Side, _) => {
                Some("From the side there is no room to turn.")
            }
            (Game::Blocks, Self::Side, Kind::ThreeD) => {
                Some("Building from the side is a 2D game here. Choose 2D for it.")
            }
            (Game::Puzzle, Self::Free | Self::Side, _) => {
                Some("A puzzle shows the whole board at once.")
            }
            (Game::Puzzle, Self::Isometric, _) => {
                Some("Steps on a grid need a straight view, or up is not up.")
            }
            _ => None,
        }
    }
}

/// What the scripts of the preset are made of. Every other language can be added
/// to a project later.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Lua,
    JavaScript,
    TypeScript,
    CSharp,
    Nodes,
}

impl Language {
    pub const ALL: [Self; 5] = [
        Self::Lua,
        Self::JavaScript,
        Self::TypeScript,
        Self::CSharp,
        Self::Nodes,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Lua => "Lua",
            Self::JavaScript => "JavaScript",
            Self::TypeScript => "TypeScript",
            Self::CSharp => "C#",
            Self::Nodes => "Nodes",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Self::Lua => "Simple, and runs everywhere",
            Self::JavaScript => "The language of the web. Runs everywhere",
            Self::TypeScript => "JavaScript with types, for more help from code editors",
            Self::CSharp => {
                "With types, and fast on computers. In browsers, the game gets larger with it"
            }
            Self::Nodes => "Connected with the mouse, without writing code",
        }
    }

    /// `None` if a preset has scripts of this kind, else why not.
    pub fn problem(self, game: Game) -> Option<&'static str> {
        match (self, game) {
            (_, Game::Empty) => {
                Some("An empty project has no scripts. Add them later in any language.")
            }
            (Self::Lua | Self::JavaScript | Self::TypeScript | Self::CSharp, _) => None,
            (Self::Nodes, Game::Platformer) => None,
            (Self::Nodes, _) => {
                Some("Only Jump and run is ready-made with nodes. The other games come with code.")
            }
        }
    }
}

/// Everything that is chosen for a new project.
#[derive(Debug, Clone, PartialEq)]
pub struct Recipe {
    pub name: String,
    pub kind: Kind,
    pub platforms: Vec<Platform>,
    pub game: Game,
    /// `None` where no camera can be chosen.
    pub camera: Option<Camera>,
    /// The one that a game with both cameras starts with, and `None` for others.
    pub default_camera: Option<Camera>,
    /// `None` where no angle can be chosen.
    pub angle: Option<Angle>,
    pub language: Language,
}

impl Recipe {
    pub fn new(name: &str, kind: Kind, game: Game) -> Self {
        let (camera, angle) = game.usual(kind);
        let both = camera == Some(Camera::Both);
        Self {
            default_camera: both.then(|| game.starts_with()),
            name: name.into(),
            kind,
            platforms: vec![Platform::Desktop],
            game,
            camera,
            angle,
            language: Language::Lua,
        }
    }

    /// Whether the world is flat, and not only looks like it at the start.
    pub fn two_d(&self) -> bool {
        self.kind == Kind::TwoD && self.game != Game::Hybrid
    }

    pub fn has(&self, platform: Platform) -> bool {
        self.platforms.contains(&platform)
    }

    pub fn cameras(&self) -> Vec<Camera> {
        let fits = |camera: &Camera| camera.problem(self.kind, self.game).is_none();
        Camera::ALL.into_iter().filter(fits).collect()
    }

    pub fn angles(&self) -> Vec<Angle> {
        let fits = |angle: &Angle| angle.problem(self.kind, self.game, self.camera).is_none();
        Angle::ALL.into_iter().filter(fits).collect()
    }

    /// `None` if this project can have scripts of this kind, else why not.
    pub fn language_problem(&self, language: Language) -> Option<&'static str> {
        language.problem(self.game)
    }

    /// The usual camera and angle of the game, after the kind or game changed.
    pub fn reset_view(&mut self) {
        (self.camera, self.angle) = self.game.usual(self.kind);
        self.default_camera = None;
        self.settle_default();
    }

    /// The camera that the game starts with.
    pub fn first_camera(&self) -> Option<Camera> {
        match self.camera {
            Some(Camera::Both) => Some(self.default_camera.unwrap_or(self.game.starts_with())),
            other => other,
        }
    }

    pub(crate) fn settle_default(&mut self) {
        let chosen = self
            .default_camera
            .filter(|camera| Camera::ONES.contains(camera));
        let both = self.camera == Some(Camera::Both);
        self.default_camera = both.then(|| chosen.unwrap_or(self.game.starts_with()));
    }

    /// Replaces choices that do not fit the others, after one of them changed.
    /// What still fits is kept.
    pub fn settle(&mut self) {
        let cameras = self.cameras();
        if !self.camera.is_some_and(|camera| cameras.contains(&camera)) {
            let usual = self.game.usual(self.kind).0;
            self.camera = usual.or(cameras.first().copied());
        }
        self.settle_default();
        let angles = self.angles();
        if !self.angle.is_some_and(|angle| angles.contains(&angle)) {
            let usual = self.game.usual(self.kind).1;
            let usual = usual.filter(|angle| angles.contains(angle));
            self.angle = usual.or(angles.first().copied());
        }
        if self.language_problem(self.language).is_some() {
            self.language = Language::Lua;
        }
        if self.platforms.is_empty() {
            self.platforms.push(Platform::Desktop);
        }
    }

    /// Why no project can be made from this, if so.
    pub fn problem(&self) -> Option<String> {
        let mut settled = self.clone();
        settled.settle();
        if settled.camera != self.camera || settled.angle != self.angle {
            return Some("this camera and angle do not fit the game".into());
        }
        if settled.language != self.language {
            return self
                .language_problem(self.language)
                .map(|why| why.trim_end_matches('.').to_string());
        }
        self.platforms
            .is_empty()
            .then(|| "choose at least one platform".into())
    }

    /// Every project that can be chosen, for one platform.
    pub fn all(platform: Platform) -> Vec<Self> {
        let mut all = Vec::new();
        for kind in Kind::ALL {
            for game in Game::ALL {
                let mut recipe = Self::new(game.label(), kind, game);
                recipe.platforms = vec![platform];
                let cameras = recipe.cameras();
                let cameras: Vec<_> = match cameras.is_empty() {
                    true => vec![None],
                    false => cameras.into_iter().map(Some).collect(),
                };
                for camera in cameras {
                    recipe.camera = camera;
                    recipe.settle_default();
                    let angles = recipe.angles();
                    let angles: Vec<_> = match angles.is_empty() {
                        true => vec![None],
                        false => angles.into_iter().map(Some).collect(),
                    };
                    for angle in angles {
                        recipe.angle = angle;
                        all.push(recipe.clone());
                    }
                    if game == Game::Hybrid && kind == Kind::ThreeD {
                        // Looks the same from every angle.
                        let mut first = recipe.clone();
                        first.default_camera = Some(Camera::FirstPerson);
                        first.angle = game.usual(kind).1;
                        all.push(first);
                    }
                }
            }
        }
        all
    }

    /// A short name for files and lists, such as `3d-kart-both-free`.
    pub fn slug(&self) -> String {
        let mut parts = vec![self.kind.label().to_lowercase()];
        parts.push(self.game.label().to_lowercase().replace(' ', "-"));
        // Where there are always both, only the one at the start differs.
        let camera = match self.game {
            Game::Hybrid => self.first_camera(),
            _ => self.camera,
        };
        parts.extend(camera.map(|camera| camera.label().to_lowercase().replace(' ', "-")));
        parts.extend(self.angle.map(|angle| angle.label().to_lowercase()));
        parts.join("-")
    }

    /// The same with only the camera that it starts with, because that is what one
    /// sees first.
    pub fn at_the_start(&self) -> Self {
        let mut start = self.clone();
        if self.game == Game::Hybrid {
            if self.first_camera() == Some(Camera::FirstPerson) {
                start.angle = self.game.usual(self.kind).1;
            }
            return start;
        }
        start.camera = self.first_camera();
        start.default_camera = None;
        if start.camera == Some(Camera::FirstPerson) {
            start.angle = None;
        }
        start
    }
}
