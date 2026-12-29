//! What a scene does not use is left out of its programs. A browser with WebGL
//! translates every program anew, and most of that time went into clouds, water,
//! mirror images and bounced light, also where there are none.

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

    /// For the constants in `shaders/frame.wgsl`.
    pub fn constants(self) -> [(&'static str, f64); 4] {
        [
            ("HAS_CLOUDS", self.clouds),
            ("HAS_WATER", self.water),
            ("HAS_BOUNCE", self.bounce),
            ("HAS_MIRRORS", self.mirrors),
        ]
        .map(|(name, there)| (name, there as u32 as f64))
    }
}
