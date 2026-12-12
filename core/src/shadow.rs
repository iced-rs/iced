use crate::{Color, Vector};

/// A shadow.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Shadow {
    /// The color of the shadow.
    pub color: Color,

    /// The offset of the shadow.
    pub offset: Vector,

    /// The blur radius of the shadow.
    ///
    /// The renderers interpret it as twice the standard deviation of a
    /// Gaussian blur, cutting the blur off at 2.5 times the deviation.
    pub blur_radius: f32,
}
