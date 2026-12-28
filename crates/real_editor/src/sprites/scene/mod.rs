//! Turns a whole 3D scene into fake 3D: finds out what is in it, takes the pictures of
//! each kind of thing once, and lets every object show them. The objects stay in the
//! scene with everything they do, so the way back is as short.

mod plan;
mod window;

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use bevy_ecs::change_detection::Tick;
use real_engine::prelude::*;
use real_runtime::Fake3d;
use real_scene::RawValue;
use real_sprites::{Looks, Pictures, Show, SpriteRecipe, Take, Views, MOST_PICTURES};

pub use plan::{Choice, Group};
pub use window::show;

use super::{copy_of, first_take, prefab_of, Finished, Job, Purpose, State};
use crate::document::Id;
use crate::workspace::{file_label, safe_name, Dialog, Workspace};

/// The component that says which sprite an object shows.
const FAKE: &str = "Fake3d";
/// Images of all pictures are at most this large.
const SHEET: f32 = 4096.0;
/// How far from above the highest pictures are.
const HIGHEST: f32 = 60.0;
/// A pixel of pixel art is as large as this many of the smooth pictures.
const COARSE: f32 = 4.0;
/// Sides and heights, the best first. The first that leaves enough room for the
/// animations is used.
const VIEWS: [(u32, u32); 6] = [(24, 3), (16, 3), (16, 2), (12, 2), (8, 2), (8, 1)];
/// The same for what changes at once: large steps between the heights would look as if
/// things fell over.
const HARD_VIEWS: [(u32, u32); 6] = [(24, 5), (16, 5), (16, 4), (12, 4), (8, 4), (8, 3)];
const OLD_SIDES: u32 = 8;
/// From this many meters on, things get all the pixels of the chosen size.
const FULL_SIZE: f32 = 3.0;
const LEAST_SHARE: f32 = 0.4;
/// What a pixel of the box around the object takes on the graphics card, in bytes, with
/// the room between the pictures. Smooth pictures are kept in blocks there: a byte for
/// the color, as much for the surface that light falls on, and a third for smaller copies.
const SMOOTH_BYTES: f32 = 4.0;
/// Pixel art is kept exactly, without smaller copies.
const EXACT_BYTES: f32 = 12.0;
/// In how many steps things get twice as large in old games.
const OLD_SIZE_STEPS: u32 = 6;
/// An animation needs this many pictures to look like one.
const FEWEST: u32 = 4;
/// More bytes of pictures than this are too many for most phones and browsers.
pub const HEAVY: u64 = 256 * 1024 * 1024;
/// Pictures of a drawn scene before its costs are read.
const SETTLED: u32 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FakeLook {
    /// Goes softly from side to side. Pixel art is there too, for games that change
    /// their style.
    #[default]
    Smooth,
    PixelArt,
    /// Pixel art from few sides, which gets larger in steps.
    OldGames,
}

impl FakeLook {
    pub const ALL: [Self; 3] = [Self::Smooth, Self::PixelArt, Self::OldGames];

    pub fn label(self) -> &'static str {
        match self {
            Self::Smooth => "Smooth",
            Self::PixelArt => "Pixel art",
            Self::OldGames => "Old games",
        }
    }
}

/// How large one picture is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sharpness {
    Small,
    #[default]
    Medium,
    Large,
}

impl Sharpness {
    pub const ALL: [Self; 3] = [Self::Small, Self::Medium, Self::Large];

    pub fn label(self) -> &'static str {
        match self {
            Self::Small => "Small",
            Self::Medium => "Medium",
            Self::Large => "Large",
        }
    }

    /// From one corner of the object to the opposite one.
    pub fn pixels(self) -> f32 {
        match self {
            Self::Small => 128.0,
            Self::Medium => 224.0,
            Self::Large => 384.0,
        }
    }
}

/// What it costs to draw the scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Cost {
    pub triangles: u64,
    pub draws: u32,
    /// In bytes.
    pub images: u64,
}

/// A group whose pictures are there.
struct Made {
    group: usize,
    file: String,
    /// Where the object is from the middle of its picture.
    origin: Vec2,
}

/// Pictures that are being taken.
struct Work {
    next: usize,
    made: Vec<Made>,
    problems: Vec<String>,
}

/// The scene as things that can become fake 3D, and what is being done with them.
pub struct Whole {
    /// The scene that this is about.
    scene: String,
    pub groups: Vec<Group>,
    look: FakeLook,
    pub sharpness: Sharpness,
    work: Option<Work>,
    pub problems: Vec<String>,
    /// As 3D, and as fake 3D.
    pub cost: [Option<Cost>; 2],
    /// What is drawn now, and since how many pictures.
    settled: (bool, u32),
    /// When the last picture was counted, so that none counts twice.
    counted: Option<Tick>,
    pub search: String,
}

impl Whole {
    pub fn look(&self) -> FakeLook {
        self.look
    }

    /// Also suggests what fits to that look.
    pub fn set_look(&mut self, look: FakeLook) {
        self.look = look;
        self.groups.iter_mut().for_each(|group| group.suit(look));
    }

    pub fn is_working(&self) -> bool {
        self.work.is_some()
    }

    /// Groups that are done and all there are to do.
    pub fn progress(&self) -> (usize, usize) {
        let all = self.groups.iter().filter(|g| g.choice != Choice::Stay);
        let done = self.work.as_ref().map_or(0, |work| {
            let done = self.groups[..work.next].iter();
            done.filter(|group| group.choice != Choice::Stay).count()
        });
        (done, all.count())
    }

    /// About how many bytes the pictures will take on the graphics card.
    pub fn expected(&self) -> u64 {
        let groups = self.groups.iter();
        let groups = groups.filter(|group| group.choice != Choice::Stay);
        let bytes = groups.map(|group| {
            let takes = group.used.iter().take(super::FIRST_TAKES);
            let takes = takes.map(|name| first_take(name, 1.0)).collect();
            let recipe = recipe_for(group, "", takes, self.look, self.sharpness);
            let (per_meter, bytes) = match self.look {
                FakeLook::Smooth => (recipe.pixels_per_meter, SMOOTH_BYTES),
                _ => (recipe.pixel_art.pixels_per_meter, EXACT_BYTES),
            };
            let wide = group.size.x.hypot(group.size.z);
            let area = wide * wide.hypot(group.size.y) * (per_meter as f32).powi(2);
            (recipe.count() as f32 * area * bytes) as u64
        });
        bytes.sum()
    }

    /// Objects that become fake 3D, and those that stay as they are.
    pub fn counts(&self) -> (usize, usize) {
        let count = |stays: bool| {
            let groups = self.groups.iter();
            let groups = groups.filter(|group| (group.choice == Choice::Stay) == stays);
            groups.map(|group| group.things.len()).sum()
        };
        (count(false), count(true))
    }
}

/// How many pictures of an animated object there may be from each view.
fn poses(views: (u32, u32)) -> u32 {
    MOST_PICTURES / (views.0 * views.1)
}

/// Fits the animations into so many pictures. What does not fit is left out.
fn fit(takes: &mut Vec<Take>, room: u32) {
    takes.truncate((room / FEWEST).max(1) as usize);
    let each = room / takes.len().max(1) as u32;
    for take in takes {
        take.pictures = take.pictures.min(each).max(1);
    }
}

/// Small things need fewer pixels to look as sharp as large ones beside them. Those that
/// move are looked at more.
fn share_of_pixels(group: &Group) -> f32 {
    match group.used.is_empty() {
        true => (group.meters / FULL_SIZE).sqrt().clamp(LEAST_SHARE, 1.0),
        false => 1.0,
    }
}

/// How the pictures of a group are taken.
fn recipe_for(
    group: &Group,
    model: &str,
    takes: Vec<Take>,
    look: FakeLook,
    sharpness: Sharpness,
) -> SpriteRecipe {
    let mut recipe = SpriteRecipe {
        model: model.into(),
        looks: match look {
            FakeLook::Smooth => Looks::Both,
            _ => Looks::PixelArt,
        },
        // The lights of the scene do that.
        shade: 0.0,
        by_itself: true,
        ..Default::default()
    };
    if group.choice == Choice::Flat {
        recipe.turn = (-group.seen_from).rem_euclid(360.0).round();
    } else {
        let is_enough = |views: &&(u32, u32)| {
            let wanted = takes.len().min(4) as u32 * 8;
            poses(**views) >= wanted.max(1)
        };
        let all = match look {
            FakeLook::Smooth => VIEWS,
            _ => HARD_VIEWS,
        };
        let mut fitting = all
            .iter()
            .filter(|views| look != FakeLook::OldGames || views.0 == OLD_SIDES);
        let (sides, heights) = *fitting.find(is_enough).unwrap_or(&all[all.len() - 1]);
        let mut takes = takes;
        if !takes.is_empty() {
            fit(&mut takes, poses((sides, heights)));
            recipe.show = Show::Animations(takes);
        }
        recipe.set_views(Some(Views {
            sides,
            heights,
            highest: HIGHEST,
            mirrored: false,
        }));
    }
    // All pictures have to fit into one image.
    let columns = (recipe.count() as f32).sqrt().ceil();
    let pixels = (sharpness.pixels() * share_of_pixels(group)).min(SHEET / columns * 0.9);
    let across = group.size.length().max(0.05);
    let per_meter = |pixels: f32| ((pixels / across).round() as u32).clamp(1, 1024);
    recipe.pixels_per_meter = per_meter(pixels);
    recipe.pixel_art.pixels_per_meter = per_meter(pixels / COARSE);
    recipe
}

/// What an object needs to show its sprite.
fn fake_for(
    group: &Group,
    thing: &plan::Thing,
    file: &str,
    origin: Vec2,
    look: FakeLook,
) -> Fake3d {
    let mut fake = Fake3d {
        sprite: prefab_of(file),
        with_inside: group.with_inside,
        hard_turns: look != FakeLook::Smooth,
        size_steps: match look {
            FakeLook::OldGames => OLD_SIZE_STEPS,
            _ => 0,
        },
        turned: thing.turned,
        scale: thing.scale,
        ..Default::default()
    };
    if group.choice == Choice::Flat {
        // A single picture has its own middle, not that of the object.
        let large = thing.matrix.transform_vector3(Vec3::Y).length();
        let up = Vec3::NEG_Y * origin.y * large * thing.taller;
        fake.offset = thing.matrix.inverse().transform_vector3(up);
    }
    fake
}

impl Workspace {
    /// What an object shows instead of its model.
    pub fn fake_of(&self, id: Id) -> Option<Fake3d> {
        let text = self.document.get(id)?.components.get(FAKE)?;
        text.into_rust().ok()
    }

    fn all_fakes(&self) -> Vec<Id> {
        let ids = self.document.ids().iter().copied();
        ids.filter(|id| {
            let node = self.document.get(*id);
            node.is_some_and(|node| node.components.contains_key(FAKE))
        })
        .collect()
    }

    /// Whether something in the scene has a fake 3D version.
    pub fn has_fakes(&self) -> bool {
        !self.all_fakes().is_empty()
    }

    pub fn fake_scene(&self) -> Option<&Whole> {
        self.sprites.whole.as_ref()
    }

    pub fn fake_scene_mut(&mut self) -> Option<&mut Whole> {
        self.sprites.whole.as_mut()
    }

    /// Looks at what the scene is made of.
    pub fn plan_fake_scene(&mut self) -> Result<(), String> {
        if self.play.is_some() {
            return Err("Stop the game first".into());
        }
        if self.prefab().is_some() {
            return Err("Go back to the scene first, a prefab is being edited".into());
        }
        if self.sprites.whole.as_ref().is_some_and(Whole::is_working) {
            return Ok(());
        }
        self.refresh();
        let groups = plan::groups(self);
        let before = self.sprites.whole.take();
        let before = before.filter(|before| before.scene == self.scene_name);
        let (look, sharpness) = before
            .as_ref()
            .map_or(Default::default(), |old| (old.look, old.sharpness));
        let is_first = before.is_none();
        let mut whole = Whole {
            scene: self.scene_name.clone(),
            groups,
            look,
            sharpness,
            work: None,
            problems: Vec::new(),
            cost: before.map_or([None; 2], |before| before.cost),
            settled: (false, 0),
            counted: None,
            search: String::new(),
        };
        whole.set_look(look);
        if is_first && whole.expected() > HEAVY {
            whole.sharpness = Sharpness::Small;
        }
        self.sprites.whole = Some(whole);
        Ok(())
    }

    pub fn open_fake_scene(&mut self) {
        match self.plan_fake_scene() {
            Ok(()) => self.dialog = Some(Dialog::FakeScene),
            Err(problem) => self.say(problem),
        }
    }

    pub fn shows_fake_3d(&self) -> bool {
        self.live.app.world.resource::<Fake3dShown>().0
    }

    /// Shows the scene in the editor as fake 3D or as it is.
    pub fn show_fake_3d(&mut self, on: bool) {
        self.live.app.world.resource_mut::<Fake3dShown>().0 = on;
    }

    /// Begins to take the pictures of everything that becomes fake 3D.
    pub fn start_fake_scene(&mut self) -> Result<(), String> {
        let whole = self.sprites.whole.as_mut();
        let whole = whole.ok_or("Look at the scene first")?;
        if whole.is_working() {
            return Err("The pictures are being taken already".into());
        }
        whole.problems.clear();
        whole.work = Some(Work {
            next: 0,
            made: Vec::new(),
            problems: Vec::new(),
        });
        Ok(())
    }

    /// Stops without changing the scene. Pictures that are done stay in the project.
    pub fn stop_fake_scene(&mut self) {
        if let Some(whole) = &mut self.sprites.whole {
            whole.work = None;
        }
        let job = self.sprites.job.as_ref();
        if job.is_some_and(|job| job.purpose == Purpose::Scene) {
            self.sprites.job = None;
        }
    }

    pub(super) fn is_faking(&self) -> bool {
        self.sprites.whole.as_ref().is_some_and(Whole::is_working)
    }

    /// Goes on with the next group. Called for every picture of the editor.
    pub(super) fn follow_fake_scene(&mut self) {
        self.read_cost();
        let Some(whole) = &self.sprites.whole else {
            return;
        };
        if whole.scene != self.scene_name {
            self.stop_fake_scene();
            self.sprites.whole = None;
            return;
        }
        if self.play.is_some() || self.prefab().is_some() || self.sprites.job.is_some() {
            return;
        }
        let Some(work) = &whole.work else {
            return;
        };
        let index = work.next;
        let Some(group) = whole.groups.get(index).cloned() else {
            self.use_fakes();
            return;
        };
        let (look, sharpness) = (whole.look, whole.sharpness);
        if group.choice == Choice::Stay {
            self.next_group(None);
            return;
        }
        match self.recipe_of_group(&group, look, sharpness) {
            Ok((file, _)) if self.is_ready(&file, group.choice) => {
                self.next_group(Some(Ok((file, Vec2::ZERO))));
            }
            Ok((file, recipe)) => {
                let job = Job {
                    file,
                    recipe,
                    purpose: Purpose::Scene,
                    done: 0,
                    all: 0,
                };
                self.sprites.order(job, &self.project, self.setup);
            }
            Err(problem) => self.next_group(Some(Err(problem))),
        }
    }

    /// Whether the pictures are there already. A single one has to be taken again to
    /// know where its middle is.
    fn is_ready(&self, file: &str, choice: Choice) -> bool {
        choice == Choice::Around
            && self.sprite_state(file) == Some(&State::Fresh)
            && self.project.path(&prefab_of(file)).is_file()
    }

    fn next_group(&mut self, made: Option<Result<(String, Vec2), String>>) {
        let Some(whole) = &mut self.sprites.whole else {
            return;
        };
        let Some(work) = &mut whole.work else {
            return;
        };
        let group = work.next;
        work.next += 1;
        match made {
            Some(Ok((file, origin))) => work.made.push(Made {
                group,
                file,
                origin,
            }),
            Some(Err(problem)) => {
                let name = &whole.groups[group].name;
                log::error!("{name} stays 3D: {problem}");
                work.problems.push(format!("{name} stays 3D: {problem}"));
            }
            None => {}
        }
    }

    pub(super) fn take_scene_pictures(
        &mut self,
        file: String,
        result: Result<Box<Finished>, String>,
    ) {
        let written = result.and_then(|finished| {
            let written = self.write_sprite(&file, &finished, false);
            written.map_err(|refused| refused.to_string())?;
            let Pictures { origin, .. } = finished.pictures;
            Ok((file, origin))
        });
        self.next_group(Some(written));
    }

    /// Writes the recipe for a group: into the file that its objects use already, into
    /// one that says the same, or into a new one.
    fn recipe_of_group(
        &mut self,
        group: &Group,
        look: FakeLook,
        sharpness: Sharpness,
    ) -> Result<(String, SpriteRecipe), String> {
        let text = group.scene.to_ron().map_err(|error| error.to_string())?;
        let ids: BTreeSet<Id> = group.things.iter().map(|thing| thing.id).collect();
        let others: BTreeSet<String> = self
            .all_fakes()
            .into_iter()
            .filter(|id| !ids.contains(id))
            .filter_map(|id| Some(self.fake_of(id)?.sprite))
            .collect();
        // One that another kind of thing shows too cannot be changed.
        let is_ours = |file: &String| {
            let prefab = prefab_of(file);
            !others.contains(&prefab)
                && ids
                    .iter()
                    .any(|id| self.fake_of(*id).is_some_and(|fake| fake.sprite == prefab))
        };
        let ours = self.known_sprites().keys().find(|file| is_ours(file));
        let ours = ours.cloned();
        let is_copy = |file: &str| {
            let there = std::fs::read_to_string(self.project.path(&copy_of(file)));
            there.is_ok_and(|there| there == text)
        };
        let same = self.known_sprites().iter().find(|(file, known)| {
            let Ok(recipe) = &known.recipe else {
                return false;
            };
            let shows = match &group.same {
                Some(same) => recipe.model == *same,
                None => recipe.model == copy_of(file) && is_copy(file),
            };
            shows && {
                let takes = self.takes_of(group, &recipe.model);
                let wanted = recipe_for(group, &recipe.model, takes, look, sharpness);
                SpriteRecipe {
                    made: None,
                    ..recipe.clone()
                } == wanted
            }
        });
        let same = same.map(|(file, _)| file.clone());
        let file = match same.or(ours) {
            Some(file) => file,
            None => self.free_sprite(&safe_name(&group.name, "sprite")),
        };
        let model = match &group.same {
            Some(same) => {
                self.write_parts(&group.scene, &text)?;
                same.clone()
            }
            None if is_copy(&file) => copy_of(&file),
            None => {
                let copy = self.write_copy(&file, &group.scene)?;
                // Two writes within one tick of the clock look like one.
                self.stamps.remove(&copy);
                copy
            }
        };
        self.refresh();
        let takes = self.takes_of(group, &model);
        let mut recipe = recipe_for(group, &model, takes, look, sharpness);
        recipe.check()?;
        let known = self.known_sprites().get(&file);
        let known = known.and_then(|known| known.recipe.as_ref().ok());
        recipe.made = known.and_then(|known| known.made.clone());
        if known != Some(&recipe) {
            self.project.write(&file, recipe.to_ron()?)?;
            self.stamps.remove(&file);
            self.refresh();
        }
        Ok((file, recipe))
    }

    /// The animations that the objects of a group show, those they begin with first.
    fn takes_of(&self, group: &Group, model: &str) -> Vec<Take> {
        if group.used.is_empty() || group.choice == Choice::Flat {
            return Vec::new();
        }
        let is_used = |name: &str| group.used.iter().any(|used| used == name);
        let mut all = self.animations_of(model);
        all.retain(|(name, _)| !super::is_own_movement(name));
        all.sort_by_key(|(name, _)| !is_used(name));
        let all = all.iter().take(super::FIRST_TAKES);
        all.map(|(name, seconds)| first_take(name, *seconds))
            .collect()
    }

    /// Lets the objects show their sprites, as one step that can be undone.
    fn use_fakes(&mut self) {
        let Some(whole) = &mut self.sprites.whole else {
            return;
        };
        let Some(work) = whole.work.take() else {
            return;
        };
        whole.problems = work.problems;
        let look = whole.look;
        let groups = whole.groups.clone();
        self.commit();
        let mut changed = 0;
        for (index, group) in groups.iter().enumerate() {
            let made = work.made.iter().find(|made| made.group == index);
            for thing in &group.things {
                let fake = match made {
                    Some(made) => Some(fake_for(group, thing, &made.file, made.origin, look)),
                    // Remembers that somebody wants this one in 3D.
                    None if group.choice == Choice::Stay && group.usual != Choice::Stay => {
                        Some(Fake3d::default())
                    }
                    None => None,
                };
                changed += usize::from(made.is_some());
                let fake = fake.and_then(|fake| RawValue::from_rust(&fake).ok());
                self.document.edit(thing.id, |node| match fake {
                    Some(fake) => {
                        node.components.insert(FAKE.into(), fake);
                    }
                    None => {
                        node.components.remove(FAKE);
                    }
                });
            }
        }
        self.commit();
        self.show_fake_3d(true);
        if let Some(whole) = &mut self.sprites.whole {
            whole.cost[1] = None;
            whole.settled = (true, 0);
        }
        self.say(match changed {
            1 => "1 object is fake 3D now. Undo brings its model back.".into(),
            count => format!("{count} objects are fake 3D now. Undo brings the models back."),
        });
    }

    /// Takes the fake 3D versions off all objects. The pictures stay in the project.
    pub fn remove_fakes(&mut self) -> usize {
        let all = self.all_fakes();
        self.commit();
        for id in &all {
            self.document.edit(*id, |node| {
                node.components.remove(FAKE);
            });
        }
        self.commit();
        if let Some(whole) = &mut self.sprites.whole {
            whole.cost = [None; 2];
            whole.settled = (false, 0);
        }
        all.len()
    }

    /// Notes what the picture in the scene view costs, once it has settled.
    fn read_cost(&mut self) {
        let shown = self.has_shown_fake();
        let world = &self.live.app.world;
        let Some(stats) = world.get_resource_ref::<FrameStats>() else {
            return;
        };
        let drawn = Some(stats.last_changed());
        let mut cost = Cost {
            triangles: stats.triangles,
            draws: stats.draws,
            images: stats.image_memory,
        };
        let Some(whole) = &mut self.sprites.whole else {
            return;
        };
        if whole.settled.0 != shown {
            whole.settled = (shown, 0);
            // The picture that is there still shows the other one.
            whole.counted = drawn;
        }
        if whole.counted == drawn || cost.draws == 0 {
            return;
        }
        whole.counted = drawn;
        whole.settled.1 += 1;
        if whole.settled.1 <= SETTLED {
            return;
        }
        let known = &mut whole.cost[usize::from(shown)];
        if let (false, Some(known)) = (shown, &known) {
            // The pictures stay on the graphics card while the models are shown.
            cost.images = cost.images.min(known.images);
        }
        *known = Some(cost);
    }

    fn has_shown_fake(&self) -> bool {
        self.shows_fake_3d() && self.has_fakes()
    }

    /// Takes all pictures and waits for them, for an assistant.
    pub fn make_fake_scene(&mut self, longest: Duration) -> Result<(), String> {
        self.start_fake_scene()?;
        let start = Instant::now();
        while self.is_faking() {
            self.follow_sprites();
            if start.elapsed() > longest {
                self.stop_fake_scene();
                return Err(
                    "The pictures took too long. What is done stays: call it again to go on."
                        .into(),
                );
            }
            std::thread::sleep(Duration::from_millis(3));
        }
        Ok(())
    }

    /// How a group is doing, in words.
    pub fn group_file(&self, group: &Group) -> Option<String> {
        let fake = self.fake_of(group.things.first()?.id)?;
        (!fake.sprite.is_empty()).then(|| file_label(&fake.sprite))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn many_animations_get_fewer_views_and_still_fit() {
        for (count, look) in [
            (0, FakeLook::Smooth),
            (1, FakeLook::Smooth),
            (6, FakeLook::Smooth),
            (6, FakeLook::OldGames),
        ] {
            let takes = (0..count).map(|index| first_take(&format!("Take {index}"), 1.2));
            let group = Group::test(Vec3::new(0.6, 1.8, 0.4));
            let recipe = recipe_for(&group, "a.glb", takes.collect(), look, Sharpness::Large);
            recipe.check().unwrap();
            let across = (recipe.count() as f32).sqrt().ceil();
            let pixels = recipe.pixels_per_meter as f32 * group.size.length();
            assert!(across * pixels <= SHEET, "{count} animations");
            assert!(recipe.views.unwrap().sides >= 8);
        }
    }
}
