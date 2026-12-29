//! What a scene does not use is left out of the programs of pages. A browser with
//! WebGL translates every program anew, and most of that time went into clouds,
//! water, mirror images and bounced light, also where there are none.

/// Parts of the light that a program can do without.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct Features {
    pub clouds: bool,
    /// The pattern of light under it, and what a camera sees in it.
    pub water: bool,
    pub bounce: bool,
    /// Mirror images of other things.
    pub mirrors: bool,
}

impl Features {
    pub const ALL: Self = Self {
        clouds: true,
        water: true,
        bounce: true,
        mirrors: true,
    };
    pub const NONE: Self = Self {
        clouds: false,
        water: false,
        bounce: false,
        mirrors: false,
    };

    pub fn and(self, other: Self) -> Self {
        Self {
            clouds: self.clouds || other.clouds,
            water: self.water || other.water,
            bounce: self.bounce || other.bounce,
            mirrors: self.mirrors || other.mirrors,
        }
    }

    /// The constant `PARTS` in `shaders/frame.wgsl`. It has to be a single one: wgpu
    /// takes several in any order when it looks for a program that it has, and then
    /// a browser translates the same one again and again.
    pub fn constant(self, relief: bool) -> (&'static str, f64) {
        let parts = [self.clouds, self.water, self.bounce, self.mirrors, relief];
        let bits = parts.iter().enumerate();
        let sum: u32 = bits.map(|(bit, there)| (*there as u32) << bit).sum();
        ("PARTS", sum as f64)
    }
}
