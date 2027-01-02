//! Draws textures beside the editor, so that its window never waits.

use std::collections::VecDeque;
use std::io::Cursor;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};

use image::{ExtendedColorType, ImageEncoder};
use real_textures::{ball, Ball, Drawn, Look, TextureKind, TextureRecipe};

/// Previews are drawn this large at first, and sharper when nothing else is to be done.
const QUICK: u32 = 384;
const SHARP: u32 = 1024;
/// Balls in lists.
pub const SMALL: u32 = 176;
const SMALL_IMAGE: u32 = 256;

/// One of the images of a texture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Color,
    Normal,
    Surface,
    Height,
    Glow,
}

impl Part {
    /// The file in the project, for a texture of this name.
    pub fn file(self, name: &str, look: Look) -> String {
        // Images whose name ends like this keep their hard pixels.
        let (before, after) = match look {
            Look::PixelArt => ("_pixel", "_pixel"),
            _ => ("", ""),
        };
        match self {
            Self::Color => format!("images/{name}{before}.png"),
            Self::Normal => format!("images/{name}{before}_normal.png"),
            Self::Surface => format!("images/{name}_surface{after}.png"),
            Self::Height => format!("images/{name}_height{after}.png"),
            Self::Glow => format!("images/{name}_glow{after}.png"),
        }
    }
}

/// Images in their full size, ready to be written.
pub struct Finished {
    pub recipe: TextureRecipe,
    pub files: Vec<(Part, Vec<u8>)>,
    /// How deep the height goes, in widths of the image.
    pub depth: f32,
}

impl Finished {
    pub fn of(recipe: &TextureRecipe, drawn: &Drawn) -> Result<Self, String> {
        let mut parts = vec![
            (Part::Color, &drawn.color),
            (Part::Normal, &drawn.normal),
            (Part::Surface, &drawn.surface),
        ];
        // Depth made of squares tears at their edges.
        if recipe.look != Look::PixelArt {
            parts.push((Part::Height, &drawn.height));
        }
        if let Some(glow) = &drawn.glow {
            parts.push((Part::Glow, glow));
        }
        let files = std::thread::scope(|scope| {
            let work: Vec<_> = parts
                .into_iter()
                .map(|(part, pixels)| (part, scope.spawn(move || png(pixels, drawn.size))))
                .collect();
            let done = work.into_iter().map(|(part, work)| {
                let bytes = work.join().map_err(|_| "an image could not be packed")?;
                Ok((part, bytes?))
            });
            done.collect::<Result<Vec<_>, String>>()
        })?;
        Ok(Self {
            recipe: recipe.clone(),
            files,
            depth: drawn.depth,
        })
    }
}

/// Packs four bytes for each pixel as a file without holes.
fn png(pixels: &[u8], size: u32) -> Result<Vec<u8>, String> {
    let plain: Vec<u8> = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|pixel| [pixel[0], pixel[1], pixel[2]])
        .collect();
    let mut bytes = Vec::new();
    image::codecs::png::PngEncoder::new(Cursor::new(&mut bytes))
        .write_image(&plain, size, size, ExtendedColorType::Rgb8)
        .map_err(|error| error.to_string())?;
    Ok(bytes)
}

/// What the window shows large.
pub struct Preview {
    pub recipe: TextureRecipe,
    pub drawn: Arc<Drawn>,
    pub ball: Vec<u8>,
    pub ball_size: u32,
}

pub enum News {
    Preview(Box<Preview>),
    Kind(TextureKind, Look, Vec<u8>),
    /// A variation, by the number of the order and its seed.
    Seed(u64, u32, Vec<u8>),
    Whole(Result<Box<Finished>, String>),
}

#[derive(Default)]
struct Wanted {
    whole: Option<TextureRecipe>,
    preview: Option<(TextureRecipe, Ball)>,
    /// The same as the last preview, in more detail.
    sharper: Option<(TextureRecipe, Ball)>,
    seeds: VecDeque<(u64, TextureRecipe)>,
    kinds: VecDeque<(TextureKind, Look)>,
    busy: bool,
    ends: bool,
}

type Shared = Arc<(Mutex<Wanted>, Condvar)>;

pub struct Worker {
    shared: Shared,
    news: Receiver<News>,
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.want(|wanted| wanted.ends = true);
    }
}

impl Worker {
    pub fn start() -> Self {
        let shared = Shared::default();
        let (outbox, news) = channel();
        let inbox = shared.clone();
        std::thread::spawn(move || work(&inbox, &outbox));
        Self { shared, news }
    }

    fn want<R>(&self, change: impl FnOnce(&mut Wanted) -> R) -> R {
        let mut wanted = self.shared.0.lock().unwrap_or_else(|bad| bad.into_inner());
        let result = change(&mut wanted);
        self.shared.1.notify_one();
        result
    }

    /// Takes the place of the preview that was ordered before.
    pub fn preview(&self, recipe: TextureRecipe, how: Ball) {
        self.want(|wanted| {
            wanted.sharper = None;
            wanted.preview = Some((recipe, how));
        });
    }

    pub fn whole(&self, recipe: TextureRecipe) {
        self.want(|wanted| wanted.whole = Some(recipe));
    }

    pub fn seeds(&self, number: u64, recipes: Vec<TextureRecipe>) {
        self.want(|wanted| {
            wanted.seeds = recipes.into_iter().map(|recipe| (number, recipe)).collect();
        });
    }

    pub fn kinds(&self, kinds: Vec<TextureKind>, look: Look) {
        self.want(|wanted| wanted.kinds = kinds.into_iter().map(|kind| (kind, look)).collect());
    }

    pub fn is_busy(&self) -> bool {
        self.want(|wanted| {
            wanted.busy
                || wanted.whole.is_some()
                || wanted.preview.is_some()
                || wanted.sharper.is_some()
                || !wanted.seeds.is_empty()
                || !wanted.kinds.is_empty()
        })
    }

    pub fn news(&self) -> Option<News> {
        self.news.try_recv().ok()
    }
}

enum Task {
    Whole(TextureRecipe),
    Preview(TextureRecipe, Ball, u32),
    Seed(u64, TextureRecipe),
    Kind(TextureKind, Look),
}

impl Wanted {
    /// What somebody waits for comes first.
    fn next(&mut self) -> Option<Task> {
        if let Some(recipe) = self.whole.take() {
            return Some(Task::Whole(recipe));
        }
        if let Some((recipe, how)) = self.preview.take() {
            self.sharper = Some((recipe.clone(), how));
            return Some(Task::Preview(recipe, how, QUICK));
        }
        if let Some((number, recipe)) = self.seeds.pop_front() {
            return Some(Task::Seed(number, recipe));
        }
        if let Some((recipe, how)) = self.sharper.take() {
            return Some(Task::Preview(recipe, how, SHARP));
        }
        let (kind, look) = self.kinds.pop_front()?;
        Some(Task::Kind(kind, look))
    }
}

fn work(shared: &Shared, outbox: &Sender<News>) {
    // What was drawn last, by its size: turning the light needs no new images.
    let mut last: [Option<(TextureRecipe, Arc<Drawn>)>; 2] = [None, None];
    loop {
        let task = {
            let mut wanted = shared.0.lock().unwrap_or_else(|bad| bad.into_inner());
            wanted.busy = false;
            loop {
                if wanted.ends {
                    return;
                }
                if let Some(task) = wanted.next() {
                    wanted.busy = true;
                    break task;
                }
                wanted = shared.1.wait(wanted).unwrap_or_else(|bad| bad.into_inner());
            }
        };
        let news = match task {
            Task::Whole(recipe) => {
                let recipe = recipe.tidy();
                News::Whole(Finished::of(&recipe, &recipe.draw()).map(Box::new))
            }
            Task::Preview(recipe, how, size) => {
                let small = recipe.tidy().small(size);
                let place = &mut last[usize::from(size == SHARP)];
                let drawn = match place {
                    Some((known, drawn)) if *known == small => drawn.clone(),
                    _ => {
                        let drawn = Arc::new(small.draw());
                        *place = Some((small, drawn.clone()));
                        drawn
                    }
                };
                News::Preview(Box::new(Preview {
                    ball: ball(&drawn, &how),
                    ball_size: how.size,
                    recipe,
                    drawn,
                }))
            }
            Task::Seed(number, recipe) => {
                News::Seed(number, recipe.seed, small_ball(&recipe.small(SMALL_IMAGE)))
            }
            Task::Kind(kind, look) => {
                let recipe = TextureRecipe::new(kind, look).small(SMALL_IMAGE);
                News::Kind(kind, look, small_ball(&recipe))
            }
        };
        if outbox.send(news).is_err() {
            return;
        }
    }
}

fn small_ball(recipe: &TextureRecipe) -> Vec<u8> {
    let how = Ball {
        size: SMALL,
        relief: Ball::relief_of(recipe.look),
        repeat: 1.6,
        ..Ball::default()
    };
    ball(&recipe.draw(), &how)
}
