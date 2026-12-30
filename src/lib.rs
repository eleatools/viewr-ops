//! Views for [egui](viewr::egui) that show what happened and when, drawn in the themes of [viewr].
//!
//! ```no_run
//! use viewr_ops::{ActivityBar, Axis, Span};
//!
//! # fn draw(ui: &mut viewr::egui::Ui, whole: Span, counts: &[u32], shown: &mut Option<Span>) {
//! // How much happened when. Dragging on it chooses a range, which your app keeps.
//! ActivityBar::new(whole, counts.len(), |i| counts[i]).axis(Axis::clock()).range(shown).show(ui);
//! # }
//! ```
//!
//! # Your app keeps the data
//!
//! A view is given a count and a function that returns what is at a place, so your data stays as it is, where it is. Views only draw:
//! they do not collect, read or work out anything.
//!
//! # Ranges
//!
//! A [`Span`] is a stretch of time or of positions, and an [`Axis`] says which, and how to write it. The range that is shown is an
//! `Option<Span>` of your app, in which `None` is everything. The app can set it at any time, and learns from the response when the
//! user changed it.
//!
//! # Themes
//!
//! A view uses the nearest theme of viewr: that of the app, of a section, or its own `style`, `palette` and `accent`. For colours of
//! data that go with a theme, there is [`DataColors`].

#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod shared;
mod views;

pub use shared::{Axis, DataColors, Span};
pub use viewr;
pub use views::ActivityBar;

#[cfg(test)]
mod tests;
