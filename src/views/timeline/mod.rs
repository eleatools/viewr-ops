//! Events in lanes, along time or positions.

mod events;

pub use events::Events;

use super::Overrides;
use crate::shared::{
    Axis, Controls, Ruler, Scale, Span, choose,
    controls::{pressed, steps},
    draw::{
        self, HAIRLINE, ROUNDEST, SERIOUS, STATUSES, free_height, free_width, hatch, inside, one_line, row_height, small_font, status_mark,
        tell, text_at, usable,
    },
    find,
    menu::{Items, asked, menu},
    scroll::{self, Extent},
    sizes::{Change, sizes},
    zoom::{self, Shown},
};
use events::Found;
use std::sync::Arc;
use viewr::{
    Theme,
    egui::{Color32, CursorIcon, Id, PointerButton, Pos2, Rect, Role, Shape, Stroke, Ui, WidgetInfo, epaint::CubicBezierShape, pos2, vec2},
};

/// The least distance at which events are drawn apart.
const LEAST_APART: f32 = 1.0;
/// The least size of the mark of a moment when others are near, from its middle to its edge.
const SMALLEST: f32 = 2.5;
/// A bar is outlined and filled lightly from this width on, and has room for its label from this one on.
const WIDE: f32 = 7.0;
const LABELLED: f32 = 30.0;
/// How far the inside of a bar is from its colour to the background.
const INSIDE: f32 = 0.68;
/// Space before a label, and the least room for one beside its mark.
const PAD: f32 = 5.0;
const LABEL_ROOM: f32 = 36.0;
/// The line over a mark that stands for several events: its thickness and the space below it.
const CAP: f32 = 1.5;
const CAP_GAP: f32 = 1.5;
/// The room between an event that is chosen and the line around it.
const CHOSEN_ROOM: f32 = 2.0;
/// How near the pointer must be to a mark.
const REACH: f32 = 3.0;
/// The space at both ends, as one part of so many of all there is.
const ENDS: u128 = 50;
/// The least that a link bends.
const BEND: f32 = 18.0;
/// How strong links and the hatching of gaps are.
const LINK: f32 = 0.8;
const GAP: f32 = 0.9;

type Text<'a> = Option<Box<dyn Fn(usize) -> String + 'a>>;

/// A row of a [`Timeline`], such as a host, a user or a source, with its events.
///
/// By default, an event is known by its index in the lane. With more than one lane, give each a [`key`](Self::key).
#[must_use = "a lane is drawn by a `Timeline`"]
pub struct Lane<'a, K = usize> {
    name: String,
    events: &'a Events,
    key: Box<dyn Fn(usize) -> K + 'a>,
    label: Text<'a>,
    text: Text<'a>,
    tooltip: Text<'a>,
    color: Option<Color32>,
    gaps: &'a [Span],
}

impl<'a> Lane<'a> {
    /// A lane with these events.
    pub fn new(name: impl Into<String>, events: &'a Events) -> Self {
        Self { name: name.into(), events, key: Box::new(|event| event), label: None, text: None, tooltip: None, color: None, gaps: &[] }
    }
}

impl<'a, K> Lane<'a, K> {
    /// The key your app knows an event by, given its index. No two lanes should have the same one.
    pub fn key<L>(self, key: impl Fn(usize) -> L + 'a) -> Lane<'a, L> {
        let Self { name, events, label, text, tooltip, color, gaps, .. } = self;
        Lane { name, events, key: Box::new(key), label, text, tooltip, color, gaps }
    }
    /// The label of an event, drawn where there is room.
    pub fn label<S: Into<String>>(mut self, label: impl Fn(usize) -> S + 'a) -> Self {
        self.label = Some(Box::new(move |event| label(event).into()));
        self
    }
    /// What else the tooltip of an event says, after its label and time.
    pub fn text<S: Into<String>>(mut self, text: impl Fn(usize) -> S + 'a) -> Self {
        self.text = Some(Box::new(move |event| text(event).into()));
        self
    }
    /// The whole tooltip of an event, in place of its label, time and [`text`](Self::text). An empty one is not shown. On a mark that stands
    /// for several, it is that of the most serious one, below how many there are.
    pub fn tooltip<S: Into<String>>(mut self, tooltip: impl Fn(usize) -> S + 'a) -> Self {
        self.tooltip = Some(Box::new(move |event| tooltip(event).into()));
        self
    }
    /// The colour of events without a status, in place of the accent.
    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }
    /// Where nothing is known, such as while a source was off. These are hatched, to tell them from times when nothing happened.
    pub fn gaps(mut self, gaps: &'a [Span]) -> Self {
        self.gaps = gaps;
        self
    }
}

/// An arrow in a [`Timeline`], from the end of one event to the start of another that it led to. It leaves from the middle of an event that
/// still goes on by then.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Link {
    from: (usize, usize),
    to: (usize, usize),
}

impl Link {
    /// From one event to another, each as the index of its lane and its index in that lane.
    pub fn new(from: (usize, usize), to: (usize, usize)) -> Self {
        Self { from, to }
    }
}

/// What the user did in a [`Timeline`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct TimelineResponse<K> {
    /// Another range is shown, as the user zoomed or moved, or as your app chose an event that was out of view.
    pub moved: bool,
    /// The user chose another event, or none.
    pub selected: bool,
    /// The event that was double-clicked, or the chosen one when Enter was pressed.
    pub opened: Option<K>,
}

/// Events in lanes, such as one for each host, user or source: when each happened, for how long, and what it led to.
///
/// ```
/// # struct Login { id: u64, user: String }
/// # struct App { logins: Vec<Login>, events: viewr_ops::Events, shown: Option<viewr_ops::Span>, chosen: Option<u64> }
/// # fn draw(ui: &mut viewr::egui::Ui, app: &mut App) {
/// use viewr_ops::{Axis, Lane, Timeline};
///
/// let logins = &app.logins;
/// let lanes = [Lane::new("Logins", &app.events).key(|i| logins[i].id).label(|i| &logins[i].user)];
/// let timeline = Timeline::new(&lanes).axis(Axis::clock()).range(&mut app.shown).select(&mut app.chosen).show(ui);
/// if let Some(login) = timeline.opened { /* show more about it */ }
/// # }
/// ```
///
/// Your app makes the [`Events`] of a lane once. A million of them then draw as quickly as a hundred.
///
/// # What is drawn
///
/// An event with a duration is a bar, and one without is a mark. Those with a status have its colour, and warnings and errors also a shape
/// of their own. Events too close together to tell apart share a mark with a line above it, which has the most serious status among them
/// and says how many there are, so an error is seen at any zoom.
///
/// Events inside others, such as the calls that a request makes, each have a row below the one they are in, when their lane has
/// [nested events](Events#nested-events).
///
/// # Moving around
///
/// Drag to move, and click to choose an event. A double-click opens an event, zooms in on a shared mark, and shows everything when it is
/// beside them. Ctrl and the wheel, or two fingers, zoom.
///
/// Keys: left and right move, plus and minus zoom, Home shows everything, up and down choose the event before or after in the same lane,
/// and Enter opens it.
#[must_use = "nothing is drawn without `show`"]
pub struct Timeline<'a, K = usize> {
    lanes: &'a [Lane<'a, K>],
    axis: Axis<'a>,
    whole: Option<Span>,
    range: Option<&'a mut Option<Span>>,
    selected: Option<&'a mut Option<K>>,
    menu: Option<Items<'a, K>>,
    links: &'a [Link],
    side: Option<f32>,
    height: Option<f32>,
    empty: String,
    name: String,
    controls: Controls,
    sizes: Change<'a, TimelineSizes>,
    over: Overrides,
}

view!(id ['a, K] Timeline<'a, K>, TimelineSizes);
controls!(['a, K] Timeline<'a, K>);

sizes! {
    /// The sizes of what a [`Timeline`] draws.
    TimelineSizes {
        /// The height of a row of events, enough for its text at least.
        row: 22.0 / 18.0,
        /// The height of the bar of an event.
        bar: 15.0 / 13.0,
        /// The space above and below the rows of a lane.
        lane: 5.0 / 3.0,
        /// Events that start closer together than this share a mark, 1 at least.
        apart: 4.0,
        /// The mark of an event without a duration, from its middle to its edge.
        moment: 5.0,
        /// The space between the names of the lanes and the events.
        beside: 10.0,
        /// The most that the names of the lanes take, as a part of the width.
        names: 0.3,
        /// The thickness of the line around the chosen event, and of the arrows from and to it.
        chosen: 2.0,
        /// The head of an arrow.
        arrow: 6.0,
    }
}

/// A mark as it is drawn.
struct Mark {
    lane: usize,
    found: Found,
    rect: Rect,
    /// The free space after it.
    room: f32,
}

impl<'a, K: PartialEq + Clone + Send + Sync + 'static> Timeline<'a, K> {
    /// A timeline with these lanes, from top to bottom.
    pub fn new(lanes: &'a [Lane<'a, K>]) -> Self {
        Self {
            lanes,
            axis: Axis::default(),
            whole: None,
            range: None,
            selected: None,
            menu: None,
            links: &[],
            side: None,
            height: None,
            empty: String::new(),
            name: String::new(),
            controls: Controls::default(),
            sizes: None,
            over: Overrides::default(),
        }
    }
    /// What the values are, such as [`Axis::clock`]. Without it, they are positions.
    pub fn axis(mut self, axis: Axis<'a>) -> Self {
        self.axis = axis;
        self
    }
    /// All there is to show. By default, that is from the first event to the last. Views that share a range need the same one.
    pub fn whole(mut self, whole: impl Into<Span>) -> Self {
        self.whole = Some(whole.into());
        self
    }
    /// The range that is shown, which your app keeps. `None` is everything. Without this, the timeline keeps its own.
    pub fn range(mut self, range: &'a mut Option<Span>) -> Self {
        self.range = Some(range);
        self
    }
    /// Lets the user choose an event. Your app keeps its key. The range moves to one that your app chooses.
    pub fn select(mut self, selected: &'a mut Option<K>) -> Self {
        self.selected = Some(selected);
        self
    }
    /// A menu that opens when an event is clicked with the secondary button, which chooses it too. `items` is given its key. On a mark that
    /// stands for several, that is the most serious one.
    pub fn menu(mut self, items: impl FnMut(&mut Ui, &K) + 'a) -> Self {
        self.menu = Some(Box::new(items));
        self
    }
    /// Arrows between events.
    pub fn links(mut self, links: &'a [Link]) -> Self {
        self.links = links;
        self
    }
    /// The width of the names at the left, to line up views above each other. By default, it is what they need.
    pub fn side(mut self, width: f32) -> Self {
        self.side = usable(width);
        self
    }
    /// The most height, axis included. Lanes that do not fit are scrolled. By default, it fits what is there, or all lanes inside a scroll
    /// area.
    pub fn height(mut self, height: f32) -> Self {
        self.height = usable(height);
        self
    }
    /// What to say when there are no lanes.
    pub fn empty(mut self, text: impl Into<String>) -> Self {
        self.empty = text.into();
        self
    }
    /// A name for screen readers.
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }

    /// Draws the timeline over the width there is.
    pub fn show(mut self, ui: &mut Ui) -> TimelineResponse<K> {
        std::mem::take(&mut self.over).section(ui, |ui, t, id| self.draw(ui, t, id))
    }

    fn draw(mut self, ui: &mut Ui, t: &Arc<Theme>, id: Id) -> TimelineResponse<K> {
        let mut out = TimelineResponse { moved: false, selected: false, opened: None };
        let (s, c) = (TimelineSizes::of(t, self.sizes.take()), std::mem::take(&mut self.controls));
        let (p, small) = (&t.palette, small_font(t));
        let (row, pad) = (t.scaled(s.row).max(row_height(ui, &small) + 2.0), t.scaled(s.lane));
        // Where each lane starts, and where the last one ends.
        let mut tops = vec![0.0_f32];
        for lane in self.lanes {
            tops.push(tops[tops.len() - 1] + lane.events.rows() as f32 * row + 2.0 * pad);
        }
        let all = tops[self.lanes.len()].max(row + 2.0 * pad);
        let ruler = Ruler::height(ui, t);
        let most = self.height.or_else(|| free_height(ui)).unwrap_or(f32::INFINITY);
        let height = all.min((most - ruler).max(row + 2.0 * pad));
        let width = free_width(ui, t.scaled(4.0 * LABELLED));
        let (_, outer) = ui.allocate_space(vec2(width, height + ruler));

        let most = width * s.names.min(1.0);
        let widest = self.lanes.iter().map(|l| one_line(ui, &l.name, t.text_font(), p.text, most).size().x).fold(0.0, f32::max);
        let needed = if widest > 0.0 { (widest + t.scaled(s.beside)).ceil() } else { 0.0 };
        let names = self.side.unwrap_or(needed).min(width / 2.0);
        let bar = if all > height + 0.5 { scroll::room(ui) } else { 0.0 };
        let plot = Rect::from_min_max(outer.min + vec2(names, 0.0), pos2(outer.right() - bar, outer.top() + height));
        let r = ui.interact(plot, id, c.sense(true));

        let whole = self.all();
        let mut shown = Shown::new(ui, id, self.range.take());
        let scale = |range: Option<Span>| Scale { span: range.unwrap_or(whole), left: plot.left(), right: plot.right() };
        let to = zoom::navigate(ui, &c, &r, scale(shown.range), shown.range, whole, true);
        out.moved |= shown.set(ui, to);

        // The event that is chosen, wherever it is, and what the keys choose instead.
        let mut chosen = self.selected.as_ref().and_then(|key| (**key).clone()).and_then(|key| self.find(ui, id, key));
        let extent = Extent { all: all.into(), seen: height.into(), unit: 1.0 };
        let mut top: f64 = ui.data(|d| d.get_temp(id.with("top"))).unwrap_or_default();
        let known = id.with("known");
        // Compared by key, as places change when others come and go.
        let mut bring = chosen.is_some() && chosen.map(|at| self.key(at)) != ui.data(|d| d.get_temp(known)).unwrap_or_default();
        if r.has_focus() && c.keyboard {
            let (steps, open) = ui.input_mut(|i| (steps(i, &c.down, &c.up), pressed(i, &c.open) > 0));
            if steps != 0 && self.selected.is_some() {
                let from = scale(shown.range).span.start();
                let first = || self.lanes.iter().enumerate().find_map(|(i, lane)| Some((i, lane.events.from(from)?)));
                let beside = |(lane, event): (usize, usize)| Some((lane, self.lanes[lane].events.beside(event, steps > 0)?));
                if let Some(at) = chosen.map_or_else(first, beside) {
                    (chosen, bring) = (Some(at), true);
                    out.selected |= choose(Some(self.key(at)), &mut self.selected);
                }
            }
            if open {
                out.opened = chosen.map(|at| self.key(at));
            }
        }
        if let (Some(at), true) = (chosen, bring) {
            let (from, to) = (tops[at.0], tops[at.0 + 1]);
            if to - from <= height {
                scroll::reveal(&mut top, extent, from.into(), to.into());
            } else {
                // Its own row, where the lane is taller than the view.
                let from = from + self.lanes[at.0].events.row_of(at.1) as f32 * row;
                scroll::reveal(&mut top, extent, from.into(), (from + row + 2.0 * pad).into());
            }
            let (now, event) = (scale(shown.range).span, self.span(at));
            let seen = now.contains(event.start()) || (event.start() < now.end() && event.end() > now.start());
            if !seen {
                let start = event.start().saturating_sub_unsigned(now.len() / 2);
                out.moved |= shown.set(ui, zoom::moved(now, start, whole));
            }
        }
        let beside = Rect::from_min_max(pos2(plot.right(), plot.top()), pos2(outer.right(), plot.bottom()));
        scroll::scroll(ui, id, scroll::DOWN, (Rect::from_min_max(outer.min, plot.max), beside), extent, &mut top);
        ui.data_mut(|d| d.insert_temp(id.with("top"), top));

        let scale = scale(shown.range);
        r.widget_info(|| {
            let event = chosen.map(|at| format!(", {}", self.say(at, scale))).unwrap_or_default();
            WidgetInfo::labeled(Role::Canvas, ui.is_enabled(), format!("{} {}{event}", self.name, self.axis.describe(scale.span)))
        });
        if !ui.is_rect_visible(outer) {
            ui.data_mut(|d| d.insert_temp(known, chosen.map(|at| self.key(at))));
            return out;
        }

        let y = |lane: usize| plot.top() + tops[lane] - top as f32;
        let ruler = Ruler::new(ui, t, &self.axis, scale);
        ruler.grid(ui, t, plot.y_range());
        let marks = {
            let names = inside(ui, Rect::from_min_max(outer.min, plot.max));
            let inside = inside(ui, plot);
            let (names, inside) = (&names, &inside);
            let seen = (0..self.lanes.len()).filter(|i| y(*i) < plot.bottom() && y(i + 1) > plot.top());
            let mut marks = Vec::new();
            for i in seen {
                let lane = &self.lanes[i];
                let (from, to) = (y(i), y(i + 1));
                names.painter().hline(outer.left()..=plot.right(), to - HAIRLINE / 2.0, Stroke::new(HAIRLINE, p.line));
                let middle = pos2(outer.left(), from + pad + row / 2.0);
                text_at(names, middle, &lane.name, t.text_font(), p.text, plot.left() - outer.left() - t.scaled(s.beside));
                for gap in lane.gaps {
                    let gap = Rect::from_x_y_ranges(scale.x(gap.start())..=scale.x(gap.end()), from..=to);
                    hatch(inside, gap, p.line.gamma_multiply(GAP));
                }
                for row_at in 0..lane.events.rows() {
                    let middle = from + pad + (row_at as f32 + 0.5) * row;
                    if (middle - row..middle + row).contains(&plot.top()) || inside.clip_rect().expand(row).y_range().contains(middle) {
                        self.marks(t, &s, i, row_at, middle, scale, &mut marks);
                    }
                }
            }
            let middle = |(lane, event): (usize, usize)| y(lane) + pad + (self.lanes[lane].events.row_of(event) as f32 + 0.5) * row;
            self.arrows(inside, t, &s, scale, chosen, &middle);
            // The most serious go on top.
            marks.sort_by_key(|m| m.found.severity);
            marks.iter().for_each(|mark| self.mark(inside, t, &s, mark));
            if let Some(at) = chosen {
                let rect = place(t, &s, scale, self.span(at), middle(at));
                let (stroke, room) = (Stroke::new(t.scaled(s.chosen), p.text), t.scaled(CHOSEN_ROOM) + t.scaled(s.chosen));
                // Drawn itself too, as others may be in front of it.
                let events = &self.lanes[at.0].events;
                let found = Found { event: at.1, severity: events.severity(at.1), count: 1, more: false, span: self.span(at) };
                self.mark(inside, t, &s, &Mark { lane: at.0, found, rect, room: 0.0 });
                inside.painter().add(t.surface(rect.expand(room), t.style.corner.min(ROUNDEST), Color32::TRANSPARENT, stroke));
            }
            marks
        };
        ruler.draw(ui, t, plot.bottom());
        if self.lanes.is_empty() {
            draw::nothing(ui, t, plot, &self.empty);
        }
        draw::focus(ui, t, &r, plot);

        // The most serious one that the pointer is on.
        let under = |at: Pos2| marks.iter().rev().find(|m| m.rect.expand(t.scaled(REACH)).contains(at));
        if r.clicked() {
            c.focus(&r);
        }
        let clicked = r.clicked_by(PointerButton::Primary).then(|| r.interact_pointer_pos()).flatten().map(under);
        if let Some(mark) = clicked {
            let at = mark.map(|m| (m.lane, m.found.event));
            if c.double_clicked(&r) {
                match mark {
                    Some(m) if m.found.count > 1 => {
                        // Around all of them. The same ones may still share a mark, when they happened at the same moment.
                        let len = (m.found.span.len() / 2).max(self.axis.around().min(scale.span.len() / 4)).max(1);
                        let near =
                            Span::new(m.found.span.start().saturating_sub_unsigned(len), m.found.span.end().saturating_add_unsigned(len));
                        out.moved |= c.zoom && near.len() < scale.span.len() && shown.set(ui, Some(near));
                    }
                    Some(_) => out.opened = at.map(|at| self.key(at)),
                    None => out.moved |= shown.set(ui, None),
                }
            }
            if self.selected.is_some() {
                out.selected |= choose(at.map(|at| self.key(at)), &mut self.selected);
                chosen = at;
            }
        }
        let menu_at = asked(&r, &self.menu).and_then(under).map(|m| (m.lane, m.found.event));
        if menu_at.is_some() {
            c.focus(&r);
            if self.selected.is_some() {
                out.selected |= choose(menu_at.map(|at| self.key(at)), &mut self.selected);
                chosen = menu_at;
            }
        }
        ui.data_mut(|d| d.insert_temp(known, chosen.map(|at| self.key(at))));
        if let Some(mark) = r.hover_pos().filter(|_| !r.dragged()).and_then(under) {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            let mut here = r.clone();
            here.interact_rect = mark.rect.intersect(plot);
            tell(ui, &here, &self.tell(mark, scale));
        } else if r.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        }
        if out.moved || out.selected {
            ui.ctx().request_repaint();
        }
        let mut items = self.menu.take();
        let there = |key: &K| self.find(ui, id.with("menu"), key.clone()).is_some();
        menu(ui, &r, menu_at.map(|at| self.key(at)), there, &mut items);
        out
    }

    /// All there is, with some space at both ends unless the app says what that is.
    fn all(&self) -> Span {
        if let Some(whole) = self.whole.filter(|w| !w.is_empty()) {
            return whole;
        }
        let join = |a: Span, b: Span| Span::new(a.start().min(b.start()), a.end().max(b.end()));
        let events = self.lanes.iter().filter_map(|l| l.events.whole()).reduce(join).unwrap_or(Span::moment(0));
        let space = if events.is_empty() { self.axis.around() } else { (events.len() / ENDS).max(1) };
        Span::new(events.start().saturating_sub_unsigned(space), events.end().saturating_add_unsigned(space))
    }

    fn key(&self, (lane, event): (usize, usize)) -> K {
        (self.lanes[lane].key)(event)
    }
    fn span(&self, (lane, event): (usize, usize)) -> Span {
        self.lanes[lane].events.span(event).unwrap_or(Span::moment(0))
    }

    /// The lane and place of the event with this key.
    fn find(&self, ui: &Ui, id: Id, key: K) -> Option<(usize, usize)> {
        let there = |at: &(usize, usize)| self.lanes.get(at.0).is_some_and(|l| at.1 < l.events.len()) && self.key(*at) == key;
        let within = |lane: usize| (0..self.lanes[lane].events.len()).map(move |event| (lane, event));
        find(ui, id, there, || (0..self.lanes.len()).flat_map(within).find(there))
    }

    /// Finds what to draw on a row.
    #[expect(clippy::too_many_arguments)]
    fn marks(&self, t: &Theme, s: &TimelineSizes, lane: usize, row: usize, middle: f32, scale: Scale, out: &mut Vec<Mark>) {
        let (from, apart) = (out.len(), t.scaled(s.apart).max(LEAST_APART));
        for found in self.lanes[lane].events.found(row, scale, apart) {
            let mut rect = place(t, s, scale, found.span, middle);
            if found.count > 1 {
                let left = scale.x(found.span.start());
                let right = scale.x(found.span.end()).max(left + apart - HAIRLINE);
                rect = Rect::from_x_y_ranges(left..=right, rect.y_range());
            }
            out.push(Mark { lane, found, rect, room: f32::INFINITY });
        }
        for i in from..out.len().saturating_sub(1) {
            let (next, several) = (out[i + 1].rect, out[i + 1].found.count > 1);
            let mark = &mut out[i];
            // Without a pause between them, those of several are drawn without a gap.
            if several && mark.found.count > 1 && next.left() - mark.rect.right() < apart / 2.0 {
                mark.rect.max.x = next.left();
            }
            mark.room = next.left() - mark.rect.right();
            // Marks of moments that are near each other shrink rather than cover each other.
            if mark.found.count == 1 && mark.found.span.is_empty() && mark.room < 0.0 {
                let by = (-mark.room / 2.0).min(mark.rect.width() / 2.0 - t.scaled(SMALLEST)).max(0.0);
                mark.rect = mark.rect.shrink(by);
            }
        }
    }

    fn mark(&self, ui: &Ui, t: &Theme, s: &TimelineSizes, mark: &Mark) {
        let (lane, found, rect, p) = (&self.lanes[mark.lane], mark.found, mark.rect, &t.palette);
        let status = STATUSES[found.severity];
        let color = status.map_or(lane.color.unwrap_or(p.accent), |s| s.color(t));
        let (painter, seen, pad) = (ui.painter(), ui.clip_rect(), t.scaled(PAD));
        if !rect.expand2(vec2(t.scaled(s.moment), 0.0)).intersects(seen) && mark.room <= 0.0 {
            return;
        }
        let beside = |text: &str| {
            let room = mark.room.min(seen.right() - rect.right()) - 2.0 * pad;
            if room > t.scaled(LABEL_ROOM) && rect.right() > seen.left() {
                text_at(ui, pos2(rect.right() + pad, rect.center().y), text, small_font(t), p.muted, room);
            }
        };
        if found.count > 1 {
            painter.rect_filled(rect, 0.0, color);
            let (cap, gap) = (t.scaled(CAP), t.scaled(CAP_GAP));
            let above = rect.top() - gap;
            painter.rect_filled(Rect::from_x_y_ranges(rect.x_range(), above - cap..=above), 0.0, color);
            beside(&count(found));
        } else if found.span.is_empty() {
            painter.add(status_mark(status, rect.center(), rect.width() / 2.0, color));
            if mark.room > pad
                && let Some(label) = &lane.label
            {
                beside(&label(found.event));
            }
        } else if rect.width() < t.scaled(WIDE) {
            painter.rect_filled(rect, 0.0, color);
        } else {
            // Cut near the edges, where its corners are not seen.
            let shape = rect.intersect(seen.expand(2.0 * t.scaled(s.row)));
            let fill = color.lerp_to_gamma(p.panel, INSIDE);
            painter.add(t.surface(shape, t.style.corner.min(ROUNDEST), fill, Stroke::new(HAIRLINE, color)));
            let mut left = rect.left().max(seen.left()) + pad;
            if found.severity >= SERIOUS {
                let r = t.scaled(s.moment) * 0.8;
                painter.add(status_mark(status, pos2(left + r, rect.center().y), r, color));
                left += 2.0 * r + pad;
            }
            let room = rect.right().min(seen.right()) - left - pad;
            if room > t.scaled(LABEL_ROOM)
                && let Some(label) = &lane.label
            {
                text_at(ui, pos2(left, rect.center().y), &label(found.event), small_font(t), p.text, room);
            }
        }
    }

    fn arrows(
        &self,
        ui: &Ui,
        t: &Theme,
        s: &TimelineSizes,
        scale: Scale,
        chosen: Option<(usize, usize)>,
        middle: &dyn Fn((usize, usize)) -> f32,
    ) {
        let seen = ui.clip_rect();
        let there = |(lane, event): (usize, usize)| self.lanes.get(lane).is_some_and(|l| event < l.events.len());
        for link in self.links.iter().filter(|link| there(link.from) && there(link.to)) {
            let (first, second) = (self.span(link.from), self.span(link.to));
            let to = pos2(scale.x(second.start()) - t.scaled(s.moment), middle(link.to));
            // From the end of the first, or from the inside of one that still goes on when the second begins.
            let (left, right) = (scale.x(first.start()), scale.x(first.end()));
            let from = pos2(if first.end() > second.start() { (to.x - t.scaled(BEND)).max(left) } else { right }, middle(link.from));
            let bend = ((to.x - from.x).abs() / 2.0).clamp(t.scaled(BEND), seen.width().max(t.scaled(BEND)));
            if !Rect::from_two_pos(from, to).expand2(vec2(bend, t.scaled(s.arrow))).intersects(seen) {
                continue;
            }
            let lit = chosen.is_some_and(|at| at == link.from || at == link.to);
            let color = if lit { t.palette.accent } else { t.palette.muted.gamma_multiply(LINK) };
            let stroke = Stroke::new(if lit { s.chosen } else { HAIRLINE }, color);
            let head = t.scaled(s.arrow);
            let end = to - vec2(head, 0.0);
            let points = [from, from + vec2(bend, 0.0), end - vec2(bend, 0.0), end];
            ui.painter().add(CubicBezierShape::from_points_stroke(points, false, Color32::TRANSPARENT, stroke));
            let corners = vec![to, end + vec2(0.0, -head / 2.0), end + vec2(0.0, head / 2.0)];
            ui.painter().add(Shape::convex_polygon(corners, color, Stroke::NONE));
        }
    }

    /// An event in words: its label and when it was.
    fn say(&self, at: (usize, usize), scale: Scale) -> String {
        let (lane, span) = (&self.lanes[at.0], self.span(at));
        let label = lane.label.as_ref().map(|label| label(at.1) + "\n").unwrap_or_default();
        if span.is_empty() {
            format!("{label}{}", self.axis.moment(span.start(), scale.exact()))
        } else {
            format!("{label}{} ({})", self.axis.describe(span), self.axis.length(span))
        }
    }

    /// What is said about the mark under the pointer.
    fn tell(&self, mark: &Mark, scale: Scale) -> String {
        let (lane, event) = (&self.lanes[mark.lane], mark.found.event);
        let said = lane.tooltip.as_ref().map_or_else(|| self.say((mark.lane, event), scale), |tooltip| tooltip(event));
        if said.is_empty() {
            return said;
        }
        if mark.found.count > 1 {
            return format!("{}\n{}\n\n{said}", count(mark.found), self.axis.describe(mark.found.span));
        }
        match &lane.text {
            Some(text) if lane.tooltip.is_none() => format!("{said}\n{}", text(event)),
            _ => said,
        }
    }
}

/// How many events a mark stands for, written so that it needs no words.
fn count(found: Found) -> String {
    format!("× {}{}", crate::shared::grouped(found.count as u128), if found.more { "+" } else { "" })
}

/// Where an event is drawn, on a row with this middle.
fn place(t: &Theme, s: &TimelineSizes, scale: Scale, span: Span, middle: f32) -> Rect {
    let (left, right) = (scale.x(span.start()), scale.x(span.end()));
    if span.is_empty() {
        return Rect::from_center_size(pos2(left, middle), vec2(1.0, 1.0) * 2.0 * t.scaled(s.moment));
    }
    let half = t.scaled(s.bar) / 2.0;
    Rect::from_min_max(pos2(left, middle - half), pos2(right.max(left + t.scaled(2.0)), middle + half))
}
