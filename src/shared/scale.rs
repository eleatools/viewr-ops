//! Where values are on the screen.

use super::Span;

/// A span laid out from left to right.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Scale {
    pub span: Span,
    pub left: f32,
    pub right: f32,
}

/// What lies far outside is held this many widths away, as larger numbers upset the drawing.
const FURTHEST: f64 = 4.0;

impl Scale {
    /// Where a value is. Distances are taken in whole numbers before they are rounded, so it is as exact far from zero as near it.
    pub fn x(self, value: i128) -> f32 {
        let from = self.span.start().abs_diff(value) as f64 / self.span.len().max(1) as f64;
        let part = if value < self.span.start() { -from } else { from };
        (f64::from(self.left) + part.clamp(-FURTHEST, FURTHEST) * f64::from(self.right - self.left)) as f32
    }

    /// The value at a place, or at the nearest end when it is outside.
    pub fn value(self, x: f32) -> i128 {
        let part = f64::from(x - self.left) / f64::from((self.right - self.left).max(f32::EPSILON));
        self.span.part(part)
    }

    /// How exact a moment can be seen: 1, 10, 100 and so on.
    pub fn exact(self) -> i128 {
        let point = self.span.len() / (self.right - self.left).max(1.0) as u128;
        10_i128.pow(i128::try_from(point).unwrap_or(i128::MAX).max(1).ilog10())
    }
}

impl Span {
    /// The value this part of the way, from 0 to 1.
    pub(crate) fn part(self, part: f64) -> i128 {
        let from = (part.clamp(0.0, 1.0) * self.len() as f64).round() as u128;
        self.start().saturating_add_unsigned(from.min(self.len()))
    }
}
