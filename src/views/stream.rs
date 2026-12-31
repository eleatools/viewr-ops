//! A live log.

use super::{Overrides, ViewResponse};
use crate::shared::{
    Axis, Controls, MILLISECOND, Span, choose,
    controls::pressed,
    draw::{self, HAIRLINE, free_height, free_width, inside, mono_font, one_line, row_height, small_font, tell, text_at, usable},
    find, first, grouped,
    menu::{Items, asked, menu},
    scroll::{self, Extent},
    sizes::{Change, sizes},
};
use std::{ops::Range, sync::Arc};
use viewr::{
    Button, Highlight, Status, Theme,
    egui::{Align, Color32, Event, Galley, Id, Layout, Rect, RichText, Role, Shape, Stroke, Ui, UiBuilder, WidgetInfo, pos2, vec2},
};

/// The height without anything that says otherwise, in lines.
const LINES: f32 = 12.0;
const NARROWEST: f32 = 80.0;
/// The space beside the button that goes to the end.
const AWAY: f32 = 8.0;

type Parts<'a> = Box<dyn Fn(usize) -> Vec<Range<usize>> + 'a>;
type Moment<'a> = Box<dyn Fn(usize) -> i128 + 'a>;

/// A live log: lines of text with their time, status and source, the newest at the bottom.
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
/// It follows the newest line until the user scrolls away or chooses a line. It then stays in place, says how many lines came since, and
/// follows again from the end. Only the lines on the screen are read, so there can be millions.
///
/// # Menus and searching
///
/// ```
/// # struct App { log: Vec<String>, find: String, chosen: Option<usize> }
/// # fn draw(ui: &mut viewr::egui::Ui, app: &mut App) {
/// use viewr::MenuItem;
/// use viewr_ops::Stream;
///
/// let (log, find) = (&app.log, &app.find);
/// Stream::new(log.len(), |i| &log[i])
///     .select(&mut app.chosen)
///     .highlight(|i| log[i].match_indices(find).map(|(at, found)| at..at + found.len()).collect())
///     .menu(|ui, line| {
///         if MenuItem::new("Copy").show(ui).clicked() {
///             ui.ctx().copy_text(log[*line].clone());
///         }
///     })
///     .show(ui);
/// # }
/// ```
///
/// Your app does the searching. To go to the next line that was found, choose it: it is brought into view.
///
/// # Text
///
/// Each line takes one row, with line breaks and hidden characters shown as dots. A tooltip shows more of one that is cut off.
///
/// # Keys
///
/// The arrows, Page Up, Page Down, Home and End choose a line, or scroll when lines cannot be chosen. Enter opens the chosen line, and
/// Ctrl+C copies it.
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
    menu: Option<Items<'a, K>>,
    highlight: Option<Parts<'a>>,
    color: Option<Box<dyn Fn(usize) -> Option<Color32> + 'a>>,
    tooltip: Option<Box<dyn Fn(usize) -> String + 'a>>,
    follow: Option<&'a mut bool>,
    dropped: usize,
    range: Option<Span>,
    height: Option<f32>,
    empty: String,
    name: String,
    controls: Controls,
    sizes: Change<'a, StreamSizes>,
    over: Overrides,
}

view!(id ['a, K] Stream<'a, K>, StreamSizes);
controls!(['a, K] Stream<'a, K>);

sizes! {
    /// The sizes of what a [`Stream`] draws.
    StreamSizes {
        /// The space between two lines.
        line_gap: 3.0 / 0.5,
        /// The space between the parts of a line.
        between: 12.0,
        /// The space at both sides.
        side: 6.0,
        /// The most that the sources take, as a part of the width.
        sources: 0.22,
    }
}

impl<'a> Stream<'a> {
    /// This many lines, from the oldest to the newest. `text` gives one by its index.
    pub fn new<S: Into<String>>(count: usize, text: impl Fn(usize) -> S + 'a) -> Self {
        Self {
            count,
            text: Box::new(move |i| text(i).into()),
            at: None,
            status: None,
            source: None,
            key: Box::new(|i, dropped| i + dropped),
            selected: None,
            menu: None,
            highlight: None,
            color: None,
            tooltip: None,
            follow: None,
            dropped: 0,
            range: None,
            height: None,
            empty: String::new(),
            name: String::new(),
            controls: Controls::default(),
            sizes: None,
            over: Overrides::default(),
        }
    }
}

impl<'a, K> Stream<'a, K> {
    /// The key your app knows a line by, given its index. By default, that is its number, counted from the first line there ever was.
    /// Call this before [`select`](Self::select) and [`menu`](Self::menu).
    pub fn key<L>(self, key: impl Fn(usize) -> L + 'a) -> Stream<'a, L> {
        let Self {
            count,
            text,
            at,
            status,
            source,
            highlight,
            color,
            tooltip,
            follow,
            dropped,
            range,
            height,
            empty,
            name,
            controls,
            sizes,
            over,
            ..
        } = self;
        let key = Box::new(move |i, _| key(i));
        Stream {
            count,
            text,
            at,
            status,
            source,
            key,
            selected: None,
            menu: None,
            highlight,
            color,
            tooltip,
            follow,
            dropped,
            range,
            height,
            empty,
            name,
            controls,
            sizes,
            over,
        }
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
    /// A menu that opens when a line is clicked with the secondary button, which chooses it too. `items` is given its key.
    pub fn menu(mut self, items: impl FnMut(&mut Ui, &K) + 'a) -> Self {
        self.menu = Some(Box::new(items));
        self
    }
    /// Marks parts of a line, such as what a search found. `parts` gives them as ranges of bytes of its text, like
    /// [`str::match_indices`] and most libraries for searching. It is asked for only for lines on the screen. When a part is cut off, the
    /// ellipsis is marked.
    pub fn highlight(mut self, parts: impl Fn(usize) -> Vec<Range<usize>> + 'a) -> Self {
        self.highlight = Some(Box::new(parts));
        self
    }
    /// The colour of the text of a line. `None` is that of other text.
    pub fn color(mut self, color: impl Fn(usize) -> Option<Color32> + 'a) -> Self {
        self.color = Some(Box::new(color));
        self
    }
    /// A tooltip for each line, by its index, in place of the text of one that is cut off. An empty one is not shown.
    pub fn tooltip<S: Into<String>>(mut self, tooltip: impl Fn(usize) -> S + 'a) -> Self {
        self.tooltip = Some(Box::new(move |i| tooltip(i).into()));
        self
    }
    /// Whether the newest line is followed, for an app that shows or sets that itself.
    pub fn follow(mut self, follow: &'a mut bool) -> Self {
        self.follow = Some(follow);
        self
    }
    /// How many older lines your app has dropped. With it, the lines in view stay in place when more are.
    pub fn dropped(mut self, dropped: usize) -> Self {
        self.dropped = dropped;
        self
    }
    /// Shows only the lines in this range, such as that of a [`Timeline`](crate::Timeline). `None` is all of them. The lines must be in
    /// order, and have a time from [`at`](Self::at).
    pub fn range(mut self, range: Option<Span>) -> Self {
        self.range = range;
        self
    }
    /// The height. By default, it fills what is there, or takes a dozen lines inside a scroll area.
    pub fn height(mut self, height: f32) -> Self {
        self.height = usable(height);
        self
    }
    /// What to say when there are no lines.
    pub fn empty(mut self, text: impl Into<String>) -> Self {
        self.empty = text.into();
        self
    }
    /// A name for screen readers.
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
        first(0..self.count, |i| before(at(i)))
    }

    fn draw(mut self, ui: &mut Ui, t: &Arc<Theme>, id: Id) -> ViewResponse<K> {
        let mut out = ViewResponse { selected: false, opened: None };
        let (s, c) = (StreamSizes::of(t, self.sizes.take()), std::mem::take(&mut self.controls));
        let (p, small, mono) = (&t.palette, small_font(t), mono_font(t));
        let row = (row_height(ui, &t.text_font()).max(row_height(ui, &mono)) + t.scaled(s.line_gap)).ceil();
        let head = if self.at.as_ref().is_some_and(|(axis, _)| axis.day(0).is_some()) { row } else { 0.0 };
        let width = free_width(ui, t.scaled(NARROWEST));
        let height = self.height.or_else(|| free_height(ui)).unwrap_or(LINES * row + head).max(head + row);
        let (_, outer) = ui.allocate_space(vec2(width, height));

        let (from, to) = match self.range.filter(|_| self.at.is_some()) {
            Some(range) => (self.first(|at| at < range.start()), self.first(|at| at < range.end().max(range.start().saturating_add(1)))),
            None => (0, self.count),
        };
        let count = to.saturating_sub(from);
        let view = Rect::from_min_max(pos2(outer.left(), outer.top() + head), outer.max);
        let seen = f64::from(view.height() / row);
        let extent = Extent { all: count as f64, seen, unit: row };
        let bar = if extent.furthest() > 0.0 { scroll::room(ui) } else { 0.0 };
        let body = view.with_max_x(view.right() - bar);
        let r = ui.interact(body, id, c.sense(false));

        // The scroll position is counted from the first line ever, so that dropping or filtering lines does not move it.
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
        if scroll::scroll(ui, id, scroll::DOWN, (body, view.with_min_x(body.right())), extent, &mut top) {
            follow = top >= extent.furthest();
        }

        let chosen_key = self.selected.as_ref().and_then(|s| (**s).clone());
        let mut chosen = chosen_key.as_ref().and_then(|key| self.place(ui, id, key));
        // A choice of the app is brought into view. It is compared by key, as places change when others come and go.
        if chosen.is_some()
            && ui.data(|d| d.get_temp::<Option<K>>(known_id)).unwrap_or_default() != chosen_key
            && let Some(at) = chosen.and_then(|at| at.checked_sub(self.dropped + from)).filter(|at| *at < count)
        {
            scroll::reveal(&mut top, extent, at as f64, at as f64 + 1.0);
            follow = false;
        }
        if c.focused(ui, &r, false, true) {
            let now = chosen.and_then(|at| at.checked_sub(self.dropped + from)).filter(|at| *at < count);
            // Without a chosen line, the keys start from what is in view.
            let selects = self.selected.is_some();
            let start = now.or_else(|| (count > 0).then_some(if selects && follow { count } else { top as usize }));
            if let Some(to) = scroll::walk(ui, &c, start, count, (seen as usize).saturating_sub(1)) {
                if selects {
                    chosen = Some(to + from + self.dropped);
                    out.selected |= choose(chosen.map(|at| self.number(at)), &mut self.selected);
                    scroll::reveal(&mut top, extent, to as f64, to as f64 + 1.0);
                } else {
                    top = (to as f64).min(extent.furthest());
                }
                follow = !selects && top >= extent.furthest();
            }
            if let Some(at) = chosen.map(|at| at - self.dropped) {
                let (enter, copy) = ui.input_mut(|i| {
                    let copy = i.events.iter().any(|e| matches!(e, Event::Copy));
                    (pressed(i, &c.open) > 0, copy)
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
            c.focus(&r);
            let at = line_at(at.y);
            if self.selected.is_some() {
                chosen = at.map(|at| at + from + self.dropped);
                out.selected |= choose(chosen.map(|at| self.number(at)), &mut self.selected);
                follow &= at.is_none();
            }
            if c.double_clicked(&r) {
                out.opened = at.map(|at| (self.key)(at + from, self.dropped));
            }
        }
        let under = asked(&r, &self.menu).and_then(|at| line_at(at.y)).map(|at| at + from + self.dropped);
        if under.is_some() {
            c.focus(&r);
            if self.selected.is_some() {
                (chosen, follow) = (under, false);
                out.selected |= choose(under.map(|at| self.number(at)), &mut self.selected);
            }
        }
        let known = chosen.map(|at| self.number(at));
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
            self.lines(
                ui,
                t,
                &s,
                (body, row),
                (from + first as usize, to),
                (first - top) as f32 * row,
                chosen,
                hovered.map(|h| h + from),
                &r,
            );
            if head > 0.0 && count > 0 {
                // The day of the first line in view, as each line has only its time.
                let day = self.at.as_ref().and_then(|(axis, at)| axis.day(at(from + (top.ceil() as usize).min(count - 1))));
                let middle = pos2(outer.left() + t.scaled(s.side), outer.top() + head / 2.0);
                text_at(ui, middle, &day.unwrap_or_default(), small.clone(), p.muted, width);
                ui.painter().hline(outer.x_range(), view.top() - HAIRLINE / 2.0, Stroke::new(HAIRLINE, p.line));
            }
            if count == 0 {
                draw::nothing(ui, t, view, &self.empty);
            }
            draw::focus(ui, t, &r, body);
        }
        if !follow && extent.furthest() - top > 0.0 && self.resume(ui, t, id, body, end - before.min(end)) {
            follow = true;
            ui.data_mut(|d| d.insert_temp(follow_id, true));
            ui.ctx().request_repaint();
        }
        if let Some(own) = &mut self.follow {
            **own = follow;
        }
        let mut items = self.menu.take();
        let there = |key: &K| self.place(ui, id.with("menu"), key).is_some();
        menu(ui, &r, under.map(|at| self.number(at)), there, &mut items);
        out
    }

    /// Draws the lines from the first one in view, whose top is this far from that of the view.
    #[expect(clippy::too_many_arguments)]
    fn lines(
        &self,
        ui: &mut Ui,
        t: &Theme,
        s: &StreamSizes,
        (view, row): (Rect, f32),
        (first, end): (usize, usize),
        above: f32,
        chosen: Option<usize>,
        hovered: Option<usize>,
        r: &viewr::egui::Response,
    ) {
        let (p, small, mono) = (&t.palette, small_font(t), mono_font(t));
        let inside = inside(ui, view);
        let (ui, side, between) = (&inside, t.scaled(s.side), t.scaled(s.between));
        let last = end.min(first + (view.height() / row).ceil() as usize + 1);
        let times = self.at.as_ref().map(|(axis, at)| {
            let time = |i| one_line(ui, &axis.time(at(i), MILLISECOND), mono.clone(), p.muted, view.width() / 2.0);
            (first..last).map(time).collect::<Vec<_>>()
        });
        let sources = self.source.as_ref().map(|source| {
            let source = |i| one_line(ui, &source(i), small.clone(), p.muted, view.width() * s.sources.min(1.0));
            (first..last).map(source).collect::<Vec<_>>()
        });
        // Columns only grow, so that the text does not jump while lines go by.
        let widest = |name: &str, texts: &Option<Vec<Arc<Galley>>>| {
            let now = texts.iter().flatten().map(|g| g.size().x).fold(0.0, f32::max);
            // Measured anew when the width or the size of text changes.
            let (id, within) = (r.id.with(name), (view.width(), t.text_size));
            let before = ui.data(|d| d.get_temp::<((f32, f32), f32)>(id)).filter(|(then, _)| *then == within);
            let widest = before.map_or(now, |(_, widest)| widest.max(now));
            ui.data_mut(|d| d.insert_temp(id, (within, widest)));
            if widest > 0.0 { widest + between } else { 0.0 }
        };
        let (time, source) = (widest("time", &times), widest("source", &sources));
        let mark = if self.status.is_some() { t.text_size + between / 2.0 } else { 0.0 };
        let left = view.left() + side;
        for i in first..last {
            let rect = Rect::from_min_size(pos2(view.left(), view.top() + above + (i - first) as f32 * row), vec2(view.width(), row));
            let middle = rect.center().y;
            let is_chosen = chosen == Some(i + self.dropped);
            // By its number, so that stripes stay with their lines when older ones are dropped.
            ui.painter().add(t.row(rect, i + self.dropped, is_chosen, hovered == Some(i) && self.selected.is_some()));
            let place = |x: f32, text: &Galley| pos2(x, middle - text.size().y / 2.0);
            if let Some(time) = times.as_ref().map(|times| &times[i - first]) {
                ui.painter().galley(place(left, time), time.clone(), p.muted);
            }
            if let Some(status) = self.status.as_ref().and_then(|status| status(i)) {
                ui.painter().add(status.symbol(pos2(left + time + t.text_size / 2.0, middle), t.text_size, status.color(t)));
            }
            if let Some(source) = sources.as_ref().map(|sources| &sources[i - first]) {
                ui.painter().galley(place(left + time + mark, source), source.clone(), p.muted);
            }
            let from = left + time + mark + source;
            let text = (self.text)(i);
            let parts = self.highlight.as_ref().map(|parts| parts(i)).unwrap_or_default();
            let color = self.color.as_ref().and_then(|color| color(i)).unwrap_or(p.text);
            let shown = RichText::new(&text).font(t.text_font()).color(color);
            let shown = Highlight::new(shown, parts).layout(ui, view.right() - side - from);
            if hovered == Some(i) {
                let mut here = r.clone();
                here.interact_rect = rect.with_min_x(from).intersect(view);
                match &self.tooltip {
                    Some(tooltip) => tell(ui, &here, &tooltip(i)),
                    None if shown.elided => tell(ui, &here, &text),
                    None => {}
                }
            }
            ui.painter().galley(place(from, &shown), shown, color);
        }
    }

    /// The button that goes to the end, with how many lines came since.
    fn resume(&self, ui: &mut Ui, t: &Theme, id: Id, view: Rect, new: usize) -> bool {
        let text = if new > 0 { format!("↓ {}", grouped(new as u128)) } else { "↓".to_owned() };
        let place = UiBuilder::new().scope_id(id.with("resume")).max_rect(view.shrink(t.scaled(AWAY)));
        let mut ui = ui.new_child(place.layout(Layout::bottom_up(Align::Max)));
        // The lines behind it do not show through, as in some styles a button is only an outline.
        let behind = ui.painter().add(Shape::Noop);
        let r = Button::new(text).primary().show(&mut ui);
        ui.painter().set(behind, t.surface(r.rect, t.style.corner, t.palette.panel, Stroke::NONE));
        r.clicked()
    }

    /// A line in full, as it is copied.
    fn line(&self, i: usize) -> String {
        let at = self.at.as_ref().map(|(axis, at)| axis.moment(at(i), MILLISECOND));
        let source = self.source.as_ref().map(|source| source(i));
        [at, source, Some((self.text)(i))].into_iter().flatten().collect::<Vec<_>>().join("  ")
    }

    /// The key of a line, by its number.
    fn number(&self, at: usize) -> K {
        (self.key)(at - self.dropped, self.dropped)
    }
    /// The number of the line with this key.
    fn place(&self, ui: &Ui, id: Id, key: &K) -> Option<usize> {
        let numbers = self.dropped..self.dropped + self.count;
        let is_it = |at: &usize| numbers.contains(at) && self.number(*at) == *key;
        find(ui, id, is_it, || numbers.clone().find(is_it))
    }
}
