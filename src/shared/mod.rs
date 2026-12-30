//! What views have in common: ranges, axes, zooming and colours for data. Nothing in here knows a view.

mod axis;
mod colors;
mod scale;
mod span;
pub(crate) mod zoom;

pub use axis::Axis;
pub(crate) use axis::grouped;
pub use colors::DataColors;
pub(crate) use scale::Scale;
pub use span::Span;

#[cfg(test)]
pub(crate) use {axis::DAY, axis::HOUR, axis::MINUTE, axis::SECOND, colors::contrast, colors::oklab};
