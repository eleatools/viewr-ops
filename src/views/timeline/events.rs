//! Where the events of a lane are, worked out once and asked for in every frame.

use crate::shared::{Fold, Levels, Scale, Span, draw::severity, first};
use viewr::Status;

/// The most rows that events of a lane are spread over. What overlaps even then shares the last one.
const ROWS: usize = 6;
/// How many events that began before what is shown are counted. Beyond that, there are many.
const MANY: usize = 100;

/// When the events of a [`Lane`](crate::Lane) happened, and which are serious. Make it once, keep it beside your events,
/// [`push`](Self::push) new ones, and make it anew after any other change.
///
/// ```
/// # struct Login { from: i128, to: i128, failed: bool }
/// # fn index(logins: &[Login]) {
/// use viewr::Status;
/// use viewr_ops::{Events, Span};
///
/// let events = Events::new(logins.len(), |i| {
///     let login = &logins[i];
///     (Span::new(login.from, login.to), login.failed.then_some(Status::Error))
/// });
/// # }
/// ```
///
/// With it, a [`Timeline`](crate::Timeline) looks at only a few of a million events in each frame, and still finds one that began long ago
/// and goes on, or an error among a thousand others on the same pixel.
///
/// Events can come in any order. Those that overlap go on rows below each other, six at most.
#[derive(Debug, Clone, Default)]
pub struct Events {
    spans: Vec<Span>,
    severities: Vec<u8>,
    /// The row each is on.
    rows_of: Vec<u8>,
    rows: Vec<Row>,
    whole: Option<Span>,
}

/// Events on one row, by where they start.
#[derive(Debug, Clone, Default)]
struct Row {
    events: Vec<usize>,
    ends: Levels<Ends>,
}

/// The latest end among some events of each severity, and [`NEVER`] where there are none.
#[derive(Debug, Clone, Copy)]
struct Ends([i128; 5]);

const NEVER: i128 = i128::MIN;

impl Fold for Ends {
    const NONE: Self = Self([NEVER; 5]);
    fn with(self, other: Self) -> Self {
        Self(std::array::from_fn(|i| self.0[i].max(other.0[i])))
    }
}

impl Ends {
    fn latest(self) -> i128 {
        self.0.into_iter().max().unwrap_or(NEVER)
    }
    /// The most serious that ends after this.
    fn worst(self, after: i128) -> Option<usize> {
        self.0.iter().rposition(|end| *end > after)
    }
}

/// What is drawn in one place: an event, or several that are too close together to tell apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Found {
    /// The most serious of them, or the first of those that are equally so.
    pub event: usize,
    pub severity: usize,
    pub count: usize,
    /// There are more than were counted.
    pub more: bool,
    /// From the first start to the last end.
    pub span: Span,
}

impl Events {
    /// This many events. `event` gives the span of one, and its status if it has one, by its index. An empty span, such as a
    /// [`Span::moment`], is an event without a duration.
    pub fn new(count: usize, event: impl Fn(usize) -> (Span, Option<Status>)) -> Self {
        let (spans, severities): (Vec<_>, Vec<_>) = (0..count).map(event).map(|(span, status)| (span, severity(status) as u8)).unzip();
        let mut out = Self { rows_of: vec![0; count], spans, severities, rows: Vec::new(), whole: None };
        let mut order: Vec<usize> = (0..count).collect();
        // Quick when they are in order already, as they mostly are.
        order.sort_by_key(|e| out.spans[*e].start());
        order.into_iter().for_each(|event| out.place(event));
        out
    }

    /// Adds an event at the end. This is quick unless many of the others start after it.
    pub fn push(&mut self, span: Span, status: Option<Status>) {
        let event = self.spans.len();
        self.spans.push(span);
        self.severities.push(severity(status) as u8);
        self.rows_of.push(0);
        let mut later = Vec::new();
        for row in &mut self.rows {
            let stays = row.events.partition_point(|e| self.spans[*e].start() <= span.start());
            if stays < row.events.len() {
                later.extend(row.events.drain(stays..));
                row.ends.truncate(stays, |at| ends(&self.spans, &self.severities, row.events[at]));
            }
        }
        // Rows are filled from the first one on, so those that are empty now are the last.
        self.rows.retain(|row| !row.events.is_empty());
        later.sort_by_key(|e| (self.spans[*e].start(), *e));
        self.place(event);
        later.into_iter().for_each(|event| self.place(event));
    }

    /// How many there are.
    pub fn len(&self) -> usize {
        self.spans.len()
    }
    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.spans.is_empty()
    }
    /// From the first start to the last end.
    pub fn whole(&self) -> Option<Span> {
        self.whole
    }

    /// Puts an event that starts after the others on the first row where nothing is in its way.
    fn place(&mut self, event: usize) {
        let span = self.spans[event];
        let free = self.rows.iter().position(|row| row.events.last().is_none_or(|last| self.spans[*last].end() <= span.start()));
        let row = free.unwrap_or_else(|| {
            if self.rows.len() < ROWS {
                self.rows.push(Row::default());
            }
            self.rows.len() - 1
        });
        let ends = ends(&self.spans, &self.severities, event);
        self.rows[row].events.push(event);
        self.rows[row].ends.push(ends);
        self.rows_of[event] = row as u8;
        self.whole = Some(self.whole.map_or(span, |w| Span::new(w.start().min(span.start()), w.end().max(span.end()))));
    }

    pub(crate) fn rows(&self) -> usize {
        self.rows.len().max(1)
    }
    pub(crate) fn row_of(&self, event: usize) -> usize {
        usize::from(self.rows_of[event])
    }
    pub(crate) fn span(&self, event: usize) -> Option<Span> {
        self.spans.get(event).copied()
    }
    pub(crate) fn severity(&self, event: usize) -> usize {
        usize::from(self.severities[event])
    }

    /// What to draw on a row, from left to right, with nothing closer together than `apart` points. The cost depends on the width of the
    /// screen, not on the number of events.
    pub(crate) fn found(&self, row: usize, scale: Scale, apart: f32) -> Vec<Found> {
        let Some(Row { events, ends: levels }) = self.rows.get(row) else { return Vec::new() };
        let (shown, mut out) = (scale.span, Vec::new());
        let start = |at: usize| self.spans[events[at]].start();
        let leaf = |at: usize| ends(&self.spans, &self.severities, events[at]);
        let began = events.partition_point(|e| self.spans[*e].start() < shown.start());

        // Those that began before and still go on.
        let before = levels.fold(0, began, leaf);
        if let Some(severity) = before.worst(shown.start()) {
            let worst = levels.first(0, began, leaf, |e| e.0[severity] > shown.start()).unwrap_or(0);
            let (mut count, mut at, mut from) = (0, 0, shown.start());
            while count < MANY
                && let Some(next) = levels.first(at, began, leaf, |e| e.latest() > shown.start())
            {
                (count, at, from) = (count + 1, next + 1, from.min(start(next)));
            }
            out.push(Found { event: events[worst], severity, count, more: count == MANY, span: Span::new(from, before.latest()) });
        }

        // Counted from 0 rather than from the view, so that groups stay the same while it moves.
        let cell = (f64::from(apart / (scale.right - scale.left).max(1.0)) * shown.len() as f64).ceil().max(1.0) as i128;
        let next = |from: i128| from.div_euclid(cell).saturating_add(1).saturating_mul(cell);
        let (mut at, end) = (began, next(shown.end()));
        while at < events.len() && start(at) < end {
            let next = next(start(at));
            let mut to = beyond(at + 1, events.len(), |i| start(i) < next);
            // One that goes on for longer is told from the short ones before it.
            if to - at > 1 && row + 1 < ROWS && self.spans[events[to - 1]].len() > cell.unsigned_abs() {
                to -= 1;
            }
            let all = levels.fold(at, to, leaf);
            let severity = all.worst(NEVER).unwrap_or(0);
            let worst = if to - at == 1 { at } else { levels.first(at, to, leaf, |e| e.0[severity] > NEVER).unwrap_or(at) };
            let span = Span::new(start(at), all.latest());
            out.push(Found { event: events[worst], severity, count: to - at, more: false, span });
            at = to;
        }
        out
    }

    /// The event that starts next after this one, or before it, on any row.
    pub(crate) fn beside(&self, event: usize, forward: bool) -> Option<usize> {
        let order = |e: usize| (self.spans[e].start(), e);
        let here = order(event);
        let near = self.rows.iter().filter_map(|row| {
            if forward {
                row.events.get(row.events.partition_point(|e| order(*e) <= here))
            } else {
                row.events[..row.events.partition_point(|e| order(*e) < here)].last()
            }
        });
        let near = near.copied();
        if forward { near.min_by_key(|e| order(*e)) } else { near.max_by_key(|e| order(*e)) }
    }

    /// The first event that starts at this moment or after it.
    pub(crate) fn from(&self, moment: i128) -> Option<usize> {
        let first = |row: &Row| row.events.get(row.events.partition_point(|e| self.spans[*e].start() < moment)).copied();
        self.rows.iter().filter_map(first).min_by_key(|e| (self.spans[*e].start(), *e))
    }
}

/// The first place from `from` on for which `holds` is false, when it is true for all before that. It is mostly near, so the search starts
/// there.
fn beyond(from: usize, count: usize, holds: impl Fn(usize) -> bool) -> usize {
    let (mut low, mut step) = (from, 1);
    while low < count && holds((low + step - 1).min(count - 1)) {
        low = (low + step).min(count);
        step *= 2;
    }
    first(low..(low + step - 1).min(count), holds)
}

/// When an event ends, by its severity.
fn ends(spans: &[Span], severities: &[u8], event: usize) -> Ends {
    let mut ends = Ends::NONE;
    ends.0[usize::from(severities[event])] = spans[event].end().max(NEVER + 1);
    ends
}
