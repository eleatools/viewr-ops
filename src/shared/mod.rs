//! What views have in common that is not in viewr-kit. Nothing in here knows a view.

pub(crate) mod draw;
mod find;
pub(crate) mod rows;
pub(crate) mod scroll;

pub(crate) use find::{find, first};
