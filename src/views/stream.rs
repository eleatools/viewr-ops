//! Lines of text that keep coming.

use super::{Overrides, ViewResponse};
use crate::shared::{
    Axis, MILLISECOND, Span,
    draw::{
        HAIRLINE, ROUNDEST, STATUSES, behind, mono_font, one_line, ring, row_height, scaled, severity, small_font, status_mark, text_at,
        usable,
    },
    find, grouped,
    scroll::{self, Extent},
};
use std::sync::Arc;
use viewr::{
    Status, Theme,
    egui::{Align2, Color32, Event, EventFilter, Id, Rect, Role, Sense, Stroke, Ui, UiBuilder, UiKind, WidgetInfo, pos2, vec2},
    tooltip,
};

/// The height without anything that says otherwise, in lines.
const LINES: f32 = 12.0;
/// The space above and below a line, between its parts, and at the sides.
const ABOVE: f32 = 3.0;
const BETWEEN: f32 = 12.0;
const SIDE: f32 = 6.0;
const NARROWEST: f32 = 80.0;
/// The size of the mark of a status, from its middle to its edge.
const MARK: f32 = 4.5;
/// The most of the width that the sources take.
const SOURCES: f32 = 0.22;
/// The space inside and around the button that goes to the end.
const PILL: viewr::egui::Vec2 = vec2(10.0, 4.0);
const PILL_AWAY: f32 = 8.0;

type Moment<'a> = Box<dyn Fn(usize) -> i128 + 'a>;

/// Lines that keep coming, such as those of a log, with the newest at the bottom.
///
/// ```
/// # struct Entry { at: i128, unit: String, text: String }
/// # struct App { log: Vec<Entry>, chosen: Option<usize> }
/// # fn draw(ui: &mut viewr::egui::Ui, app: &mut App) {
/// use viewr_ops::{Axis, Stream};
///
/// let log = &app.log;
/// Stream::new(log.len(), |i| &log[i].text)
///     .at(Axis::clock(), |i| log[i].at)
///     .source(|i| &log[i].unit)
///     .select(&mut app.chosen)
///     .show(ui);
/// # }
/// ```
///
/// It follows the newest line until the user scrolls away from it or chooses a line. It then stays where it is, says how many lines came
/// since, and follows again once the user is back at the end. Only the lines on the screen are asked for, so there can be millions.
///
/// Each line is on one row, with line breaks and characters that would hide something shown as dots. The whole text of one that is cut
/// off is shown under the pointer.
///
/// # Keys
///
/// The arrows, Page Up, Page Down, Home and End choose another line, or scroll when lines cannot be chosen. Enter opens the chosen line,
/// and Ctrl+C copies it.
#[must_use = "nothing is drawn without `show`"]
pub struct Stream<'a, K = usize> {
    count: usize,
    text: Box<dyn Fn(usize) -> String + 'a>,
    at: Option<(Axis<'a>, Moment<'a>)>,
    status: Option<Box<dyn Fn(usize) -> Option<Status> + 'a>>,
    source: Option<Box<dyn Fn(usize) -> String + 'a>>,
    /// Given the place of a line, and how many were dropped before the first.
    key: Box<dyn Fn(usize, usize) -> K + 'a>,
    selected: Option<&'a mut Option<K>>,
    follow: Option<&'a mut bool>,
    dropped: usize,
    range: Option<Span>,
    height: Option<f32>,
    empty: String,
    name: String,
    over: Overrides,
}

view!(id ['a, K] Stream<'a, K>);

impl<'a> Stream<'a> {
    /// This many lines, from the oldest to the newest. `text` gives one by its place from 0.
    pub fn new<S: Into<String>>(count: usize, text: impl Fn(usize) -> S + 'a) -> Self {
        Self {
            count,
            text: Box::new(move |i| text(i).into()),
            at: None,
            status: None,
            source: None,
            key: Box::new(|i, dropped| i + dropped),
            selected: None,
            follow: None,
            dropped: 0,
            range: None,
            height: None,
            empty: String::new(),
            name: String::new(),
            over: Overrides::default(),
        }
    }
}

impl<'a, K> Stream<'a, K> {
    /// What your app knows each line by, given its place. Without it, that is its number, counted from the first line there ever was.
    /// Call this before [`select`](Self::select).
    pub fn key<L>(self, key: impl Fn(usize) -> L + 'a) -> Stream<'a, L> {
        let Self { count, text, at, status, source, follow, dropped, range, height, empty, name, over, .. } = self;
        let key = Box::new(move |i, _| key(i));
        Stream { count, text, at, status, source, key, selected: None, follow, dropped, range, height, empty, name, over }
    }
    /// When each line was written, or where it is, and how to write that.
    pub fn at(mut self, axis: Axis<'a>, at: impl Fn(usize) -> i128 + 'a) -> Self {
        self.at = Some((axis, Box::new(at)));
        self
    }
    /// The status of a line, drawn as a mark before it.
    pub fn status(mut self, status: impl Fn(usize) -> Option<Status> + 'a) -> Self {
        self.status = Some(Box::new(status));
        self
    }
    /// Where a line comes from, such as a host or a program.
    pub fn source<S: Into<String>>(mut self, source: impl Fn(usize) -> S + 'a) -> Self {
        self.source = Some(Box::new(move |i| source(i).into()));
        self
    }
    /// Lets the user choose a line. Your app keeps its key.
    pub fn select(mut self, selected: &'a mut Option<K>) -> Self {
        self.selected = Some(selected);
        self
    }
    /// Whether the newest line is followed, for an app that shows or sets that itself.
    pub fn follow(mut self, follow: &'a mut bool) -> Self {
        self.follow = Some(follow);
        self
    }
    /// How many older lines your app has already thrown away. With it, the lines in view stay in place when more are.
    pub fn dropped(mut self, dropped: usize) -> Self {
        self.dropped = dropped;
        self
    }
    /// Shows only the lines in this range, such as the one that a [`Timeline`](crate::Timeline) shows. `None` is all of them. The lines must
    /// be in order, and say when they were with [`at`](Self::at).
    pub fn range(mut self, range: Option<Span>) -> Self {
        self.range = range;
        self
    }
    /// The height it takes. Without it, that is the height there is, or a dozen lines inside something that scrolls already.
    pub fn height(mut self, height: f32) -> Self {
        self.height = usable(height);
        self
    }
    /// What to say when there are no lines.
    pub fn empty(mut self, text: impl Into<String>) -> Self {
        self.empty = text.into();
        self
    }
    /// What it shows, for screen readers.
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }
}

impl<K: PartialEq + Clone + Send + Sync + 'static> Stream<'_, K> {
    /// Draws the lines over the width there is.
    pub fn show(mut self, ui: &mut Ui) -> ViewResponse<K> {
        std::mem::take(&mut self.over).section(ui, |ui, t, id| self.draw(ui, t, id))
    }

    /// The first line that is not before this moment.
    fn first(&self, before: impl Fn(i128) -> bool) -> usize {
        let Some((_, at)) = &self.at else { return 0 };
        let (mut low, mut high) = (0, self.count);
        while low < high {
            let middle = low + (high - low) / 2;
            if before(at(middle)) { low = middle + 1 } else { high = middle }
        }
        low
    }

    fn draw(mut self, ui: &mut Ui, t: &Arc<Theme>, id: Id) -> ViewResponse<K> {
        let mut out = ViewResponse { selected: false, opened: None };
        let (p, small, mono) = (&t.palette, small_font(t), mono_font(t));
        let row = (row_height(ui, &t.text_font()).max(row_height(ui, &mono)) + scaled(t, ABOVE)).ceil();
        let head = if self.at.as_ref().is_some_and(|(axis, _)| axis.day(0).is_some()) { row } else { 0.0 };
        let width = usable(ui.available_width()).unwrap_or(0.0).max(scaled(t, NARROWEST));
        let scrolls = ui.stack().iter().any(|s| s.kind() == Some(UiKind::ScrollArea));
        let room = if scrolls { None } else { usable(ui.available_height()) };
        let height = self.height.or(room).unwrap_or(LINES * row + head).max(head + row);
        let (_, outer) = ui.allocate_space(vec2(width, height));

        let (from, to) = match self.range.filter(|_| self.at.is_some()) {
            Some(range) => (self.first(|at| at < range.start()), self.first(|at| at < range.end().max(range.start().saturating_add(1)))),
            None => (0, self.count),
        };
        let count = to.saturating_sub(from);
        let view = Rect::from_min_max(pos2(outer.left(), outer.top() + head), outer.max);
        let seen = f64::from(view.height() / row);
        let extent = Extent { all: count as f64, seen, unit: row };
        let bar = if extent.furthest() > 0.0 { scroll::room(t) } else { 0.0 };
        let body = view.with_max_x(view.right() - bar);
        let r = ui.interact(body, id, Sense::click());

        // Where it is scrolled to is kept as a number that lines keep when older ones are thrown away or left out.
        let base = (self.dropped + from) as f64;
        let (top_id, follow_id, end_id, known_id) = (id.with("top"), id.with("follow"), id.with("end"), id.with("known"));
        let mut follow = match &self.follow {
            Some(follow) => **follow,
            None => ui.data(|d| d.get_temp(follow_id)).unwrap_or(true),
        };
        let mut top = ui.data(|d| d.get_temp::<f64>(top_id)).unwrap_or(base) - base;
        if follow {
            top = extent.furthest();
        }
        if scroll::scroll(ui, t, id, (body, view.with_min_x(body.right())), extent, &mut top) {
            follow = top >= extent.furthest();
        }

        let chosen_key = self.selected.as_ref().and_then(|s| (**s).clone());
        let places = self.dropped..self.dropped + self.count;
        let mut chosen = chosen_key.as_ref().and_then(|key| find(ui, id, key, places, |i| (self.key)(i - self.dropped, self.dropped)));
        // One that your app chose is brought into view.
        if ui.data(|d| d.get_temp::<Option<usize>>(known_id)).unwrap_or_default() != chosen
            && let Some(at) = chosen.and_then(|at| at.checked_sub(self.dropped + from)).filter(|at| *at < count)
        {
            scroll::reveal(&mut top, extent, at as f64, at as f64 + 1.0);
            follow = false;
        }
        if r.has_focus() {
            let filter = EventFilter { vertical_arrows: true, ..Default::default() };
            ui.memory_mut(|m| m.set_focus_lock_filter(id, filter));
            let now = chosen.and_then(|at| at.checked_sub(self.dropped + from)).filter(|at| *at < count);
            // Without a chosen line, the keys start from what is in view.
            let selects = self.selected.is_some();
            let start = now.or_else(|| (count > 0).then_some(if selects && follow { count } else { top as usize }));
            if let Some(to) = scroll::walk(ui, start, count, (seen as usize).saturating_sub(1)) {
                if selects {
                    chosen = Some(to + from + self.dropped);
                    out.selected |= self.choose(chosen);
                    scroll::reveal(&mut top, extent, to as f64, to as f64 + 1.0);
                } else {
                    top = (to as f64).min(extent.furthest());
                }
                follow = !selects && top >= extent.furthest();
            }
            if let Some(at) = chosen.map(|at| at - self.dropped) {
                let (enter, copy) = ui.input_mut(|i| {
                    let copy = i.events.iter().any(|e| matches!(e, Event::Copy));
                    (i.consume_key(viewr::egui::Modifiers::NONE, viewr::egui::Key::Enter), copy)
                });
                if enter {
                    out.opened = Some((self.key)(at, self.dropped));
                }
                if copy {
                    ui.ctx().copy_text(self.line(at));
                }
            }
        }

        // Which line the pointer is on.
        let line_at = |y: f32| {
            let at = (top + f64::from((y - view.top()) / row)).floor();
            (at >= 0.0 && at < count as f64).then_some(at as usize)
        };
        // egui also takes Enter for a click, but that has no place.
        if let Some(at) = r.interact_pointer_pos().filter(|_| r.clicked()) {
            r.request_focus();
            let at = line_at(at.y);
            if self.selected.is_some() {
                chosen = at.map(|at| at + from + self.dropped);
                out.selected |= self.choose(chosen);
                follow &= at.is_none();
            }
            if r.double_clicked() {
                out.opened = at.map(|at| (self.key)(at + from, self.dropped));
            }
        }
        let known = chosen;
        // How many there were when it stopped following.
        let end = self.dropped + to;
        let before = ui.data(|d| d.get_temp::<usize>(end_id)).filter(|_| !follow).unwrap_or(end);
        ui.data_mut(|d| {
            d.insert_temp(end_id, before);
            d.insert_temp(known_id, known);
            d.insert_temp(top_id, top + base);
            d.insert_temp(follow_id, follow);
        });

        r.widget_info(|| {
            let line = chosen.and_then(|at| at.checked_sub(self.dropped)).filter(|at| *at < self.count);
            let line = line.map(|at| self.line(at)).unwrap_or_default();
            WidgetInfo::labeled(Role::ListBox, ui.is_enabled(), format!("{} {line}", self.name))
        });
        if ui.is_rect_visible(outer) {
            let first = top.floor();
            let hovered = r.hover_pos().and_then(|at| line_at(at.y));
            self.lines(ui, t, (body, row), (from + first as usize, to), (first - top) as f32 * row, chosen, hovered.map(|h| h + from), &r);
            if head > 0.0 && count > 0 {
                // The day of the first line in view, as each line has only its time.
                let day = self.at.as_ref().and_then(|(axis, at)| axis.day(at(from + (top.ceil() as usize).min(count - 1))));
                let middle = pos2(outer.left() + scaled(t, SIDE), outer.top() + head / 2.0);
                text_at(ui, middle, &day.unwrap_or_default(), small.clone(), p.muted, width);
                ui.painter().hline(outer.x_range(), view.top() - HAIRLINE / 2.0, Stroke::new(HAIRLINE, p.line));
            }
            if count == 0 && !self.empty.is_empty() {
                let text = one_line(ui, &self.empty, t.text_font(), p.muted, width);
                ui.painter().galley(view.center() - text.size() / 2.0, text, p.muted);
            }
            if r.has_focus() {
                ui.painter().add(t.surface(body, t.style.corner.min(ROUNDEST), Color32::TRANSPARENT, ring(t)));
            }
        }
        if !follow && extent.furthest() - top > 0.0 && self.resume(ui, t, id, body, end - before.min(end)) {
            follow = true;
            ui.data_mut(|d| d.insert_temp(follow_id, true));
            ui.ctx().request_repaint();
        }
        if let Some(own) = &mut self.follow {
            **own = follow;
        }
        out
    }

    /// Draws the lines from the first one in view, whose top is this far from that of the view.
    #[expect(clippy::too_many_arguments)]
    fn lines(
        &self,
        ui: &mut Ui,
        t: &Theme,
        (view, row): (Rect, f32),
        (first, end): (usize, usize),
        above: f32,
        chosen: Option<usize>,
        hovered: Option<usize>,
        r: &viewr::egui::Response,
    ) {
        let (p, small, mono) = (&t.palette, small_font(t), mono_font(t));
        let mut inside = ui.new_child(UiBuilder::new().max_rect(view));
        inside.shrink_clip_rect(view);
        let (ui, side, between) = (&inside, scaled(t, SIDE), scaled(t, BETWEEN));
        let last = end.min(first + (view.height() / row).ceil() as usize + 1);
        let times = self.at.as_ref().map(|(axis, at)| {
            let time = |i| one_line(ui, &axis.time(at(i), MILLISECOND), mono.clone(), p.muted, view.width() / 2.0);
            (first..last).map(time).collect::<Vec<_>>()
        });
        let sources = self.source.as_ref().map(|source| {
            let source = |i| one_line(ui, &source(i), small.clone(), p.muted, view.width() * SOURCES);
            (first..last).map(source).collect::<Vec<_>>()
        });
        // The columns are as wide as they were at their widest, so that the text does not jump while lines go by.
        let widest = |name: &str, texts: &Option<Vec<Arc<viewr::egui::Galley>>>| {
            let now = texts.iter().flatten().map(|g| g.size().x).fold(0.0, f32::max);
            let id = r.id.with((name, view.width().to_bits(), t.text_size.to_bits()));
            let widest = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or_default().max(now);
            ui.data_mut(|d| d.insert_temp(id, widest));
            if widest > 0.0 { widest + between } else { 0.0 }
        };
        let (time, source) = (widest("time", &times), widest("source", &sources));
        let mark = if self.status.is_some() { scaled(t, 2.0 * MARK) + between / 2.0 } else { 0.0 };
        let left = view.left() + side;
        for i in first..last {
            let rect = Rect::from_min_size(pos2(view.left(), view.top() + above + (i - first) as f32 * row), vec2(view.width(), row));
            let middle = rect.center().y;
            let is_chosen = chosen == Some(i + self.dropped);
            behind(ui, t, rect, is_chosen, hovered == Some(i) && self.selected.is_some());
            let place = |x: f32, text: &viewr::egui::Galley| pos2(x, middle - text.size().y / 2.0);
            if let Some(time) = times.as_ref().map(|times| &times[i - first]) {
                ui.painter().galley(place(left, time), time.clone(), p.muted);
            }
            if let Some(status) = self.status.as_ref().and_then(|status| status(i)) {
                let r = scaled(t, MARK);
                ui.painter().add(status_mark(STATUSES[severity(Some(status))], pos2(left + time + r, middle), r, status.color(t)));
            }
            if let Some(source) = sources.as_ref().map(|sources| &sources[i - first]) {
                ui.painter().galley(place(left + time + mark, source), source.clone(), p.muted);
            }
            let from = left + time + mark + source;
            let text = (self.text)(i);
            let shown = one_line(ui, &text, t.text_font(), p.text, view.right() - side - from);
            if shown.elided && hovered == Some(i) {
                let mut here = r.clone();
                here.interact_rect = rect.with_min_x(from).intersect(view);
                tooltip(ui, &here, text);
            }
            ui.painter().galley(place(from, &shown), shown, p.text);
        }
    }

    /// The button that goes to the end, with how many lines came since.
    fn resume(&self, ui: &Ui, t: &Theme, id: Id, view: Rect, new: usize) -> bool {
        let p = &t.palette;
        let text = if new > 0 { format!("↓ {}", grouped(new as u128)) } else { "↓".to_owned() };
        let text = one_line(ui, &text, small_font(t), p.on_accent, view.width());
        let away = scaled(t, PILL_AWAY);
        let size = text.size() + 2.0 * PILL * scaled(t, 1.0);
        let rect = Align2::RIGHT_BOTTOM.anchor_size(view.max - vec2(away, away), size);
        let r = ui.interact(rect, id.with("resume"), Sense::click());
        r.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), text.text()));
        let edge = if r.has_focus() { Stroke::new(t.style.focus, p.text) } else { Stroke::NONE };
        ui.painter().add(t.surface(rect, t.style.corner.min(rect.height() / 2.0), p.accent, edge));
        ui.painter().galley(rect.center() - text.size() / 2.0, text, p.on_accent);
        r.clicked()
    }

    /// A line in full, as it is copied.
    fn line(&self, i: usize) -> String {
        let at = self.at.as_ref().map(|(axis, at)| axis.moment(at(i), MILLISECOND));
        let source = self.source.as_ref().map(|source| source(i));
        [at, source, Some((self.text)(i))].into_iter().flatten().collect::<Vec<_>>().join("  ")
    }

    fn choose(&mut self, at: Option<usize>) -> bool {
        let key = at.map(|at| (self.key)(at - self.dropped, self.dropped));
        let Some(selected) = &mut self.selected else { return false };
        let other = **selected != key;
        **selected = key;
        other
    }
}
