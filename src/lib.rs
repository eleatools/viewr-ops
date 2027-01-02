//! [egui](viewr::egui) views for tools that monitor and investigate systems: log viewers, monitoring dashboards, security and incident
//! analysis, packet and file inspectors, and debuggers. They are built on [viewr].
//!
//! ```no_run
//! use viewr_ops::{ActivityBar, Axis, Lane, Span, Timeline};
//!
//! # fn draw(ui: &mut viewr::egui::Ui, whole: Span, counts: &[u32], lanes: &[Lane<'_>], shown: &mut Option<Span>) {
//! // An overview of a whole log. Dragging on it chooses the range that the timeline shows.
//! ActivityBar::new(whole, counts.len(), |i| counts[i]).axis(Axis::clock()).range(shown).show(ui);
//! Timeline::new(lanes).axis(Axis::clock()).range(shown).show(ui);
//! # }
//! ```
//!
//! # Views
//!
//! - [`ActivityBar`]: an overview of activity, to choose a range on.
//! - [`Timeline`]: events in lanes, and what led to what.
//! - [`LineChart`]: metrics over time, with thresholds.
//! - [`Sequence`]: messages between participants, in order.
//! - [`Stream`]: a live log.
//! - [`TreeTable`]: a table of nested rows, such as a process tree.
//! - [`Diff`]: what changed between two versions of a text.
//! - [`HexView`]: the bytes of a file, memory or a packet.
//! - [`Matrix`]: a heat map by row and column.
//! - [`Graph`]: nodes and the links between them.
//!
//! # Data
//!
//! Your app keeps the data. A view takes a count and a function that returns the item at an index, and only draws: collecting and parsing
//! are up to your app.
//!
//! Text, bytes and cells are read only where they are on the screen. Some views read all of something in every frame, and say so. For a
//! timeline and for very long lines, your app prepares [`Events`] and [`Extremes`] once and keeps them.
//!
//! # Ranges
//!
//! A [`Span`] is a stretch of time or of positions, and an [`Axis`] says which, and how to write it. Your app keeps the range as an
//! `Option<Span>`, in which `None` is everything. It can set the range at any time, and the response tells when the user changed it. Views
//! that are given the same range move together.
//!
//! # Selection
//!
//! `select` takes an `Option` of your app. Views that are given the same one show the same choice, and one that your app makes is brought
//! into view, except in a [`LineChart`]. By default items are known by their index. Give them a `key` when they come, go or are sorted, so
//! that the choice stays on the same item.
//!
//! # Changing how a view looks and works
//!
//! What a view draws follows the theme. Where that is not enough, each has `sizes` and, where it fits, `color` for an item, `tooltip` for
//! the text under the pointer, and `menu` for a click with the secondary button. [`Axis::write`] writes dates and times your way, and
//! `controls` changes what the mouse and the keys do, as told at [`Controls`].
//!
//! # Built on viewr
//!
//! The theme of your app is that of the views too, as set with [`viewr::install`], or with [`viewr::follow_system`] to be light or dark like
//! the system. A view can also have its own `style`, `palette` and `accent`. Everything else in [viewr] works beside the views, and
//! [`viewr::DataColors`] gives colours for data that suit the theme.

#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod shared;
mod views;

pub use viewr;
#[doc(no_inline)]
pub use viewr_kit::{Axis, AxisPart, Controls, Extremes, Span};
pub use views::{
    ActivityBar, ActivityBarSizes, Diff, DiffSizes, Events, Graph, GraphSizes, HexView, HexViewSizes, Lane, Line, LineChart,
    LineChartResponse, LineChartSizes, Link, Matrix, MatrixSizes, Region, Sequence, SequenceSizes, Stream, StreamSizes, Threshold,
    Timeline, TimelineResponse, TimelineSizes, TreeRow, TreeTable, TreeTableResponse, TreeTableSizes, ViewResponse,
};

#[cfg(test)]
mod tests;
