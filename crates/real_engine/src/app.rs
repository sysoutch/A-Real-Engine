use bevy_ecs::entity_disabling::Disabled;
use bevy_ecs::prelude::*;
use bevy_ecs::schedule::{ScheduleLabel, Schedules};
use bevy_ecs::system::ScheduleSystem;

use crate::animation::AnimationClip;
use crate::assets::Assets;
use crate::input::Input;
use crate::render::{
    dress_standing_sprites, find_bones, leave_trails, tune_quality, ArtStyle, Ascii, Billboards,
    Environment, Image, Lines, Material, Mesh, NormalImages, Overlay, PixelImages, Quality, Shader,
    SimpleMeshes, SnowTrails, StandingParts,
};
use crate::time::Time;
use crate::transform::propagate_transforms;
use crate::window::{self, WindowConfig, WindowState};
use crate::writing::{Clipboard, Writing};

/// When a system runs.
#[derive(ScheduleLabel, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Stage {
    /// Once, before the first frame.
    Startup,
    /// Once per frame, before the fixed steps. What the player does is worked out
    /// here, so that everything after it sees the same.
    First,
    /// At the start of each fixed step.
    FixedFirst,
    /// Zero or more times per frame at a constant rate. Gameplay that moves
    /// physics objects belongs here.
    FixedUpdate,
    /// Engine simulation, right after each `FixedUpdate`.
    FixedPost,
    /// Once per frame, before `Update`. The engine prepares what gameplay reads
    /// here, such as the smooth positions of physics objects.
    PreUpdate,
    /// Once per frame.
    Update,
    /// Engine work that depends on the final game state, such as transforms.
    PostUpdate,
}

/// Engine steps that other systems can be ordered around.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EngineSet {
    /// In `PostUpdate`: writes `GlobalTransform`. Run after it to see where
    /// things really are this frame.
    Transforms,
}

/// Set to true to close the game after the current frame.
#[derive(Resource, Debug, Default)]
pub struct AppExit(pub bool);

pub struct App {
    pub world: World,
    started: bool,
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

impl App {
    pub fn new() -> Self {
        let mut world = World::new();
        world.init_resource::<Schedules>();
        world.init_resource::<Time>();
        world.init_resource::<Input>();
        world.init_resource::<AppExit>();
        world.init_resource::<WindowConfig>();
        world.init_resource::<WindowState>();
        world.init_resource::<crate::pace::FrameRate>();
        world.init_resource::<crate::graphics_choice::GraphicsChoice>();
        world.init_resource::<Environment>();
        world.init_resource::<Billboards>();
        world.init_resource::<Lines>();
        world.init_resource::<Overlay>();
        world.init_resource::<Writing>();
        world.init_resource::<Clipboard>();
        world.init_resource::<SnowTrails>();
        world.init_resource::<Quality>();
        world.init_resource::<ArtStyle>();
        world.init_resource::<Ascii>();
        world.init_resource::<crate::render::Fake3dShown>();
        world.init_resource::<SimpleMeshes>();
        world.init_resource::<crate::render::PathPlaces>();
        world.init_resource::<PixelImages>();
        world.init_resource::<NormalImages>();
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<Assets<Image>>();
        world.init_resource::<Assets<Material>>();
        world.init_resource::<Assets<Shader>>();
        world.init_resource::<Assets<crate::render::LightGrid>>();
        world.init_resource::<Assets<AnimationClip>>();

        // What is made below an object that is switched off is off too.
        world.add_observer(
            |new: On<Add<ChildOf>>,
             parents: Query<&ChildOf, Allow<Disabled>>,
             off: Query<(), With<Disabled>>,
             mut commands: Commands| {
                let parent = parents.get(new.entity).map(ChildOf::parent);
                if parent.is_ok_and(|parent| off.contains(parent)) {
                    commands.entity(new.entity).try_insert(Disabled);
                }
            },
        );

        let mut app = Self {
            world,
            started: false,
        };
        for stage in [
            Stage::Startup,
            Stage::First,
            Stage::FixedFirst,
            Stage::FixedUpdate,
            Stage::FixedPost,
            Stage::PreUpdate,
            Stage::Update,
            Stage::PostUpdate,
        ] {
            app.world
                .resource_mut::<Schedules>()
                .insert(Schedule::new(stage));
        }
        app.add_systems(
            Stage::PostUpdate,
            (find_bones, propagate_transforms)
                .chain()
                .in_set(EngineSet::Transforms),
        );
        app.add_systems(Stage::PostUpdate, leave_trails.after(EngineSet::Transforms));
        app.world.init_resource::<StandingParts>();
        app.add_systems(
            Stage::PostUpdate,
            crate::render::joined::join_still.after(EngineSet::Transforms),
        );
        app.add_systems(Stage::PostUpdate, dress_standing_sprites);
        app.add_systems(Stage::PostUpdate, tune_quality);
        app
    }

    pub fn add_systems<M>(
        &mut self,
        stage: Stage,
        systems: impl IntoScheduleConfigs<ScheduleSystem, M>,
    ) -> &mut Self {
        self.world
            .resource_mut::<Schedules>()
            .add_systems(stage, systems);
        self
    }

    pub fn insert_resource(&mut self, resource: impl Resource) -> &mut Self {
        self.world.insert_resource(resource);
        self
    }

    /// Lets a module register its own systems and resources.
    pub fn add_plugin(&mut self, plugin: impl FnOnce(&mut App)) -> &mut Self {
        plugin(self);
        self
    }

    /// Advances the game by one frame. Works without a window, which is how
    /// tests and tools drive the engine.
    pub fn tick(&mut self, real_delta: f32) {
        if !self.started {
            self.started = true;
            self.world.run_schedule(Stage::Startup);
        }

        self.world.resource_mut::<Lines>().0.clear();
        self.world.resource_mut::<Time>().begin_frame(real_delta);
        self.world.run_schedule(Stage::First);
        while self.world.resource_mut::<Time>().take_fixed_step() {
            self.world.resource_mut::<Input>().begin_fixed();
            self.world.run_schedule(Stage::FixedFirst);
            self.world.run_schedule(Stage::FixedUpdate);
            self.world.run_schedule(Stage::FixedPost);
            self.world.resource_mut::<Input>().end_fixed();
        }
        self.world.run_schedule(Stage::PreUpdate);
        self.world.run_schedule(Stage::Update);
        self.world.run_schedule(Stage::PostUpdate);

        self.world.resource_mut::<Input>().end_frame();
        self.world.clear_trackers();
    }

    /// Brings `GlobalTransform` up to date without running the game, for tools.
    pub fn update_transforms(&mut self) {
        self.world
            .run_system_cached(find_bones)
            .expect("only needs assets that always exist");
        self.world
            .run_system_cached(propagate_transforms)
            .expect("only needs components that always exist");
        self.world
            .run_system_cached(dress_standing_sprites)
            .expect("only needs assets that always exist");
    }

    pub fn should_exit(&self) -> bool {
        self.world.resource::<AppExit>().0
    }

    /// Opens the window and runs until the game exits.
    pub fn run(self) -> Result<(), winit::error::EventLoopError> {
        window::run(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::KeyCode;
    use crate::transform::{GlobalTransform, Transform};
    use glam::Vec3;

    #[derive(Resource, Default)]
    struct Count {
        steps: u32,
        jumps: u32,
    }

    fn count(mut count: ResMut<Count>, input: Res<Input>) {
        count.steps += 1;
        count.jumps += input.key_pressed(KeyCode::Space) as u32;
    }

    #[test]
    fn fixed_steps_see_each_press_exactly_once() {
        let mut app = App::new();
        app.insert_resource(Count::default());
        app.world.resource_mut::<Time>().fixed_delta = 0.1;
        app.add_systems(Stage::FixedUpdate, count);

        app.world
            .resource_mut::<Input>()
            .set_key(KeyCode::Space, true);
        app.tick(0.05); // too short for a fixed step
        assert_eq!(app.world.resource::<Count>().steps, 0);
        app.tick(0.2); // two steps
        let count = app.world.resource::<Count>();
        assert_eq!((count.steps, count.jumps), (2, 1));
    }

    #[test]
    fn children_follow_their_parent() {
        let mut app = App::new();
        let parent = app
            .world
            .spawn(Transform::from_xyz(1.0, 0.0, 0.0).with_scale(Vec3::splat(2.0)))
            .id();
        let child = app
            .world
            .spawn((Transform::from_xyz(0.0, 3.0, 0.0), ChildOf(parent)))
            .id();
        app.tick(0.016);
        let global = app.world.get::<GlobalTransform>(child).unwrap();
        assert_eq!(global.translation(), Vec3::new(1.0, 6.0, 0.0));
    }
}
