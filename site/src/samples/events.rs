use viewr::Status;
use viewr_ops::{Events, Span};

pub const MINUTE: i128 = 60 * 1_000_000_000;
/// 2026-10-22 02:00 UTC, in nanoseconds since 1970.
pub const START: i128 = 1_792_634_400 * 1_000_000_000;
pub const LANES: [&str; 4] = ["Logins", "Sessions", "Processes", "Network"];

pub struct Event {
    pub lane: usize,
    pub span: Span,
    pub text: &'static str,
    pub status: Option<Status>,
}

/// The events of one lane: their numbers in the list of all, and when they were.
pub struct Row {
    pub numbers: Vec<usize>,
    pub events: Events,
}

/// Made-up events, in the order in which they began.
pub fn events() -> Vec<Event> {
    let (warn, error) = (Some(Status::Warn), Some(Status::Error));
    // The lane, the first and the last minute, what it was, and how serious it is.
    let mut list = vec![
        (0, 75, 75, "maria logged in from 203.0.113.7", error),
        (0, 125, 125, "wrong password for jonas", warn),
        (1, 75, 163, "maria on web-1 from 203.0.113.7", error),
        (2, 0, 10, "nightly backup", None),
        (2, 84, 90, "database shell", warn),
        (2, 94, 107, "archive tool on /srv/customers", error),
        (3, 22, 38, "web traffic", None),
        (3, 60, 72, "web traffic", None),
        (3, 109, 131, "upload to 198.51.100.20, 1.2 GB", error),
        (3, 168, 176, "web traffic", None),
    ];
    list.extend((38..75).map(|minute| (0, minute, minute, "wrong password for maria", warn)));
    list.sort_by_key(|(_, from, ..)| *from);
    let event = |(lane, from, to, text, status)| {
        let span = Span::new(START + from * MINUTE, START + to * MINUTE);
        Event { lane, span, text, status }
    };
    list.into_iter().map(event).collect()
}

/// Made once, and kept beside the events.
pub fn rows(events: &[Event]) -> Vec<Row> {
    let row = |lane| {
        let numbers: Vec<usize> = (0..events.len()).filter(|i| events[*i].lane == lane).collect();
        let event = |i: usize| (events[numbers[i]].span, events[numbers[i]].status);
        let events = Events::new(numbers.len(), event);
        Row { numbers, events }
    };
    (0..LANES.len()).map(row).collect()
}
