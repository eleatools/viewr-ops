//! What views have in common: ranges, axes, zooming, scrolling and colours for data. Nothing in here knows a view.

mod axis;
mod colors;
pub(crate) mod controls;
pub(crate) mod draw;
mod find;
mod levels;
pub(crate) mod menu;
pub(crate) mod rows;
mod ruler;
mod scale;
pub(crate) mod scroll;
pub(crate) mod sizes;
mod span;
pub(crate) mod zoom;

pub use axis::{Axis, AxisPart};
pub(crate) use axis::{MILLISECOND, grouped, number};
pub use colors::DataColors;
pub(crate) use colors::readable_on;
pub use controls::Controls;
pub(crate) use find::{choose, find, first};
pub(crate) use levels::{Fold, Levels};
pub(crate) use ruler::Ruler;
pub(crate) use scale::Scale;
pub use span::Span;

#[cfg(test)]
pub(crate) use {axis::DAY, axis::HOUR, axis::MINUTE, axis::SECOND, colors::contrast, colors::oklab};
