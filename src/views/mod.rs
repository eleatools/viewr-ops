//! The views. Each finds its theme by itself, is drawn with `show`, and knows of no other.

mod activity_bar;
mod diff;
mod graph;
mod hex_view;
mod line_chart;
mod matrix;
mod sequence;
mod stream;
mod timeline;
mod tree_table;

pub use activity_bar::{ActivityBar, ActivityBarSizes};
pub use diff::{Diff, DiffSizes};
pub use graph::{Graph, GraphSizes};
#[cfg(test)]
pub(crate) use graph::{LINKED, placed};
pub use hex_view::{HexView, HexViewSizes, Region};
pub use line_chart::{Line, LineChart, LineChartResponse, LineChartSizes, Threshold};
pub use matrix::{Matrix, MatrixSizes};
pub use sequence::{Sequence, SequenceSizes};
pub use stream::{Stream, StreamSizes};
pub use timeline::{Events, Lane, Link, Timeline, TimelineResponse, TimelineSizes};
pub use tree_table::{TreeRow, TreeTable, TreeTableResponse, TreeTableSizes};

/// What the user did in a view in which something can be chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct ViewResponse<K> {
    /// The user chose something else, or nothing.
    pub selected: bool,
    /// What was double-clicked, or what was chosen when Enter was pressed. In a [`Diff`], also lines left out that were clicked.
    pub opened: Option<K>,
}
