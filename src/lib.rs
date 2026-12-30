//! Views for [egui](viewr::egui) that show what happened, when, and what was involved, drawn in the themes of [viewr].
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
//! # Views
//!
//! - [`ActivityBar`]: how much happened when, as a thin strip to choose a range on.
//! - [`Timeline`]: events in lanes, and what led to what.
//! - [`LineChart`]: values over time, with the levels they should stay below.
//! - [`Stream`]: lines that keep coming, such as those of a log.
//! - [`TreeTable`]: a table whose rows are inside each other, such as processes.
//! - [`HexView`]: the bytes of a file, of memory or of a packet.
//! - [`Matrix`]: how much there is for each row and column, as colours.
//! - [`Graph`]: things and the links between them.
//!
//! # Your app keeps the data
//!
//! A view is given a count and a function that returns what is at a place, so your data stays as it is, where it is. Views only draw:
//! they do not collect, read or work out anything.
//!
//! Only what is on the screen is asked for, so that much data is as quick to draw as little. Where that takes some preparation, your app
//! makes it once and keeps it: [`Events`] for a timeline, and [`Extremes`] for a very long line.
//!
//! # What is chosen
//!
//! A view in which something can be chosen has a `select`, which is given an `Option` of your app. Views that are given the same one show
//! the same choice, and what your app chooses is brought into view. By default things are known by their place; with a `key`, they are known
//! by what you know them by, so that the choice stays right when others come and go.
//!
//! # Ranges
//!
//! A [`Span`] is a stretch of time or of positions, and an [`Axis`] says which, and how to write it. The range that is shown is an
//! `Option<Span>` of your app, in which `None` is everything. The app can set it at any time, and learns from the response when the
//! user changed it. Views that are given the same range move together.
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
pub use views::{
    ActivityBar, Events, Extremes, Graph, HexView, Lane, Line, LineChart, LineChartResponse, Link, Matrix, Region, Stream, Threshold,
    Timeline, TimelineResponse, TreeRow, TreeTable, TreeTableResponse, ViewResponse,
};

#[cfg(test)]
mod tests;
