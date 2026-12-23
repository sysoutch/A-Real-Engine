//! Makes pictures on a thread of its own, with a renderer of its own, so that
//! the editor never waits for them.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::Duration;

use real_runtime::Project;
use real_sprites::{fingerprint, Pictures, SpriteRecipe, Studio};

/// Without work for this long, it gives the graphics card's memory back.
const REST_AFTER: Duration = Duration::from_secs(60);

/// Finished pictures, and the fingerprint of what they were made from.
#[derive(Debug, Clone)]
pub struct Finished {
    pub pictures: Pictures,
    pub from: u64,
}

pub enum News {
    /// So many photographs of so many are done.
    Progress(u32, u32),
    Done(Result<Box<Finished>, String>),
}

struct Order {
    number: u64,
    recipe: SpriteRecipe,
    project: Project,
}

pub struct Worker {
    orders: Sender<Order>,
    news: Receiver<(u64, News)>,
    /// The number of the newest order. All others are not worth finishing.
    newest: Arc<AtomicU64>,
}

impl Worker {
    pub fn start() -> Self {
        let (orders, inbox) = channel::<Order>();
        let (outbox, news) = channel();
        let newest = Arc::new(AtomicU64::new(0));
        let wanted = newest.clone();
        std::thread::spawn(move || {
            let mut studio = None;
            loop {
                let order = match inbox.recv_timeout(REST_AFTER) {
                    Ok(order) => order,
                    Err(RecvTimeoutError::Timeout) => {
                        studio = None;
                        continue;
                    }
                    Err(RecvTimeoutError::Disconnected) => return,
                };
                let is_wanted = || wanted.load(Ordering::Relaxed) == order.number;
                if !is_wanted() {
                    continue;
                }
                let work = || {
                    make(&mut studio, &order, &mut |done, all| {
                        let news = News::Progress(done, all);
                        is_wanted() && outbox.send((order.number, news)).is_ok()
                    })
                };
                // A model that breaks something does not end the editor.
                let made = catch_unwind(AssertUnwindSafe(work)).unwrap_or_else(|_| {
                    studio = None;
                    Err("The pictures could not be made: the renderer gave up. The console says more.".into())
                });
                let news = match made {
                    Ok(None) => continue,
                    Ok(Some(finished)) => News::Done(Ok(Box::new(finished))),
                    Err(problem) => News::Done(Err(problem)),
                };
                if outbox.send((order.number, news)).is_err() {
                    return;
                }
            }
        });
        Self {
            orders,
            news,
            newest,
        }
    }

    /// Starts to make pictures. What was ordered before is given up.
    pub fn order(&self, recipe: SpriteRecipe, project: Project) {
        let number = self.newest.fetch_add(1, Ordering::Relaxed) + 1;
        let order = Order {
            number,
            recipe,
            project,
        };
        self.orders.send(order).ok();
    }

    /// What there is to say about the newest order.
    pub fn news(&self) -> Option<News> {
        let newest = self.newest.load(Ordering::Relaxed);
        loop {
            let (number, news) = self.news.try_recv().ok()?;
            if number == newest {
                return Some(news);
            }
        }
    }
}

fn make(
    studio: &mut Option<Studio>,
    order: &Order,
    progress: &mut dyn FnMut(u32, u32) -> bool,
) -> Result<Option<Finished>, String> {
    let Order {
        recipe, project, ..
    } = order;
    recipe.check()?;
    let model = project.read(&recipe.model).map_err(|error| {
        format!(
            "The model {} cannot be read: {error}. Choose another one.",
            recipe.model
        )
    })?;
    if studio.is_none() {
        *studio = Some(Studio::open()?);
    }
    let studio = studio.as_mut().expect("it was just opened");
    let from = recipe.fingerprint(fingerprint(&[&model]));
    let pictures = studio.make(recipe, &model, progress)?;
    Ok(pictures.map(|pictures| Finished { pictures, from }))
}
