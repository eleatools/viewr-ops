use viewr::Status;
use viewr_ops::{Events, Span};

pub const MILLISECOND: i128 = 1_000_000;
/// 2026-10-22 02:14 UTC, in nanoseconds since 1970.
pub const START: i128 = 1_792_635_240_000 * MILLISECOND;
pub const LANES: [&str; 2] = ["web-1", "web-2"];

pub struct Event {
    pub lane: usize,
    pub span: Span,
    /// How many others it is inside of.
    pub depth: usize,
    pub text: &'static str,
    pub status: Option<Status>,
}

/// The events of one lane: their numbers in the list of all, and when they were.
pub struct Row {
    pub numbers: Vec<usize>,
    pub events: Events,
}

/// Made-up requests to two servers, and what each did to answer.
pub fn events() -> Vec<Event> {
    let (warn, error) = (Some(Status::Warn), Some(Status::Error));
    // The lane, the depth, the first and the last millisecond, what it was, and how serious it is.
    let list = [
        (0, 0, 0, 420, "GET /reports", warn),
        (0, 1, 8, 60, "check the session", None),
        (0, 2, 14, 52, "SELECT the session", None),
        (0, 1, 66, 330, "load the reports", warn),
        (0, 2, 72, 300, "SELECT all reports", warn),
        (0, 3, 80, 210, "wait for a lock", warn),
        (0, 2, 304, 326, "count the pages", None),
        (0, 1, 334, 414, "render the page", None),
        (0, 0, 520, 700, "GET /reports/7", None),
        (0, 1, 528, 560, "check the session", None),
        (0, 1, 566, 640, "load the report", None),
        (0, 2, 572, 634, "SELECT the report", None),
        (0, 1, 644, 694, "render the page", None),
        (1, 0, 40, 300, "POST /login", None),
        (1, 1, 48, 84, "find the account", None),
        (1, 1, 90, 270, "hash the password", None),
        (1, 1, 274, 294, "start a session", None),
        (1, 0, 380, 640, "POST /login", error),
        (1, 1, 388, 632, "find the account", error),
        (1, 2, 396, 500, "connect to the database", error),
        (1, 2, 520, 626, "connect again", error),
    ];
    let event = |(lane, depth, from, to, text, status)| {
        let span = Span::new(START + from * MILLISECOND, START + to * MILLISECOND);
        Event { lane, span, depth, text, status }
    };
    list.map(event).into()
}

/// Made once, and kept beside the events.
pub fn rows(events: &[Event]) -> Vec<Row> {
    let row = |lane| {
        let numbers: Vec<usize> = (0..events.len()).filter(|i| events[*i].lane == lane).collect();
        let event = |i: usize| (events[numbers[i]].span, events[numbers[i]].status, events[numbers[i]].depth);
        let events = Events::nested(numbers.len(), event);
        Row { numbers, events }
    };
    (0..LANES.len()).map(row).collect()
}
