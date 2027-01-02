//! Where the events of a lane are, worked out once and asked for in every frame.

use crate::shared::{draw::severity, first};
use viewr::Status;
use viewr_kit::{Fold, Levels, Scale, Span};

/// The most rows that events of a lane are spread over. What overlaps even then shares the last one.
const ROWS: usize = 6;
/// The same for events that are nested, which have a row for each depth.
const DEPTHS: usize = 64;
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
///
/// # Nested events
///
/// [`nested`](Self::nested) is for events inside others, such as the calls that a request makes, or the children of a process. Your app says
/// how deep each is, and each depth has a row of its own:
///
/// ```
/// # struct Call { from: i128, to: i128, depth: usize }
/// # fn index(calls: &[Call]) {
/// use viewr_ops::{Events, Span};
///
/// let events = Events::nested(calls.len(), |i| (Span::new(calls[i].from, calls[i].to), None, calls[i].depth));
/// # }
/// ```
///
/// Events of the same depth that overlap cover each other, so give each thread or task a lane of its own. There are 64 rows at most, and what
/// is deeper shares the last one.
#[derive(Debug, Clone, Default)]
pub struct Events {
    spans: Vec<Span>,
    severities: Vec<u8>,
    /// The row each is on.
    rows_of: Vec<u8>,
    /// Whether that is how deep it is, rather than where it has room.
    nested: bool,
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
        let (spans, severities) = (0..count).map(event).map(|(span, status)| (span, severity(status) as u8)).unzip();
        Self { rows_of: vec![0; count], spans, severities, ..Self::default() }.placed()
    }

    /// This many events inside each other. `event` gives the span of one, its status if it has one, and how deep it is, from 0, by its index.
    pub fn nested(count: usize, event: impl Fn(usize) -> (Span, Option<Status>, usize)) -> Self {
        let mut out = Self { nested: true, ..Self::default() };
        for (span, status, depth) in (0..count).map(event) {
            out.add(span, status, depth);
        }
        out.placed()
    }

    fn add(&mut self, span: Span, status: Option<Status>, row: usize) {
        self.spans.push(span);
        self.severities.push(severity(status) as u8);
        self.rows_of.push(row.min(DEPTHS - 1) as u8);
    }

    /// Puts all events on their rows.
    fn placed(mut self) -> Self {
        let out = &mut self;
        let mut order: Vec<usize> = (0..out.len()).collect();
        // Quick when they are in order already, as they mostly are.
        order.sort_by_key(|e| out.spans[*e].start());
        order.into_iter().for_each(|event| out.place(event));
        self
    }

    /// Adds an event at the end, at depth 0 if they are nested. This is quick unless many of the others start after it.
    pub fn push(&mut self, span: Span, status: Option<Status>) {
        self.insert(span, status, 0);
    }

    /// Adds an event at this depth, when it is known: one that others are inside of can come after them. It is quick unless many others of
    /// that depth start after it. Events that were not nested keep their rows.
    pub fn push_nested(&mut self, span: Span, status: Option<Status>, depth: usize) {
        self.nested = true;
        self.insert(span, status, depth);
    }

    fn insert(&mut self, span: Span, status: Option<Status>, depth: usize) {
        let event = self.spans.len();
        self.add(span, status, depth);
        let (mut later, own) = (Vec::new(), self.row_of(event));
        // Only what has no row of its own may have to go elsewhere.
        for (_, row) in self.rows.iter_mut().enumerate().filter(|(i, _)| !self.nested || *i == own) {
            let stays = row.events.partition_point(|e| self.spans[*e].start() <= span.start());
            if stays < row.events.len() {
                later.extend(row.events.drain(stays..));
                row.ends.truncate(stays, |at| ends(&self.spans, &self.severities, row.events[at]));
            }
        }
        // Rows are filled from the first one on, so those that are empty now are the last.
        if !self.nested {
            self.rows.retain(|row| !row.events.is_empty());
        }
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

    /// Puts an event that starts after the others on the row of its depth, or on the first one where nothing is in its way.
    fn place(&mut self, event: usize) {
        let span = self.spans[event];
        let row = if self.nested { self.row_of(event) } else { self.free(span) };
        if self.rows.len() <= row {
            self.rows.resize_with(row + 1, Row::default);
        }
        let ends = ends(&self.spans, &self.severities, event);
        self.rows[row].events.push(event);
        self.rows[row].ends.push(ends);
        self.rows_of[event] = row as u8;
        self.whole = Some(self.whole.map_or(span, |w| Span::new(w.start().min(span.start()), w.end().max(span.end()))));
    }

    /// The first row where nothing is in the way of one that starts after the others, or the last there can be.
    fn free(&self, span: Span) -> usize {
        let free = self.rows.iter().position(|row| row.events.last().is_none_or(|last| self.spans[*last].end() <= span.start()));
        free.unwrap_or(self.rows.len().min(ROWS - 1))
    }

    /// The most rows there can be, of which the last takes the rest.
    fn most(&self) -> usize {
        if self.nested { DEPTHS } else { ROWS }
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
            if to - at > 1 && row + 1 < self.most() && self.spans[events[to - 1]].len() > cell.unsigned_abs() {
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

    /// Events by when they start. Of those that start together, one comes before what is inside it.
    fn order(&self, event: usize) -> (i128, usize, usize) {
        (self.spans[event].start(), if self.nested { self.row_of(event) } else { 0 }, event)
    }

    /// The event that starts next after this one, or before it, on any row.
    pub(crate) fn beside(&self, event: usize, forward: bool) -> Option<usize> {
        let order = |e: usize| self.order(e);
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
        self.rows.iter().filter_map(first).min_by_key(|e| self.order(*e))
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
