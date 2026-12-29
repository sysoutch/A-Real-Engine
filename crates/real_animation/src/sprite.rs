//! Animations made of pictures side by side in one image.

use real_engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::FinishedAnimations;

/// Shows one picture after another from the image of the [`Sprite`], which has
/// them in rows of the same size. With a [`SpriteViews`], it goes through its poses, and
/// `columns` and `rows` say nothing.
#[derive(Component, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[require(Transform, SpritePlayback)]
#[serde(default)]
pub struct SpriteAnimation {
    /// How many pictures are beside each other in the image.
    pub columns: u32,
    pub rows: u32,
    /// The name of what is played. Empty for the first one.
    pub clip: String,
    pub speed: f32,
    pub paused: bool,
    pub clips: Vec<SpriteClip>,
}

impl Default for SpriteAnimation {
    fn default() -> Self {
        Self {
            columns: 4,
            rows: 1,
            clip: String::new(),
            speed: 1.0,
            paused: false,
            clips: vec![SpriteClip::default()],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SpriteClip {
    pub name: String,
    /// Counted from 0, row by row.
    pub first: u32,
    pub count: u32,
    pub pictures_per_second: f32,
    pub looping: bool,
    /// Shows the pictures mirrored, such as those to the right for the left.
    pub mirrored: bool,
}

impl Default for SpriteClip {
    fn default() -> Self {
        Self {
            name: "idle".into(),
            first: 0,
            count: 4,
            pictures_per_second: 10.0,
            looping: true,
            mirrored: false,
        }
    }
}

/// "run up left" is "run" to the upper left.
fn split_way(clip: &str) -> Option<(&str, Vec2)> {
    // The longer ones first, because "up left" also ends in "left".
    let ways = [
        ("down right", (1.0, -1.0)),
        ("up right", (1.0, 1.0)),
        ("up left", (-1.0, 1.0)),
        ("down left", (-1.0, -1.0)),
        ("down", (0.0, -1.0)),
        ("right", (1.0, 0.0)),
        ("up", (0.0, 1.0)),
        ("left", (-1.0, 0.0)),
    ];
    ways.iter().find_map(|(name, way)| {
        let start = clip.strip_suffix(name)?;
        let animation = match start {
            "" => "",
            _ => start.strip_suffix(' ')?,
        };
        Some((animation, Vec2::from(*way).normalize()))
    })
}

impl SpriteAnimation {
    pub fn current(&self) -> Option<&SpriteClip> {
        match self.clip.as_str() {
            "" => self.clips.first(),
            name => self.clips.iter().find(|clip| clip.name == name),
        }
    }

    /// Whether a clip shows this animation to one of several sides.
    pub fn is_side_of(clip: &str, animation: &str) -> bool {
        split_way(clip).is_some_and(|(name, _)| name == animation)
    }

    /// The clip of an animation that was made to several sides, such as "run"
    /// with the clips "run up", "run left" and so on, that is closest to a
    /// direction. Without a direction it stays with the side shown now. Clips
    /// of a still object only have the name of the side.
    pub fn toward(&self, animation: &str, direction: Vec2) -> Option<&SpriteClip> {
        let sides = self.clips.iter().filter_map(|clip| {
            let (name, way) = split_way(&clip.name)?;
            (name == animation).then_some((clip, way))
        });
        let current = self.current().and_then(|clip| split_way(&clip.name));
        let current = current.map(|(_, way)| way);
        let wanted = match direction.try_normalize() {
            Some(direction) => direction,
            None => current.unwrap_or(Vec2::NEG_Y),
        };
        // Between two sides it does not jump to and fro.
        let near = |way: Vec2| way.dot(wanted) + if current == Some(way) { 0.05 } else { 0.0 };
        let closest = sides.max_by(|(_, a), (_, b)| near(*a).total_cmp(&near(*b)));
        let closest = closest.map(|(clip, _)| clip);
        // One that was only made to one side.
        closest.or_else(|| self.clips.iter().find(|clip| clip.name == animation))
    }

    /// Changes to a clip that shows an animation from the side one looks at it when it
    /// goes in a direction. Returns whether its pictures have to be mirrored, or
    /// nothing if that can stay as it is.
    pub fn go_toward(
        &mut self,
        animation: &str,
        direction: Vec2,
        playback: &mut SpritePlayback,
    ) -> Option<bool> {
        let clip = self.toward(animation, direction)?.name.clone();
        let sided = split_way(&clip).is_some_and(|(name, _)| name == animation);
        if self.clip != clip {
            // The steps go on when only the side changes.
            if Self::is_side_of(&self.clip, animation) {
                playback.go_on_as(&clip);
            }
            self.clip = clip;
        }
        (!sided && direction.x != 0.0).then_some(direction.x < 0.0)
    }

    /// The part of the image with this picture.
    fn region(&self, picture: u32) -> Vec4 {
        let (columns, rows) = (self.columns.max(1), self.rows.max(1));
        let corner = Vec2::new(
            (picture % columns) as f32,
            (picture / columns % rows) as f32,
        );
        let size = 1.0 / Vec2::new(columns as f32, rows as f32);
        let low = corner * size;
        let high = low + size;
        Vec4::new(low.x, low.y, high.x, high.y)
    }
}

/// Chooses the clip of a [`SpriteAnimation`] by how the object moves, or the one that
/// it belongs to: a walking figure needs no script for its pictures. It turns to where
/// it goes. If its clips have no sides, such as "run left", it is mirrored.
#[derive(Component, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SpriteMoves {
    /// The clip while it stands.
    pub stands: String,
    pub moves: String,
    /// While a character is in the air. Empty to keep to the others.
    pub jumps: String,
    /// Faster than this, in meters per second, is moving.
    pub from: f32,
}

impl Default for SpriteMoves {
    fn default() -> Self {
        Self {
            stands: "idle".into(),
            moves: "run".into(),
            jumps: "jump".into(),
            from: 0.4,
        }
    }
}

/// What a [`SpriteAnimation`] is doing.
#[derive(Component, Debug, Default)]
pub struct SpritePlayback {
    chosen: String,
    /// In pictures since it began.
    passed: f32,
    finished: bool,
    moment: Option<f32>,
}

impl SpritePlayback {
    pub fn is_finished(&self) -> bool {
        self.finished
    }

    /// Begins again.
    pub fn restart(&mut self) {
        self.passed = 0.0;
        self.finished = false;
        self.moment = None;
    }

    /// Goes on with another clip at the same picture, such as the same steps to
    /// another side.
    pub fn go_on_as(&mut self, clip: &str) {
        self.chosen = clip.into();
    }

    /// Goes to a moment, in seconds from the start of the animation.
    pub fn show_moment(&mut self, seconds: f32) {
        self.moment = Some(seconds);
    }
}

pub(crate) fn advance(
    In(delta): In<f32>,
    mut finished: ResMut<FinishedAnimations>,
    mut sprites: Query<(
        Entity,
        &SpriteAnimation,
        &mut SpritePlayback,
        &mut Sprite,
        Option<&mut SpriteViews>,
    )>,
) {
    for (entity, animation, mut playback, mut sprite, views) in &mut sprites {
        let Some(clip) = animation.current() else {
            continue;
        };
        if let Some(seconds) = playback.moment.take() {
            playback.chosen = clip.name.clone();
            // The very end still shows the last picture.
            let end = clip.count.max(1) as f32 - 0.01;
            // A moment on the edge between two pictures is the later one.
            let passed = seconds * clip.pictures_per_second + 0.001;
            playback.passed = passed.clamp(0.0, end);
            playback.finished = false;
        } else if playback.chosen != clip.name {
            playback.chosen = clip.name.clone();
            playback.restart();
        } else if !animation.paused {
            playback.passed += delta * clip.pictures_per_second * animation.speed;
        }
        let count = clip.count.max(1);
        let mut picture = playback.passed;
        if clip.looping {
            picture = picture.rem_euclid(count as f32);
        } else if picture >= count as f32 && !playback.finished {
            playback.finished = true;
            finished.0.push((entity, clip.name.clone()));
        }
        let picture = (picture.max(0.0) as u32).min(count - 1);
        if let Some(mut views) = views {
            // Each pose has pictures from all around, and the camera chooses one.
            if views.pose != clip.first + picture {
                views.pose = clip.first + picture;
            }
            continue;
        }
        let mut region = animation.region(clip.first + picture);
        if clip.mirrored {
            // Not with `flip_x`, which belongs to scripts.
            (region.x, region.z) = (region.z, region.x);
        }
        if sprite.region != region {
            sprite.region = region;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sprites_look_to_the_side_they_go() {
        let clip = |name: &str| SpriteClip {
            name: name.into(),
            ..Default::default()
        };
        let sides = ["down", "right", "up", "left"];
        let mut clips: Vec<SpriteClip> = sides.map(|side| clip(&format!("run {side}"))).into();
        clips.push(clip("run up left"));
        clips.push(clip("jump"));
        clips.push(clip("up"));
        let mut animation = SpriteAnimation {
            clips,
            ..Default::default()
        };
        let toward = |animation: &SpriteAnimation, name: &str, x: f32, y: f32| {
            let clip = animation.toward(name, Vec2::new(x, y));
            clip.map(|clip| clip.name.clone()).unwrap_or_default()
        };
        assert_eq!(toward(&animation, "run", 3.0, 0.4), "run right");
        assert_eq!(toward(&animation, "run", -1.0, 1.0), "run up left");
        assert_eq!(toward(&animation, "run", 0.0, 0.0), "run down");
        assert_eq!(toward(&animation, "jump", 1.0, 0.0), "jump");
        assert_eq!(toward(&animation, "", 0.0, 9.0), "up");
        assert_eq!(toward(&animation, "fly", 1.0, 0.0), "");
        // Halfway, it stays as it is.
        for side in ["run right", "run down"] {
            animation.clip = side.into();
            assert_eq!(toward(&animation, "run", 1.0, -1.0), side);
            assert_eq!(toward(&animation, "run", 0.0, 0.0), side);
        }
    }

    #[test]
    fn sprites_show_one_picture_after_another() {
        let mut app = App::new();
        app.add_plugin(crate::plugin);
        let animation = SpriteAnimation {
            columns: 2,
            rows: 2,
            clips: vec![SpriteClip {
                first: 1,
                count: 2,
                looping: false,
                ..Default::default()
            }],
            ..Default::default()
        };
        let entity = app.world.spawn((Sprite::default(), animation)).id();
        let region = |app: &App| app.world.get::<Sprite>(entity).unwrap().region;
        app.tick(0.05);
        assert_eq!(region(&app), Vec4::new(0.5, 0.0, 1.0, 0.5));
        app.tick(0.11);
        assert_eq!(region(&app), Vec4::new(0.0, 0.5, 0.5, 1.0));
        app.tick(0.11);
        assert_eq!(app.world.resource::<FinishedAnimations>().0.len(), 1);
        assert_eq!(region(&app), Vec4::new(0.0, 0.5, 0.5, 1.0));
        let mut animation = app.world.get_mut::<SpriteAnimation>(entity).unwrap();
        animation.clips[0].mirrored = true;
        app.tick(0.01);
        assert_eq!(region(&app), Vec4::new(0.5, 0.5, 0.0, 1.0));
    }
}
