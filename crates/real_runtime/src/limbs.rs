//! Feet that stand on slopes and steps, hands that hold on to things, and heads
//! that turn to what is interesting, on top of any animation.

use real_animation::ik::Limb;
use real_animation::Animate;
use real_engine::prelude::*;
use real_engine::transform::world_matrix;
use real_physics::{
    CharacterController, CharacterState, Collider, Dimension, Physics, PhysicsFilter, PhysicsSet,
    RigidBody,
};
use real_props::Figure;
use real_scene::{Hint, Registry};
use real_script::{Data, ScriptApi};
use serde::{Deserialize, Serialize};

/// Bends the arms and legs of the model below this object to fit the world.
#[derive(Component, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[require(Transform, LimbState)]
#[serde(default)]
pub struct Limbs {
    /// Feet stand on slopes and steps instead of hanging in the air.
    pub feet: bool,
    /// How far a foot goes up or down for that, in meters.
    pub most: f32,
    /// The name of an object that the head turns to.
    pub watch: String,
    /// Hands and feet that hold on to something.
    pub reach: Vec<Reach>,
    /// Seconds until a hand is where it should be, or back.
    pub fade: f32,
}

impl Default for Limbs {
    fn default() -> Self {
        Self {
            feet: true,
            most: 0.45,
            watch: String::new(),
            reach: Vec::new(),
            fade: 0.25,
        }
    }
}

/// One hand or foot that holds on to an object.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reach {
    /// The name of the hand or foot in the model.
    pub part: String,
    /// The name of the object.
    pub to: String,
    /// Where on the object, in its own space.
    pub at: Vec3,
    /// From 0, which does nothing, to 1.
    pub strength: f32,
}

impl Default for Reach {
    fn default() -> Self {
        Self {
            part: "Hand right".into(),
            to: String::new(),
            at: Vec3::ZERO,
            strength: 1.0,
        }
    }
}

/// What a hand reaches for or a head looks at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Target {
    Place(Vec3),
    /// An object, and where on it.
    Object(Entity, Vec3),
}

impl Target {
    fn place(&self, world: &World) -> Option<Vec3> {
        match *self {
            Self::Place(place) => Some(place),
            Self::Object(entity, at) => {
                world.get::<Transform>(entity)?;
                Some(world_matrix(world, entity).transform_point3(at))
            }
        }
    }
}

struct Goal {
    part: String,
    /// `None` while the limb goes back.
    target: Option<Target>,
    strength: f32,
    fade: f32,
    /// Asked for by a script and not by the component.
    scripted: bool,
    weight: f32,
    last: Vec3,
}

/// The bones of one limb.
#[derive(Clone, Copy)]
struct Bones {
    upper: Entity,
    lower: Entity,
    /// The bone that `tip` belongs to, and where the palm or sole is on it.
    end: Entity,
    tip: Vec3,
    /// The model has a bone of its own for the foot, which can lie on a slope.
    turns: bool,
    leg: bool,
}

#[derive(Clone, Default)]
struct Rig {
    hips: Option<Entity>,
    feet: Vec<Bones>,
    head: Option<Entity>,
    chest: Option<Entity>,
}

/// What a script asked for, and what the bones were doing.
#[derive(Component, Default)]
pub struct LimbState {
    goals: Vec<Goal>,
    watched: Option<Target>,
    /// Around, up, and how much of it.
    look: Vec3,
    rig: Option<Rig>,
    feet: [f32; 2],
    slopes: [Vec3; 2],
    hips: f32,
    stands: f32,
    /// Bones before and after they were moved here.
    moved: Vec<(Entity, Transform, Transform)>,
    /// Objects that were found by their names.
    known: Vec<(String, Entity)>,
    search: f32,
}

impl LimbState {
    /// Lets a hand or foot reach for something until [`Self::let_go`].
    pub fn reach(&mut self, part: &str, target: Target, strength: f32, fade: f32) {
        let goal = self.goal(part);
        goal.target = Some(target);
        goal.scripted = true;
        (goal.strength, goal.fade) = (strength.clamp(0.0, 1.0), fade.max(0.0));
    }

    /// Without a part, all of them.
    pub fn let_go(&mut self, part: Option<&str>) {
        for goal in &mut self.goals {
            if part.is_none_or(|part| part == goal.part) {
                goal.target = None;
            }
        }
    }

    pub fn watch(&mut self, target: Option<Target>) {
        self.watched = target;
    }

    fn goal(&mut self, part: &str) -> &mut Goal {
        let index = self.goals.iter().position(|goal| goal.part == part);
        let index = index.unwrap_or_else(|| {
            self.goals.push(Goal {
                part: part.into(),
                target: None,
                strength: 1.0,
                fade: 0.25,
                scripted: false,
                weight: 0.0,
                last: Vec3::ZERO,
            });
            self.goals.len() - 1
        });
        &mut self.goals[index]
    }
}

/// In `PostUpdate`: bends arms and legs.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct BendLimbs;

/// How fast feet follow the ground, for each second.
const FOLLOW: f32 = 16.0;
/// How fast heads turn.
const TURN: f32 = 7.0;
/// Heads turn as far as this, and look away from what is behind them.
const AROUND: f32 = 1.25;
const UP: f32 = 0.75;
const BEHIND: f32 = 2.2;
/// How much of it the chest does.
const CHEST: f32 = 0.3;
/// A foot this far above its usual place is in the air and does not lie on the slope.
const LIFTED: f32 = 0.16;
/// Seconds between searches for an object that is not there.
const SEARCH: f32 = 0.5;

pub(crate) fn plugin(app: &mut App) {
    let mut registry = app.world.resource_mut::<Registry>();
    registry
        .register::<Limbs>("Limbs")
        .hint("Limbs.most", Hint::Range(0.0, 1.5))
        .hint("Limbs.fade", Hint::Range(0.0, 3.0))
        .hint("Limbs.reach.*.strength", Hint::Range(0.0, 1.0));
    functions(&mut app.world.resource_mut());
    app.add_plugin(systems);
}

/// Only the movements, for games without scenes and scripts.
pub(crate) fn systems(app: &mut App) {
    app.add_systems(Stage::PostUpdate, let_loose.before(Animate))
        .add_systems(
            Stage::PostUpdate,
            bend.in_set(BendLimbs)
                .after(Animate)
                .after(PhysicsSet::Show)
                .before(EngineSet::Transforms),
        );
}

/// Puts bones back, so that nothing adds up where no animation moves them.
fn let_loose(mut states: Query<&mut LimbState>, mut bones: Query<&mut Transform>) {
    for mut state in &mut states {
        for (bone, before, after) in state.moved.drain(..) {
            if let Ok(mut place) = bones.get_mut(bone) {
                if *place == after {
                    *place = before;
                }
            }
        }
    }
}

fn bend(world: &mut World) {
    let mut all = world.query_filtered::<Entity, With<Limbs>>();
    let all: Vec<Entity> = all.iter(world).collect();
    let delta = world.resource::<Time>().delta;
    for entity in all {
        let Some(mut state) = world.get_mut::<LimbState>(entity) else {
            continue;
        };
        let mut state = std::mem::take(&mut *state);
        if let Some(limbs) = world.get::<Limbs>(entity).cloned() {
            one(world, entity, &limbs, &mut state, delta);
        }
        if let Some(mut own) = world.get_mut::<LimbState>(entity) {
            *own = state;
        }
    }
}

fn one(world: &mut World, entity: Entity, limbs: &Limbs, state: &mut LimbState, delta: f32) {
    let there = |bone: Entity| world.get::<Transform>(bone).is_some();
    let fits = state.rig.as_ref().is_some_and(|rig| {
        let feet = rig.feet.iter().all(|foot| there(foot.end));
        feet && rig.hips.is_none_or(there) && rig.head.is_none_or(there)
    });
    if !fits {
        let rig = find_rig(world, entity);
        // The model may still be loading.
        if rig.hips.is_none() && rig.head.is_none() {
            return;
        }
        state.rig = Some(rig);
    }
    let rig = state.rig.clone().unwrap_or_default();
    wishes(world, entity, limbs, state, delta);
    let front = world_matrix(world, entity);
    let (_, facing, _) = front.to_scale_rotation_translation();
    let watched = state.watched.or_else(|| {
        let watched = known(world, entity, &limbs.watch, state);
        watched.map(|watched| Target::Object(watched, Vec3::ZERO))
    });
    let watched = watched.and_then(|watched| watched.place(world));

    let mut hands = Hands {
        world,
        moved: &mut state.moved,
    };
    let held = |goal: &Goal| goal.target.is_some() && plain(&goal.part).contains("foot");
    let limbs = &Limbs {
        // Those in stirrups or on a ladder do not look for the ground.
        feet: limbs.feet && !state.goals.iter().any(held),
        ..limbs.clone()
    };
    // From the hips up, because all else hangs on them.
    let grounds = stand(
        &mut hands,
        entity,
        limbs,
        &rig,
        &mut state.feet,
        &mut state.slopes,
        &mut state.hips,
        &mut state.stands,
        delta,
    );
    look(&mut hands, &rig, facing, watched, &mut state.look, delta);
    for (index, foot) in rig.feet.iter().enumerate() {
        let Some((target, slope)) = grounds[index] else {
            continue;
        };
        hands.bring(foot, target, facing, 1.0);
        if foot.turns {
            hands.turn(foot.end, Quat::IDENTITY.slerp(slope, state.stands));
        }
    }
    for goal in &mut state.goals {
        if let Some(place) = goal.target.and_then(|target| target.place(hands.world)) {
            goal.last = place;
        }
        if goal.weight <= 0.0 {
            continue;
        }
        let Some(limb) = find_limb(hands.world, entity, &goal.part) else {
            continue;
        };
        let weight = goal.weight * goal.weight * (3.0 - 2.0 * goal.weight);
        hands.bring(&limb, goal.last, facing, weight * goal.strength);
    }
    state
        .goals
        .retain(|goal| goal.target.is_some() || goal.weight > 0.0);
}

/// What the component asks for joins what scripts want, which comes first.
fn wishes(world: &mut World, entity: Entity, limbs: &Limbs, state: &mut LimbState, delta: f32) {
    state.search -= delta;
    for goal in &mut state.goals {
        if !goal.scripted {
            goal.target = None;
        }
    }
    for reach in &limbs.reach {
        let Some(to) = known(world, entity, &reach.to, state) else {
            continue;
        };
        let goal = state.goal(&reach.part);
        if goal.scripted && goal.target.is_some() {
            continue;
        }
        goal.scripted = false;
        goal.target = Some(Target::Object(to, reach.at));
        (goal.strength, goal.fade) = (reach.strength.clamp(0.0, 1.0), limbs.fade);
    }
    for goal in &mut state.goals {
        let gone = goal.target.is_some_and(|it| it.place(world).is_none());
        if gone {
            goal.target = None;
        }
        let step = match goal.fade > 0.0 {
            true => delta / goal.fade,
            false => 1.0,
        };
        let step = if goal.target.is_some() { step } else { -step };
        goal.weight = (goal.weight + step).clamp(0.0, 1.0);
    }
}

/// Finds an object by its name: first among those that belong together with this
/// one, such as the wheel of the car that it sits in.
fn known(world: &mut World, entity: Entity, name: &str, state: &mut LimbState) -> Option<Entity> {
    if name.is_empty() {
        return None;
    }
    let is_it = |world: &World, entity: Entity| {
        let own = world.get::<Name>(entity);
        own.is_some_and(|own| own.as_str() == name)
    };
    if let Some(index) = state.known.iter().position(|(known, _)| known == name) {
        let found = state.known[index].1;
        if is_it(world, found) {
            return Some(found);
        }
        state.known.remove(index);
    }
    if state.search > 0.0 {
        return None;
    }
    let mut top = entity;
    while let Some(parent) = world.get::<ChildOf>(top) {
        top = parent.parent();
    }
    let near = below(world, top).into_iter().find(|&at| is_it(world, at));
    let found = near.or_else(|| {
        let mut names = world.query::<(Entity, &Name)>();
        let mut names = names.iter(world);
        names.find(|(_, own)| own.as_str() == name).map(|it| it.0)
    });
    match found {
        Some(found) => state.known.push((name.into(), found)),
        None => state.search = SEARCH,
    }
    found
}

/// An object and all that belongs to it, the closest first.
pub(crate) fn below(world: &World, entity: Entity) -> Vec<Entity> {
    let mut all = vec![entity];
    let mut next = 0;
    while next < all.len() {
        all.extend(world.get::<Children>(all[next]).into_iter().flatten());
        next += 1;
    }
    all
}

fn parent(world: &World, entity: Entity) -> Option<Entity> {
    world.get::<ChildOf>(entity).map(|parent| parent.parent())
}

/// "mixamorig:LeftFoot", "foot.L" and "Foot left" are "mixamorigleftfoot",
/// "footl" and "footleft".
fn plain(name: &str) -> String {
    let letters = name.chars().filter(|letter| letter.is_alphanumeric());
    letters.flat_map(char::to_lowercase).collect()
}

fn find_rig(world: &World, entity: Entity) -> Rig {
    let bones: Vec<(Entity, String)> = below(world, entity)
        .into_iter()
        .skip(1)
        .filter_map(|bone| Some((bone, plain(world.get::<Name>(bone)?.as_str()))))
        .collect();
    let find = |fits: &dyn Fn(&str) -> bool| {
        let mut bones = bones.iter();
        bones.find(|(_, name)| fits(name)).map(|(bone, _)| *bone)
    };
    let foot = |side: &str| {
        let short = &side[..1];
        let bone = find(&|name| {
            let foot = name.contains("foot") && !name.contains("toe");
            foot && (name.contains(side) || name.ends_with(&format!("foot{short}")))
        })?;
        limb_of(world, entity, bone)
    };
    let feet: Vec<Bones> = ["left", "right"].into_iter().filter_map(foot).collect();
    Rig {
        hips: feet.first().and_then(|foot| parent(world, foot.upper)),
        feet: if feet.len() == 2 { feet } else { Vec::new() },
        head: find(&|name| name.ends_with("head")),
        chest: find(&|name| name.ends_with("chest") || name.ends_with("spine2")),
    }
}

fn find_limb(world: &World, entity: Entity, part: &str) -> Option<Bones> {
    let bone = below(world, entity).into_iter().skip(1).find(|&bone| {
        let name = world.get::<Name>(bone);
        name.is_some_and(|name| name.as_str() == part)
    })?;
    limb_of(world, entity, bone)
}

/// The bones that move a hand or foot. Figures have none of their own for it:
/// their "Hand left" is the forearm, and their "Foot left" the shin.
fn limb_of(world: &World, entity: Entity, bone: Entity) -> Option<Bones> {
    let name = |bone: Entity| world.get::<Name>(bone).map_or("", |name| name.as_str());
    let above = parent(world, bone)?;
    let own = name(bone);
    let leg = plain(own).contains("foot");
    let simple = ["Arm ", "Leg "]
        .iter()
        .any(|start| name(above).starts_with(start));
    if simple {
        let usual = || {
            // As long as the bone above it, and in the same direction.
            world.get::<Transform>(bone).map(|place| place.translation)
        };
        let mut below = below(world, entity).into_iter();
        let known = below.find_map(|part| world.get::<Figure>(part)?.tip(own));
        return Some(Bones {
            upper: above,
            lower: bone,
            end: bone,
            tip: known.or_else(usual)?,
            turns: false,
            leg,
        });
    }
    Some(Bones {
        upper: parent(world, above).filter(|&upper| upper != entity)?,
        lower: above,
        end: bone,
        tip: Vec3::ZERO,
        turns: leg,
        leg,
    })
}

/// Moves bones and remembers how they were.
struct Hands<'a> {
    world: &'a mut World,
    moved: &'a mut Vec<(Entity, Transform, Transform)>,
}

impl Hands<'_> {
    fn place(&self, bone: Entity) -> Vec3 {
        world_matrix(self.world, bone).w_axis.truncate()
    }

    fn change(&mut self, bone: Entity, change: impl FnOnce(&mut Transform)) {
        let Some(mut place) = self.world.get_mut::<Transform>(bone) else {
            return;
        };
        let before = *place;
        change(&mut place);
        let after = *place;
        match self.moved.iter_mut().find(|(known, ..)| *known == bone) {
            Some(known) => known.2 = after,
            None => self.moved.push((bone, before, after)),
        }
    }

    /// Turns a bone in the world.
    fn turn(&mut self, bone: Entity, more: Quat) {
        let above = parent(self.world, bone).map_or(Quat::IDENTITY, |above| {
            let (_, turn, _) = world_matrix(self.world, above).to_scale_rotation_translation();
            turn
        });
        if !above.is_finite() || !more.is_finite() {
            return;
        }
        self.change(bone, |place| {
            place.rotation = (above.inverse() * more * above * place.rotation).normalize();
        });
    }

    /// Moves a bone in the world.
    fn shift(&mut self, bone: Entity, by: Vec3) {
        let Some(above) = parent(self.world, bone) else {
            return;
        };
        let inverse = world_matrix(self.world, above).inverse();
        let by = inverse.transform_vector3(by);
        if by.is_finite() {
            self.change(bone, |place| place.translation += by);
        }
    }

    fn tip(&self, bones: &Bones) -> Vec3 {
        world_matrix(self.world, bones.end).transform_point3(bones.tip)
    }

    fn bring(&mut self, bones: &Bones, target: Vec3, facing: Quat, weight: f32) {
        let limb = Limb {
            root: self.place(bones.upper),
            middle: self.place(bones.lower),
            tip: self.tip(bones),
        };
        let target = limb.tip.lerp(target, weight);
        let long = limb.root.distance(limb.middle);
        let bent = limb.bent() / long.max(1e-5);
        // Knees point ahead. Elbows hang down, a little back and out.
        let toward = match bones.leg {
            true => facing * Vec3::NEG_Z * 0.2 + bent,
            false => {
                let side = (facing.inverse() * (limb.root - self.place_of_body(bones))).x;
                facing * Vec3::new(side.signum() * 0.45, -1.0, 0.35) + bent * 0.5
            }
        };
        let bend = limb.reach(target, toward);
        // The hand or foot keeps the way it is turned if it has its own bone.
        self.turn(bones.upper, bend.upper);
        self.turn(bones.lower, bend.lower * bend.upper.inverse());
        if bones.turns {
            self.turn(bones.end, bend.lower.inverse());
        }
    }

    fn place_of_body(&self, bones: &Bones) -> Vec3 {
        let above = parent(self.world, bones.upper);
        above.map_or(Vec3::ZERO, |above| self.place(above))
    }
}

/// Where the ground wants the feet, with the way the slope turns them.
type Grounds = [Option<(Vec3, Quat)>; 2];

#[allow(clippy::too_many_arguments)]
fn stand(
    hands: &mut Hands,
    entity: Entity,
    limbs: &Limbs,
    rig: &Rig,
    feet: &mut [f32; 2],
    slopes: &mut [Vec3; 2],
    lowered: &mut f32,
    stands: &mut f32,
    delta: f32,
) -> Grounds {
    let world = &*hands.world;
    let mut above = std::iter::successors(Some(entity), |&at| parent(world, at));
    let body = above.find(|&at| {
        world.get::<CharacterController>(at).is_some()
            || world.get::<Collider>(at).is_some()
            || world.get::<RigidBody>(at).is_some()
    });
    let grounded = body
        .and_then(|body| world.get::<CharacterState>(body))
        .is_none_or(|state| state.grounded);
    let flat = body.is_some_and(|body| world.get::<Dimension>(body) == Some(&Dimension::D2));
    let wants = limbs.feet && grounded && !flat && limbs.most > 0.0;
    let follow = 1.0 - (-delta * FOLLOW).exp();
    *stands += (wants as u32 as f32 - *stands) * follow;
    if *stands < 1e-3 || rig.feet.len() != 2 {
        (*feet, *lowered) = ([0.0; 2], 0.0);
        return [None; 2];
    }
    // The soles of the model are where it was put.
    let model = rig.hips.and_then(|hips| parent(world, hips));
    let level = model.map_or(0.0, |model| hands.place(model).y);
    let physics = world.resource::<Physics>();
    let filter = PhysicsFilter {
        exclude: body,
        ..Default::default()
    };
    let soles = [hands.tip(&rig.feet[0]), hands.tip(&rig.feet[1])];
    for index in 0..2 {
        let from = soles[index].with_y(level + limbs.most);
        let hit = physics.raycast(Dimension::D3, from, Vec3::NEG_Y, limbs.most * 2.0, filter);
        let hit = hit.filter(|hit| wants && hit.normal.y > 0.4);
        let (want, slope) = hit.map_or((0.0, Vec3::Y), |hit| (hit.point.y - level, hit.normal));
        feet[index] += (want - feet[index]) * follow;
        slopes[index] = slopes[index].lerp(slope, follow).normalize_or(Vec3::Y);
    }
    let lowest = feet[0].min(feet[1]).min(0.0);
    *lowered += (lowest - *lowered) * follow;
    if let Some(hips) = rig.hips {
        hands.shift(hips, Vec3::Y * *lowered * *stands);
    }
    let mut grounds = [None; 2];
    for index in 0..2 {
        let foot = &rig.feet[index];
        let up = Vec3::Y * feet[index] * *stands;
        let ankle = if foot.turns { LIFTED } else { 0.0 };
        let lifted = ((soles[index].y - level - ankle) / LIFTED).clamp(0.0, 1.0);
        let slope = Quat::from_rotation_arc(Vec3::Y, slopes[index]);
        let slope = slope.slerp(Quat::IDENTITY, lifted);
        // Nothing to do on flat ground.
        if up.length() > 1e-4 || lowered.abs() > 1e-4 {
            grounds[index] = Some((soles[index] + up, slope));
        }
    }
    grounds
}

fn look(
    hands: &mut Hands,
    rig: &Rig,
    facing: Quat,
    target: Option<Vec3>,
    now: &mut Vec3,
    delta: f32,
) {
    let Some(head) = rig.head else {
        return;
    };
    let wish = target.and_then(|target| {
        let way = facing.inverse() * (target - hands.place(head));
        let around = f32::atan2(-way.x, -way.z);
        let up = way.y.atan2(way.x.hypot(way.z));
        let sees = way.length() > 0.05 && around.abs() < BEHIND;
        sees.then(|| Vec3::new(around.clamp(-AROUND, AROUND), up.clamp(-UP, UP), 1.0))
    });
    let follow = 1.0 - (-delta * TURN).exp();
    let wish = wish.unwrap_or(now.with_z(0.0));
    *now += (wish - *now) * follow;
    if now.z < 1e-3 {
        *now = Vec3::ZERO;
        return;
    }
    let turn = |part: f32| {
        let part = part * now.z;
        let turn = Quat::from_rotation_y(now.x * part) * Quat::from_rotation_x(now.y * part);
        facing * turn * facing.inverse()
    };
    match rig.chest {
        Some(chest) => {
            hands.turn(chest, turn(CHEST));
            hands.turn(head, turn(1.0) * turn(CHEST).inverse());
        }
        None => hands.turn(head, turn(1.0)),
    }
}

/// The object itself or the one below it that has [`Limbs`].
fn owner(world: &World, entity: Entity) -> Result<Entity, String> {
    let mut all = below(world, entity).into_iter();
    all.find(|&at| world.get::<Limbs>(at).is_some())
        .ok_or_else(|| "this object has no Limbs component".into())
}

fn target(value: &Data, at: Option<Vec3>) -> Result<Target, String> {
    match value {
        Data::Vector(place) => Ok(Target::Place(*place)),
        Data::Entity(entity) => Ok(Target::Object(*entity, at.unwrap_or_default())),
        other => Err(format!(
            "the target should be a vector or an object, not {}",
            other.kind()
        )),
    }
}

fn functions(api: &mut ScriptApi) {
    api.method(
            "reach",
            "part, target, [options]",
            "Lets a hand or foot of a model with `Limbs` hold on to a place in the world or to an object, until `let_go`: `reach(\"Hand right\", door)`. Options: `at` (where on the object, in its own space), `strength` (from 0 to 1) and `fade` (seconds until it is there)",
            |world, entity, args| {
                let part = args.text(0)?;
                let options = args.options(2)?;
                let target = target(args.get(1), options.vector("at")?)?;
                let owner = owner(world, entity)?;
                if find_limb(world, owner, part).is_none() {
                    return Err(format!("the model has no hand or foot named `{part}`"));
                }
                let usual = world.get::<Limbs>(owner).map_or(0.0, |limbs| limbs.fade);
                let strength = options.number("strength", 1.0)?;
                let fade = options.number("fade", usual)?;
                if let Some(mut state) = world.get_mut::<LimbState>(owner) {
                    state.reach(part, target, strength, fade);
                }
                Ok(())
            },
        )
        .method(
            "let_go",
            "[part]",
            "Ends what `reach` started, for one hand or foot or for all of them",
            |world, entity, args| {
                let part = args.maybe_text(0)?;
                let owner = owner(world, entity)?;
                if let Some(mut state) = world.get_mut::<LimbState>(owner) {
                    state.let_go(part);
                }
                Ok(())
            },
        )
        .method(
            "watch",
            "[target]",
            "Turns the head of a model with `Limbs` to a place in the world or to an object. Without a target, it looks ahead again",
            |world, entity, args| {
                let target = match args.get(0) {
                    Data::Nil => None,
                    value => Some(target(value, None)?),
                };
                let owner = owner(world, entity)?;
                if let Some(mut state) = world.get_mut::<LimbState>(owner) {
                    state.watch(target);
                }
                Ok(())
            },
        );
}

#[cfg(test)]
mod tests {
    use real_engine::model::Model;

    use super::*;

    fn bone(app: &mut App, name: &str) -> Entity {
        let mut all = app.world.query::<(Entity, &Name)>();
        let mut all = all.iter(&app.world);
        all.find(|(_, own)| own.as_str() == name).unwrap().0
    }

    fn tip(app: &mut App, name: &str) -> Vec3 {
        let end = bone(app, name);
        let tip = Figure::default().tip(name).unwrap();
        world_matrix(&app.world, end).transform_point3(tip)
    }

    fn person(limbs: Limbs) -> (App, Entity) {
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        app.add_plugin(crate::plugin);
        let player = real_animation::AnimationPlayer {
            model: "Person".into(),
            clip: "Idle".into(),
            ..Default::default()
        };
        let person = (Figure::default(), player, limbs);
        let person = app.world.spawn(person).id();
        (app, person)
    }

    /// Arms alone, as in front of a camera, close their hands around a handle.
    #[test]
    fn arms_alone_hold_a_tool() {
        let hold = |part: &str, y: f32| Reach {
            part: part.into(),
            to: "Tool".into(),
            at: Vec3::Y * y,
            strength: 1.0,
        };
        let places = [("Hand right", 0.1), ("Hand left", -0.1)];
        let limbs = Limbs {
            feet: false,
            fade: 0.0,
            reach: places.map(|(part, y)| hold(part, y)).into(),
            ..Limbs::default()
        };
        let (mut app, person) = person(limbs);
        let arms = Figure {
            arms_only: true,
            ..Figure::default()
        };
        app.world.entity_mut(person).insert(arms);
        let middle = Vec3::new(0.05, 1.0, -0.35);
        let tool = Transform::from_translation(middle);
        app.world.spawn((Name::new("Tool"), tool));
        (0..5).for_each(|_| app.tick(0.02));
        for (part, y) in places {
            let end = bone(&mut app, part);
            let held = arms.tip(part).unwrap();
            let held = world_matrix(&app.world, end).transform_point3(held);
            assert!(held.distance(middle + Vec3::Y * y) < 0.01, "{part} {held}");
        }
        let full = Figure::default().model(false);
        let small = arms.model(false);
        let lowest = |model: &Model| {
            let all = model.meshes.iter().flat_map(|(_, mesh)| &mesh.vertices);
            all.map(|vertex| vertex.position[1])
                .fold(f32::MAX, f32::min)
        };
        // No legs, and hands at the ends of the arms.
        assert!(lowest(&full) < 0.05);
        assert!(lowest(&small) > 0.4);
    }

    #[test]
    fn feet_stand_on_steps_and_go_back_to_flat_ground() {
        let (mut app, person) = person(Limbs::default());
        let block = |x: f32, y: f32| {
            let size = Vec3::new(1.0, 1.0, 4.0);
            (Collider::cuboid(size), Transform::from_xyz(x, y - 0.5, 0.0))
        };
        app.world.spawn(block(-0.5, 0.0));
        let step = app.world.spawn(block(0.5, 0.2)).id();
        (0..60).for_each(|_| app.tick(0.02));
        let (left, right) = (tip(&mut app, "Foot left"), tip(&mut app, "Foot right"));
        // One of them stands higher by the step.
        let apart = (left.y - right.y).abs();
        assert!((apart - 0.2).abs() < 0.04, "{left} {right}");

        app.world.despawn(step);
        app.world.spawn(block(0.5, 0.0));
        (0..60).for_each(|_| app.tick(0.02));
        let (left, right) = (tip(&mut app, "Foot left"), tip(&mut app, "Foot right"));
        assert!((left.y - right.y).abs() < 0.04, "{left} {right}");
        // Without the component's wish, the bones are only where animations put them.
        app.world.get_mut::<Limbs>(person).unwrap().feet = false;
        (0..60).for_each(|_| app.tick(0.02));
        assert!(app.world.get::<LimbState>(person).unwrap().moved.is_empty());
    }

    #[test]
    fn hands_hold_on_and_heads_turn() {
        let hold = Reach {
            to: "Ball".into(),
            ..Default::default()
        };
        let (mut app, person) = person(Limbs {
            feet: false,
            watch: "Ball".into(),
            reach: vec![hold],
            ..Default::default()
        });
        let place = Vec3::new(0.35, 1.15, -0.25);
        let ball = (Name::new("Ball"), Transform::from_translation(place));
        let ball = app.world.spawn(ball).id();
        (0..50).for_each(|_| app.tick(0.02));
        assert!(tip(&mut app, "Hand right").distance(place) < 0.02);

        // A script takes the other hand, and the first one lets go.
        let mut state = app.world.get_mut::<LimbState>(person).unwrap();
        let up = Vec3::new(-0.3, 1.3, -0.2);
        state.reach("Hand left", Target::Place(up), 1.0, 0.1);
        app.world.despawn(ball);
        (0..50).for_each(|_| app.tick(0.02));
        assert!(tip(&mut app, "Hand right").distance(place) > 0.2);
        assert!(tip(&mut app, "Hand left").distance(up) < 0.02);
        app.world.get_mut::<LimbState>(person).unwrap().let_go(None);
        (0..50).for_each(|_| app.tick(0.02));
        assert!(tip(&mut app, "Hand left").distance(up) > 0.3);
    }
}
