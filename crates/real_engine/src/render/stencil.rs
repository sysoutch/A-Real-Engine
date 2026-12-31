//! The stencil buffer: a small number for every pixel, next to its depth. Things
//! can write one where they show, and others only show where a certain one is, or
//! is not. That way a line around something stays outside of it, for example.

use serde::{Deserialize, Serialize};

/// Compares [`Stencil::reference`] with the number of a pixel, in this order.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub enum StencilTest {
    Never,
    Less,
    Equal,
    LessEqual,
    Greater,
    NotEqual,
    GreaterEqual,
    #[default]
    Always,
}

/// What becomes of the number of a pixel.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub enum StencilChange {
    #[default]
    Keep,
    Zero,
    /// It becomes [`Stencil::reference`].
    Replace,
    Invert,
    /// One more, up to 255.
    Increment,
    /// One less, down to 0.
    Decrement,
    /// One more, and 0 after 255.
    IncrementWrap,
    /// One less, and 255 after 0.
    DecrementWrap,
}

/// How a material uses the stencil buffer. Every picture begins with 0 everywhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Stencil {
    /// It only shows where this is true.
    pub test: StencilTest,
    pub reference: u8,
    /// Which bits count for the test.
    pub read: u8,
    /// Which bits may change.
    pub write: u8,
    /// Where the test is not true.
    pub failed: StencilChange,
    /// Where something in front hides it.
    pub hidden: StencilChange,
    /// Where it shows.
    pub shown: StencilChange,
}

impl Default for Stencil {
    fn default() -> Self {
        Self {
            test: StencilTest::Always,
            reference: 0,
            read: u8::MAX,
            write: u8::MAX,
            failed: StencilChange::Keep,
            hidden: StencilChange::Keep,
            shown: StencilChange::Keep,
        }
    }
}

impl Stencil {
    /// Whether it makes any difference.
    pub fn does_something(&self) -> bool {
        let changes = [self.failed, self.hidden, self.shown];
        self.test != StencilTest::Always || changes.iter().any(|&one| one != StencilChange::Keep)
    }

    pub(super) fn state(&self) -> wgpu::StencilState {
        let face = wgpu::StencilFaceState {
            compare: self.test.compare(),
            fail_op: self.failed.operation(),
            depth_fail_op: self.hidden.operation(),
            pass_op: self.shown.operation(),
        };
        wgpu::StencilState {
            front: face,
            back: face,
            read_mask: self.read.into(),
            write_mask: self.write.into(),
        }
    }
}

impl StencilTest {
    fn compare(self) -> wgpu::CompareFunction {
        match self {
            Self::Never => wgpu::CompareFunction::Never,
            Self::Less => wgpu::CompareFunction::Less,
            Self::Equal => wgpu::CompareFunction::Equal,
            Self::LessEqual => wgpu::CompareFunction::LessEqual,
            Self::Greater => wgpu::CompareFunction::Greater,
            Self::NotEqual => wgpu::CompareFunction::NotEqual,
            Self::GreaterEqual => wgpu::CompareFunction::GreaterEqual,
            Self::Always => wgpu::CompareFunction::Always,
        }
    }
}

impl StencilChange {
    fn operation(self) -> wgpu::StencilOperation {
        match self {
            Self::Keep => wgpu::StencilOperation::Keep,
            Self::Zero => wgpu::StencilOperation::Zero,
            Self::Replace => wgpu::StencilOperation::Replace,
            Self::Invert => wgpu::StencilOperation::Invert,
            Self::Increment => wgpu::StencilOperation::IncrementClamp,
            Self::Decrement => wgpu::StencilOperation::DecrementClamp,
            Self::IncrementWrap => wgpu::StencilOperation::IncrementWrap,
            Self::DecrementWrap => wgpu::StencilOperation::DecrementWrap,
        }
    }
}
