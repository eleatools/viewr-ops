use super::{
    Demo, activity_bar::ActivityBarDemo, diff::DiffDemo, graph::GraphDemo, hex_view::HexViewDemo, line_chart::LineChartDemo,
    linked::Linked, matrix::MatrixDemo, sequence::SequenceDemo, stream::StreamDemo, timeline::TimelineDemo, tree_table::TreeTableDemo,
};

/// A view with its page.
pub struct Part {
    pub name: &'static str,
    pub group: &'static str,
    pub about: &'static str,
    /// Its pages in the documentation, with the crate when that is not viewr-ops.
    pub reference: &'static [&'static str],
    pub demo: fn() -> Box<dyn Demo>,
    /// The view with its options in every way that changes the code.
    #[cfg(test)]
    pub all: fn() -> Vec<Box<dyn Demo>>,
}

pub const GROUPS: [&str; 4] = ["Combined", "Time", "Details", "Relations"];

macro_rules! part {
    ($name:literal, $group:literal, $demo:ty, $reference:expr, $about:literal) => {
        Part {
            name: $name,
            group: $group,
            about: $about,
            reference: &$reference,
            demo: || Box::new(<$demo>::default()),
            #[cfg(test)]
            all: || <$demo>::all().into_iter().map(|demo| Box::new(demo) as Box<dyn Demo>).collect(),
        }
    };
}

pub const PARTS: [Part; 11] = [
    part!(
        "Linked views",
        "Combined",
        Linked,
        ["struct.ActivityBar", "struct.Timeline", "struct.Stream", "viewr_kit::struct.Span"],
        "Your app keeps one range and one selection, and gives them to every view. Drag over the bar at the top, or click an event, and the others follow."
    ),
    part!(
        "Activity bar",
        "Time",
        ActivityBarDemo,
        ["struct.ActivityBar", "viewr_kit::struct.Axis", "viewr_kit::struct.Span"],
        "An overview of activity, to choose a range on. Drag over it, then drag the range or its ends."
    ),
    part!(
        "Timeline",
        "Time",
        TimelineDemo,
        ["struct.Timeline", "struct.Lane", "struct.Events", "struct.Link"],
        "Events in lanes, and what led to what. Drag to move, zoom with Ctrl and the wheel, and double-click a mark that stands for several. Right-click an event for its menu."
    ),
    part!(
        "Line chart",
        "Time",
        LineChartDemo,
        ["struct.LineChart", "struct.Line", "struct.Threshold", "viewr_kit::struct.Extremes"],
        "Metrics over time, with thresholds and gaps. Drag to move, and zoom with Ctrl and the wheel."
    ),
    part!(
        "Stream",
        "Details",
        StreamDemo,
        ["struct.Stream"],
        "A live log. It follows the newest line until you scroll away or choose a line. Right-click a line for its menu, and search in the options."
    ),
    part!(
        "Sequence",
        "Details",
        SequenceDemo,
        ["struct.Sequence"],
        "Who said what to whom, in order, such as the calls between services. Click a message to choose it, and right-click it for its menu."
    ),
    part!(
        "Tree table",
        "Details",
        TreeTableDemo,
        ["struct.TreeTable", "struct.TreeRow"],
        "A table of nested rows, such as a process tree. The left and right arrows close and open a row."
    ),
    part!(
        "Diff",
        "Details",
        DiffDemo,
        ["struct.Diff"],
        "What changed between two versions of a text, such as a configuration before and after. Click the dots to see the lines left out, click a row to choose it, and right-click it for its menu."
    ),
    part!(
        "Hex view",
        "Details",
        HexViewDemo,
        ["struct.HexView", "struct.Region"],
        "The bytes of a file, memory or a packet. Drag to choose some, or click the name of a region."
    ),
    part!("Matrix", "Relations", MatrixDemo, ["struct.Matrix"], "A heat map by row and column, such as failed logins by day and hour."),
    part!(
        "Graph",
        "Relations",
        GraphDemo,
        ["struct.Graph"],
        "Nodes and the links between them. Click a node to see what it is linked to, drag it to put it somewhere else, and right-click it for its menu."
    ),
];
