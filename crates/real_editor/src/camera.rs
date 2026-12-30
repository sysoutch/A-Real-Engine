//! The editor's own camera, and where things are on screen.

use egui::{Key, PointerButton, Pos2, Rect, Response, Ui};
use real_engine::prelude::*;

const FOV: f32 = 1.0;

#[derive(Debug, Clone)]
pub struct EditorCamera {
    pub two_d: bool,
    position: Vec3,
    yaw: f32,
    pitch: f32,
    /// How far away the point is that orbiting turns around.
    distance: f32,
    fly_speed: f32,
    center: Vec2,
    /// World units from top to bottom in 2D.
    height: f32,
    /// How fast it flies now, in the world.
    velocity: Vec3,
    /// How the mouse itself moved since the last frame, while it turns the camera. The
    /// cursor is held then, so it does not stop at the edge of the screen.
    mouse: Option<Vec2>,
    turning: bool,
    used: bool,
    /// The scene was shown since [`EditorCamera::settle`].
    shown: bool,
}

/// Seconds until flying has most of its speed, and until it has stopped.
const FASTER: f32 = 0.07;
const SLOWER: f32 = 0.05;
/// Slower than this part of its usual speed, it stands still.
const STANDS: f32 = 0.004;

impl Default for EditorCamera {
    fn default() -> Self {
        let mut camera = Self {
            two_d: false,
            position: Vec3::ZERO,
            yaw: 0.6,
            pitch: -0.42,
            distance: 14.0,
            fly_speed: 8.0,
            center: Vec2::ZERO,
            height: 12.0,
            velocity: Vec3::ZERO,
            mouse: None,
            turning: false,
            used: false,
            shown: false,
        };
        camera.position = Vec3::Y - camera.forward() * camera.distance;
        camera
    }
}

impl EditorCamera {
    fn rotation(&self) -> Quat {
        Quat::from_euler(EulerRot::YXZ, self.yaw, self.pitch, 0.0)
    }

    fn forward(&self) -> Vec3 {
        self.rotation() * Vec3::NEG_Z
    }

    /// Whether the mouse turns it now. The cursor should be held and hidden then.
    pub fn turns(&self) -> bool {
        self.turning
    }

    /// Whether it moves or somebody holds it, so that every picture counts.
    pub fn is_used(&self) -> bool {
        self.used || self.velocity != Vec3::ZERO
    }

    /// Call it after each frame. Without a scene on the screen nothing uses the camera, also
    /// if somebody left it in the middle of a flight.
    pub fn settle(&mut self) {
        if !std::mem::take(&mut self.shown) {
            (self.velocity, self.mouse) = (Vec3::ZERO, None);
            (self.turning, self.used) = (false, false);
        }
    }

    /// Tells how the mouse itself moved, in its own steps.
    pub fn mouse_moved(&mut self, by: Vec2) {
        if self.turning {
            *self.mouse.get_or_insert(Vec2::ZERO) += by;
        }
    }

    /// The point new objects appear at.
    pub fn focus(&self) -> Vec3 {
        if self.two_d {
            self.center.extend(0.0)
        } else {
            self.position + self.forward() * self.distance
        }
    }

    /// Looks in this direction, in radians.
    pub fn turn_to(&mut self, yaw: f32, pitch: f32) {
        (self.yaw, self.pitch) = (yaw, pitch);
    }

    /// Turns to an object of this size.
    pub fn look_at(&mut self, center: Vec3, radius: f32) {
        let radius = radius.max(0.5);
        self.velocity = Vec3::ZERO;
        self.center = center.truncate();
        self.height = radius * 4.0;
        self.distance = radius * 3.0;
        self.position = center - self.forward() * self.distance;
    }

    /// Where it looks from and in which direction, as yaw and pitch in
    /// radians, and how far away the point is that it turns around.
    pub fn view(&self) -> (Vec3, f32, f32, f32) {
        (self.position, self.yaw, self.pitch, self.distance)
    }

    pub fn transform(&self) -> Mat4 {
        if self.two_d {
            Mat4::from_translation(self.center.extend(0.0))
        } else {
            Mat4::from_rotation_translation(self.rotation(), self.position)
        }
    }

    pub fn camera(&self) -> Camera {
        if self.two_d {
            return Camera {
                clear: Some(srgb(0.13, 0.14, 0.17)),
                ..Camera::orthographic(self.height)
            };
        }
        Camera {
            projection: Projection::Perspective {
                fov_y: FOV,
                near: 0.05,
                far: 2000.0,
            },
            ..Camera::perspective()
        }
    }

    pub fn screen(&self, rect: Rect) -> Screen {
        let transform = self.transform();
        let aspect = rect.width() / rect.height().max(1.0);
        let view_proj = self.camera().matrix(aspect) * transform.inverse();
        Screen {
            rect,
            view_proj,
            inverse: view_proj.inverse(),
            eye: transform.w_axis.truncate(),
            forward: -transform.z_axis.truncate(),
            unit: if self.two_d {
                Unit::Fixed(self.height / rect.height().max(1.0))
            } else {
                Unit::PerDistance(2.0 * (FOV * 0.5).tan() / rect.height().max(1.0))
            },
        }
    }

    /// How many meters the view is high in 2D.
    pub fn camera_height(&self) -> f32 {
        self.height
    }

    /// Moves the camera with the mouse and keyboard. Returns whether it is
    /// being used, so that keys do not trigger shortcuts at the same time.
    pub fn navigate(&mut self, ui: &Ui, response: &Response) -> bool {
        let (scroll, delta, alt, seconds) = ui.input(|input| {
            (
                input.smooth_scroll_delta().y,
                input.pointer.delta(),
                input.modifiers.alt,
                input.stable_dt.min(0.1),
            )
        });
        let secondary = response.dragged_by(PointerButton::Secondary);
        let middle = response.dragged_by(PointerButton::Middle);
        let zoom = if response.hovered() { scroll } else { 0.0 };
        let pixel = Vec2::new(delta.x, delta.y);
        let turned = self.mouse.take().unwrap_or(pixel);
        self.turning = false;
        self.shown = true;
        self.used = secondary || middle;

        if self.two_d {
            self.velocity = Vec3::ZERO;
            let unit = self.height / response.rect.height().max(1.0);
            if secondary || middle {
                self.center += Vec2::new(-pixel.x, pixel.y) * unit;
            }
            if let (true, Some(pointer)) = (zoom != 0.0, response.hover_pos()) {
                // The point under the mouse stays where it is.
                let offset = pointer - response.rect.center();
                let offset = Vec2::new(offset.x, -offset.y);
                let height = (self.height * (-zoom * 0.003).exp()).clamp(0.05, 5000.0);
                self.center += offset * unit * (1.0 - height / self.height);
                self.height = height;
            }
            return secondary || middle;
        }

        let rotation = self.rotation();
        let orbit = alt && response.dragged_by(PointerButton::Primary);
        self.turning = orbit || secondary;
        self.used |= orbit;
        let mut wanted = Vec3::ZERO;
        if orbit {
            let focus = self.focus();
            self.turn(turned);
            self.position = focus - self.forward() * self.distance;
        } else if secondary {
            self.turn(turned);
            if zoom != 0.0 {
                self.fly_speed = (self.fly_speed * (zoom * 0.004).exp()).clamp(0.2, 500.0);
            }
            let direction = ui.input(|input| {
                let axis = |minus, plus| {
                    input.key_down(plus) as i32 as f32 - input.key_down(minus) as i32 as f32
                };
                let fast = if input.modifiers.shift { 4.0 } else { 1.0 };
                Vec3::new(
                    axis(Key::A, Key::D),
                    axis(Key::Q, Key::E),
                    axis(Key::W, Key::S),
                ) * fast
            });
            wanted = self.rotation() * direction * self.fly_speed;
        } else if middle {
            let unit = 2.0 * (FOV * 0.5).tan() * self.distance / response.rect.height().max(1.0);
            self.position += rotation * Vec3::new(-pixel.x, pixel.y, 0.0) * unit;
        }
        self.fly(wanted, seconds);
        if zoom != 0.0 && !secondary {
            let distance = (self.distance * (-zoom * 0.003).exp()).clamp(0.2, 2000.0);
            self.position += self.forward() * (self.distance - distance);
            self.distance = distance;
        }
        secondary || middle || orbit
    }

    /// Gets faster and slower softly. The way that this makes in `seconds` is worked out
    /// exactly, so it does not matter how many pictures there are.
    fn fly(&mut self, wanted: Vec3, seconds: f32) {
        let time = match wanted == Vec3::ZERO {
            true => SLOWER,
            false => FASTER,
        };
        let left = (-seconds / time).exp();
        let apart = self.velocity - wanted;
        self.position += wanted * seconds + apart * time * (1.0 - left);
        self.velocity = wanted + apart * left;
        if wanted == Vec3::ZERO && self.velocity.length() < self.fly_speed * STANDS {
            self.velocity = Vec3::ZERO;
        }
    }

    fn turn(&mut self, pixel: Vec2) {
        self.yaw -= pixel.x * 0.005;
        self.pitch = (self.pitch - pixel.y * 0.005).clamp(-1.55, 1.55);
    }
}

#[derive(Clone, Copy)]
enum Unit {
    Fixed(f32),
    PerDistance(f32),
}

/// A half-line from the eye into the world.
#[derive(Debug, Clone, Copy)]
pub struct Ray {
    pub origin: Vec3,
    pub direction: Vec3,
}

impl Ray {
    /// Where the ray crosses a plane.
    pub fn plane(&self, point: Vec3, normal: Vec3) -> Option<Vec3> {
        let slope = self.direction.dot(normal);
        if slope.abs() < 1e-4 {
            return None;
        }
        let distance = (point - self.origin).dot(normal) / slope;
        (distance > 0.0).then(|| self.origin + self.direction * distance)
    }

    /// How far along an axis the point closest to the ray is.
    pub fn along(&self, point: Vec3, axis: Vec3) -> Option<f32> {
        let offset = point - self.origin;
        let b = axis.dot(self.direction);
        let slope = 1.0 - b * b;
        (slope > 1e-4).then(|| (b * self.direction.dot(offset) - axis.dot(offset)) / slope)
    }
}

/// Converts between the world and a part of the window.
#[derive(Clone, Copy)]
pub struct Screen {
    pub rect: Rect,
    view_proj: Mat4,
    inverse: Mat4,
    pub eye: Vec3,
    pub forward: Vec3,
    unit: Unit,
}

impl Screen {
    /// `None` behind the camera.
    pub fn project(&self, point: Vec3) -> Option<Pos2> {
        let clip = self.view_proj * point.extend(1.0);
        if clip.w <= 1e-4 {
            return None;
        }
        let ndc = clip / clip.w;
        Some(self.rect.center() + egui::vec2(ndc.x, -ndc.y) * self.rect.size() * 0.5)
    }

    pub fn ray(&self, pointer: Pos2) -> Ray {
        let offset = (pointer - self.rect.center()) / (self.rect.size() * 0.5);
        let at = |depth| {
            self.inverse
                .project_point3(Vec3::new(offset.x, -offset.y, depth))
        };
        let near = at(0.0);
        Ray {
            origin: near,
            direction: (at(0.9) - near).normalize_or(self.forward),
        }
    }

    /// The size of one pixel at this point, in world units.
    pub fn unit_at(&self, point: Vec3) -> f32 {
        match self.unit {
            Unit::Fixed(unit) => unit,
            Unit::PerDistance(unit) => unit * (point - self.eye).dot(self.forward).max(0.01),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flying_starts_and_ends_softly_and_is_the_same_at_any_frame_rate() {
        let flown = |pictures: u32| {
            let mut camera = EditorCamera::default();
            let start = camera.position;
            let each = 1.0 / pictures as f32;
            let mut most = 0.0f32;
            for picture in 0..pictures * 2 {
                let before = camera.velocity;
                let wanted = match picture < pictures {
                    true => Vec3::X * camera.fly_speed,
                    false => Vec3::ZERO,
                };
                camera.fly(wanted, each);
                most = most.max((camera.velocity - before).length());
            }
            assert!(!camera.is_used(), "it stands still in the end");
            (camera.position.x - start.x, most)
        };
        let ((slow, _), (fast, step)) = (flown(30), flown(144));
        assert!((slow - fast).abs() < 0.02, "{slow} and {fast} meters");
        assert!(step < 8.0 * 0.15, "no jerk: {step}");
    }

    #[test]
    fn only_a_held_mouse_turns_it() {
        let mut camera = EditorCamera::default();
        camera.mouse_moved(Vec2::X);
        assert_eq!(camera.mouse, None);
        camera.turning = true;
        camera.mouse_moved(Vec2::X);
        camera.mouse_moved(Vec2::Y);
        assert_eq!(camera.mouse, Some(Vec2::ONE));
    }
}
