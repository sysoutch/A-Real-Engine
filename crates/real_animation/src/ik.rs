//! Bends arms and legs so that they reach a place (inverse kinematics).

use real_engine::prelude::*;

/// Where the joints of an arm or a leg are in the world.
#[derive(Debug, Clone, Copy)]
pub struct Limb {
    /// Shoulder or hip.
    pub root: Vec3,
    /// Elbow or knee.
    pub middle: Vec3,
    /// Palm or sole.
    pub tip: Vec3,
}

/// How far the two bones of a [`Limb`] turn in the world.
#[derive(Debug, Clone, Copy)]
pub struct Bend {
    pub upper: Quat,
    pub lower: Quat,
}

/// A limb is never stretched fully, because it would snap back and forth then.
const STRETCH: f32 = 0.998;

impl Limb {
    /// Turns the bones so that the tip comes to `target`, or as close as it gets.
    /// The middle joint points to `toward`.
    pub fn reach(&self, target: Vec3, toward: Vec3) -> Bend {
        let upper = self.middle - self.root;
        let lower = self.tip - self.middle;
        let (first, second) = (upper.length(), lower.length());
        let still = Bend {
            upper: Quat::IDENTITY,
            lower: Quat::IDENTITY,
        };
        let way = target - self.root;
        if first < 1e-5 || second < 1e-5 || way.length() < 1e-5 || !way.is_finite() {
            return still;
        }
        let ahead = way.normalize();
        let least = (first - second).abs() + first * 1e-3;
        let far = way.length().clamp(least, (first + second) * STRETCH);
        let aside = toward.reject_from_normalized(ahead);
        let aside = aside
            .try_normalize()
            .unwrap_or_else(|| ahead.any_orthonormal_vector());
        // The law of cosines.
        let cos = (first * first + far * far - second * second) / (2.0 * first * far);
        let cos = cos.clamp(-1.0, 1.0);
        let middle = ahead * cos + aside * (1.0 - cos * cos).max(0.0).sqrt();
        let turn = Quat::from_rotation_arc(upper / first, middle.normalize());
        let end = (ahead * far - middle * first).normalize_or(ahead);
        let after = Quat::from_rotation_arc((turn * lower / second).normalize(), end);
        Bend {
            upper: turn,
            lower: (after * turn).normalize(),
        }
    }

    /// To where the middle joint points now. Short if the limb is nearly straight.
    pub fn bent(&self) -> Vec3 {
        let line = (self.tip - self.root).normalize_or_zero();
        let middle = self.middle - self.root;
        middle - line * middle.dot(line)
    }

    /// The places of the joints after a [`Bend`].
    pub fn after(&self, bend: &Bend) -> Limb {
        let middle = self.root + bend.upper * (self.middle - self.root);
        Limb {
            root: self.root,
            middle,
            tip: middle + bend.lower * (self.tip - self.middle),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_limb_reaches_what_is_close_and_stretches_to_what_is_far() {
        let arm = Limb {
            root: Vec3::new(0.2, 1.2, 0.0),
            middle: Vec3::new(0.25, 0.9, 0.0),
            tip: Vec3::new(0.3, 0.65, 0.05),
        };
        let long = |limb: &Limb| {
            let upper = limb.root.distance(limb.middle);
            (upper, limb.middle.distance(limb.tip))
        };
        for target in [
            Vec3::new(0.3, 1.3, -0.4),
            Vec3::new(-0.1, 1.0, -0.2),
            Vec3::new(0.2, 0.8, 0.3),
        ] {
            let there = arm.after(&arm.reach(target, Vec3::NEG_Y));
            assert!(there.tip.distance(target) < 1e-3, "{there:?}");
            let (now, before) = (long(&there), long(&arm));
            assert!((now.0 - before.0).abs() < 1e-4 && (now.1 - before.1).abs() < 1e-4);
            assert!(there.bent().y < 0.0, "the elbow is up: {there:?}");
        }
        let far = arm.root + Vec3::X * 9.0;
        let there = arm.after(&arm.reach(far, Vec3::NEG_Y));
        let (first, second) = long(&arm);
        assert!((there.tip.x - arm.root.x) > (first + second) * 0.99);
        // Nothing breaks if it is where the arm begins.
        let there = arm.after(&arm.reach(arm.root, Vec3::NEG_Y));
        assert!(there.tip.is_finite());
    }
}
