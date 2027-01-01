//! Messages between participants, in order.

use super::{Overrides, ViewResponse};
use crate::shared::{
    Axis, Controls, MILLISECOND, Span,
    controls::steps,
    draw::{
        self, HAIRLINE, SERIOUS, free_height, free_width, inside, mono_font, one_line, row_height, severity, small_font, status_mark, tell,
        text_at, usable,
    },
    menu::{Items, menu},
    rows::{Moved, Rows, widest, within},
    scroll::{self, Extent},
    sizes::{Change, sizes},
};
use std::{ops::Range, sync::Arc};
use viewr::{
    Status, Theme,
    egui::{Color32, Galley, Id, Pos2, Rect, Role, Shape, Stroke, Ui, Vec2, WidgetInfo, pos2, vec2},
};

/// The height without anything that says otherwise, in messages.
const MESSAGES: f32 = 12.0;
const NARROWEST: f32 = 80.0;
/// No participant is narrower than this, or there would be more of them on a screen than can be drawn in time.
const LEAST: f32 = 8.0;
/// Half the width of the head of an arrow, as a part of its length.
const HEAD: f32 = 0.45;
/// How far a message to oneself goes to the side, for each point that it goes down.
const LOOP: f32 = 1.4;

type Moment<'a> = Box<dyn Fn(usize) -> i128 + 'a>;
type Of<'a, T> = Option<Box<dyn Fn(usize) -> T + 'a>>;

/// A sequence diagram: who said what to whom, in order, such as the packets of a connection or the calls between services.
///
/// ```
/// # struct Packet { from: usize, to: usize, at: i128, summary: String }
/// # fn draw(ui: &mut viewr::egui::Ui, packets: &[Packet], chosen: &mut Option<usize>) {
/// use viewr_ops::{Axis, Sequence};
///
/// Sequence::new(&["client", "proxy", "server"], packets.len(), |i| (packets[i].from, packets[i].to))
///     .label(|i| &packets[i].summary)
///     .at(Axis::clock(), |i| packets[i].at)
///     .select(chosen)
///     .show(ui);
/// # }
/// ```
///
/// Each message has a row of its own, in the order that your app has them. They are evenly spaced, so that those a moment apart can be read
/// as well as those an hour apart. Only the ones on the screen are read, so there can be millions.
///
/// A message to its own sender is a loop. One from or to a participant that is not there has a row, but no arrow. Labels that are cut off
/// are in the tooltip. A status gives an arrow its colour, and warnings and errors also have a mark.
///
/// # Keys
///
/// The up and down arrows, Page Up, Page Down, Home and End choose a message, or scroll when messages cannot be chosen. The left and right
/// arrows scroll when there are more participants than fit. Enter opens the chosen message, and Ctrl+C copies its label.
#[must_use = "nothing is drawn without `show`"]
pub struct Sequence<'a, K = usize> {
    participants: usize,
    who: Box<dyn Fn(usize) -> &'a str + 'a>,
    count: usize,
    message: Box<dyn Fn(usize) -> (usize, usize) + 'a>,
    label: Of<'a, String>,
    at: Option<(Axis<'a>, Moment<'a>)>,
    status: Of<'a, Option<Status>>,
    color: Of<'a, Option<Color32>>,
    tooltip: Of<'a, String>,
    /// Given the place of a message, and how many were dropped before the first.
    key: Box<dyn Fn(usize, usize) -> K + 'a>,
    selected: Option<&'a mut Option<K>>,
    menu: Option<Items<'a, K>>,
    follow: Option<&'a mut bool>,
    dropped: usize,
    range: Option<Span>,
    height: Option<f32>,
    empty: String,
    name: String,
    controls: Controls,
    sizes: Change<'a, SequenceSizes>,
    over: Overrides,
}

view!(id ['a, K] Sequence<'a, K>, SequenceSizes);
controls!(['a, K] Sequence<'a, K>);

sizes! {
    /// The sizes of what a [`Sequence`] draws.
    SequenceSizes {
        /// The least width of a participant, 8 at least. They share the width there is.
        participant: 130.0,
        /// The space between two messages.
        row_gap: 8.0 / 3.0,
        /// The space at both sides.
        side: 6.0,
        /// The space between the times and the participants.
        between: 12.0,
        /// The thickness of the arrows.
        line: 1.5,
        /// The head of an arrow.
        arrow: 7.0,
        /// The mark of a warning or an error, from its middle to its edge.
        status: 4.5,
    }
}

impl<'a> Sequence<'a> {
    /// These participants, from left to right, and this many messages, from top to bottom. `message` gives the indices of the participants
    /// that one goes from and to.
    pub fn new<S: AsRef<str>>(participants: &'a [S], count: usize, message: impl Fn(usize) -> (usize, usize) + 'a) -> Self {
        Self {
            participants: participants.len(),
            who: Box::new(|i| participants[i].as_ref()),
            count,
            message: Box::new(message),
            label: None,
            at: None,
            status: None,
            color: None,
            tooltip: None,
            key: Box::new(|i, dropped| i + dropped),
            selected: None,
            menu: None,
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

impl<'a, K> Sequence<'a, K> {
    /// The key your app knows a message by, given its index. By default, that is its number, counted from the first message there ever
    /// was. Call this before [`select`](Self::select) and [`menu`](Self::menu).
    pub fn key<L>(self, key: impl Fn(usize) -> L + 'a) -> Sequence<'a, L> {
        Sequence {
            participants: self.participants,
            who: self.who,
            count: self.count,
            message: self.message,
            label: self.label,
            at: self.at,
            status: self.status,
            color: self.color,
            tooltip: self.tooltip,
            key: Box::new(move |i, _| key(i)),
            selected: None,
            menu: None,
            follow: self.follow,
            dropped: self.dropped,
            range: self.range,
            height: self.height,
            empty: self.empty,
            name: self.name,
            controls: self.controls,
            sizes: self.sizes,
            over: self.over,
        }
    }
    /// What a message says, written on its arrow.
    pub fn label<S: Into<String>>(mut self, label: impl Fn(usize) -> S + 'a) -> Self {
        self.label = Some(Box::new(move |i| label(i).into()));
        self
    }
    /// When each message was sent, or where it is, and how to write that.
    pub fn at(mut self, axis: Axis<'a>, at: impl Fn(usize) -> i128 + 'a) -> Self {
        self.at = Some((axis, Box::new(at)));
        self
    }
    /// The status of a message, which gives its arrow a colour and, when it is serious, a mark.
    pub fn status(mut self, status: impl Fn(usize) -> Option<Status> + 'a) -> Self {
        self.status = Some(Box::new(status));
        self
    }
    /// The colour of the arrow of a message, in place of that of its status. `None` keeps that.
    pub fn color(mut self, color: impl Fn(usize) -> Option<Color32> + 'a) -> Self {
        self.color = Some(Box::new(color));
        self
    }
    /// A tooltip for each message, by its index, in place of the label of one that is cut off. An empty one is not shown.
    pub fn tooltip<S: Into<String>>(mut self, tooltip: impl Fn(usize) -> S + 'a) -> Self {
        self.tooltip = Some(Box::new(move |i| tooltip(i).into()));
        self
    }
    /// Lets the user choose a message. Your app keeps its key. One that your app chooses is brought into view.
    pub fn select(mut self, selected: &'a mut Option<K>) -> Self {
        self.selected = Some(selected);
        self
    }
    /// A menu that opens when a message is clicked with the secondary button, which chooses it too. `items` is given its key.
    pub fn menu(mut self, items: impl FnMut(&mut Ui, &K) + 'a) -> Self {
        self.menu = Some(Box::new(items));
        self
    }
    /// Keeps the newest message in view while this is true, for messages that come in live. It becomes false when the user scrolls away or
    /// chooses a message, and true again at the end, where a button goes that says how many came since.
    pub fn follow(mut self, follow: &'a mut bool) -> Self {
        self.follow = Some(follow);
        self
    }
    /// How many older messages your app has dropped. With it, the messages in view stay in place when more are.
    pub fn dropped(mut self, dropped: usize) -> Self {
        self.dropped = dropped;
        self
    }
    /// Shows only the messages in this range, such as that of a [`Timeline`](crate::Timeline). `None` is all of them. The messages must be
    /// in order, and have a time from [`at`](Self::at).
    pub fn range(mut self, range: Option<Span>) -> Self {
        self.range = range;
        self
    }
    /// The height. By default, it fills what is there, or takes a dozen messages inside a scroll area.
    pub fn height(mut self, height: f32) -> Self {
        self.height = usable(height);
        self
    }
    /// What to say when there are no messages.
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

/// Where the participants are.
#[derive(Clone, Copy)]
struct Columns {
    /// Where they can be seen.
    view: Rect,
    width: f32,
    /// How many are to the left of the view.
    left: f64,
}

impl Columns {
    /// The middle of one.
    fn x(self, participant: usize) -> f32 {
        self.view.left() + ((participant as f64 + 0.5 - self.left) * f64::from(self.width)) as f32
    }
    /// Those that can be seen, of so many.
    fn seen(self, count: usize) -> Range<usize> {
        let to = (self.left + f64::from(self.view.width() / self.width)).ceil() as usize;
        self.left as usize..to.min(count)
    }
}

/// What is on the screen of a message.
#[derive(Default)]
struct Drawn {
    /// Whether all of it can be read.
    whole: bool,
    /// Where its label is.
    over: Option<Rect>,
}

impl<K: PartialEq + Clone + Send + Sync + 'static> Sequence<'_, K> {
    /// Draws the messages over the width there is.
    pub fn show(mut self, ui: &mut Ui) -> ViewResponse<K> {
        std::mem::take(&mut self.over).section(ui, |ui, t, id| self.draw(ui, t, id))
    }

    fn draw(mut self, ui: &mut Ui, t: &Arc<Theme>, id: Id) -> ViewResponse<K> {
        let (s, c) = (SequenceSizes::of(t, self.sizes.take()), std::mem::take(&mut self.controls));
        let (p, small) = (&t.palette, small_font(t));
        let line = row_height(ui, &small);
        let row = (line.max(row_height(ui, &mono_font(t))) + t.scaled(s.arrow) + t.scaled(s.row_gap)).ceil();
        let head = (line + t.scaled(s.row_gap)).ceil();
        let width = free_width(ui, t.scaled(NARROWEST));
        let height = self.height.or_else(|| free_height(ui)).unwrap_or(MESSAGES * row + head).max(head + row);
        let (_, outer) = ui.allocate_space(vec2(width, height));

        let moment: Option<&dyn Fn(usize) -> i128> = self.at.as_ref().map(|(_, at)| &**at);
        let shown = within(self.count, moment, self.range);
        // The day stands above the times. The first and the last are as wide as any between them.
        let day = |i: usize| self.at.as_ref().and_then(|(axis, at)| axis.day(at(i)));
        let mut times = 0.0_f32;
        if let (Some((axis, at)), false) = (&self.at, shown.is_empty()) {
            let texts = [shown.start, shown.end - 1].map(|i| (axis.time(at(i), MILLISECOND), mono_font(t)));
            for (text, font) in texts.into_iter().chain(day(shown.start).map(|day| (day, small.clone()))) {
                times = times.max(one_line(ui, &text, font, p.muted, width / 2.0).size().x);
            }
            times = widest(ui, id.with("time"), (width, t.text_size), times) + t.scaled(s.between);
        }
        let times = t.scaled(s.side) + times;

        // Each bar takes room from what the other one scrolls.
        let least = t.scaled(s.participant.max(LEAST));
        let (room, below, needed) = (scroll::room(ui), outer.top() + head, least * self.participants as f32);
        let high = |across: bool| shown.len() as f32 * row > outer.bottom() - below - if across { room } else { 0.0 };
        let free = |down: bool| (width - times - t.scaled(s.side) - if down { room } else { 0.0 }).max(1.0);
        let across = needed > free(high(needed > free(false)));
        let bottom = (outer.bottom() - if across { room } else { 0.0 }).max(below + 1.0);

        let (mut selected, mut items, own) = (self.selected.take(), self.menu.take(), self.follow.take());
        let rows = Rows {
            id,
            view: Rect::from_min_max(pos2(outer.left(), below), pos2(outer.right(), bottom)),
            height: row,
            count: self.count,
            shown,
            dropped: self.dropped,
            key: &|i| (self.key)(i, self.dropped),
            text: &|i| self.say(i),
            sideways: across,
        };
        // Messages that were recorded start at the first one.
        let mut follow = own.is_some() && rows.follows(ui, &own);
        let moved = rows.go(ui, &c, &mut selected, &items, &mut follow);
        let (r, body) = (&moved.r, moved.body);

        let view = Rect::from_min_max(
            pos2(outer.left() + times, outer.top()),
            pos2((body.right() - t.scaled(s.side)).max(outer.left() + times + 1.0), body.bottom()),
        );
        let count = self.participants;
        let mut columns = Columns { view, width: (view.width() / count.max(1) as f32).max(least), left: 0.0 };
        let left_id = id.with("left");
        let extent = Extent { all: count as f64, seen: f64::from(view.width() / columns.width), unit: columns.width };
        if across {
            columns.left = ui.data(|d| d.get_temp(left_id)).unwrap_or_default();
            if r.has_focus() && c.keyboard {
                columns.left += f64::from(ui.input_mut(|i| steps(i, &c.right, &c.left)));
            }
            if let Some((from, to)) = moved.chosen.filter(|_| moved.brought).and_then(|at| self.ends(at)) {
                // Where it goes to counts most, when there is no room for both.
                for at in [from, to] {
                    scroll::reveal(&mut columns.left, extent, at as f64, at as f64 + 1.0);
                }
            }
            let bar = Rect::from_min_max(pos2(view.left(), bottom), pos2(view.right(), outer.bottom()));
            scroll::scroll(ui, id, scroll::ACROSS, (view, bar), extent, &mut columns.left);
        }
        ui.data_mut(|d| d.insert_temp(left_id, columns.left));

        r.widget_info(|| {
            let message = moved.chosen.map(|at| format!("{} {}", self.ways(at), self.say(at))).unwrap_or_default();
            WidgetInfo::labeled(Role::ListBox, ui.is_enabled(), format!("{} {message}", self.name))
        });
        if moved.selected {
            ui.ctx().request_repaint();
        }
        if ui.is_rect_visible(outer) {
            self.messages(ui, t, &s, columns, head, &rows, &moved, selected.is_some());
            if let Some(day) = rows.shown.clone().nth(moved.top.ceil() as usize).or(rows.shown.clone().last()).and_then(day) {
                let most = (times - t.scaled(s.between) - t.scaled(s.side)).max(0.0);
                text_at(ui, pos2(outer.left() + t.scaled(s.side), outer.top() + head / 2.0), &day, small, p.muted, most);
            }
            ui.painter().hline(outer.x_range(), below - HAIRLINE / 2.0, Stroke::new(HAIRLINE, p.line));
            if rows.shown.is_empty() {
                draw::nothing(ui, t, body, &self.empty);
            }
            draw::focus(ui, t, r, body);
        }
        if own.is_some() {
            rows.resume(ui, t, &moved, follow, own);
        }
        let there = |key: &K| rows.place(ui, id.with("menu"), key).is_some();
        menu(ui, r, moved.asked.map(rows.key), there, &mut items);
        ViewResponse { selected: moved.selected, opened: moved.opened }
    }

    /// The participants of a message, when both are there.
    fn ends(&self, i: usize) -> Option<(usize, usize)> {
        Some((self.message)(i)).filter(|(from, to)| (*from).max(*to) < self.participants)
    }
    /// The names of the participants of a message.
    fn ways(&self, i: usize) -> String {
        let (from, to) = (self.message)(i);
        let name = |i: usize| if i < self.participants { (self.who)(i) } else { "?" };
        format!("{} → {}", name(from), name(to))
    }
    /// The label of a message or, without one, its participants.
    fn say(&self, i: usize) -> String {
        self.label.as_ref().map_or_else(|| self.ways(i), |label| label(i))
    }

    /// Draws the names above.
    fn names(&self, ui: &mut Ui, t: &Theme, s: &SequenceSizes, columns: Columns, head: f32) {
        let (p, small) = (&t.palette, small_font(t));
        let inside = inside(ui, columns.view);
        let top = columns.view.top();
        for i in columns.seen(self.participants) {
            let x = columns.x(i);
            let name = one_line(&inside, (self.who)(i), small.clone(), p.text, (columns.width - t.scaled(s.side)).max(0.0));
            inside.painter().galley(pos2(x, top + head / 2.0) - name.size() / 2.0, name, p.text);
        }
    }

    /// Draws what is on the screen.
    #[expect(clippy::too_many_arguments)]
    fn messages(
        &self,
        ui: &mut Ui,
        t: &Theme,
        s: &SequenceSizes,
        columns: Columns,
        head: f32,
        rows: &Rows<'_, K>,
        moved: &Moved<K>,
        selects: bool,
    ) {
        let (p, body) = (&t.palette, moved.body);
        let (seen, above) = moved.seen(rows);
        let place = |i: usize| {
            let top = body.top() + above + (i - seen.start) as f32 * rows.height;
            Rect::from_min_size(pos2(body.left(), top), vec2(body.width(), rows.height))
        };
        let behind = inside(ui, body);
        for i in seen.clone() {
            // By its number, so that stripes stay with their messages when older ones are dropped.
            behind.painter().add(t.row(place(i), i + self.dropped, moved.chosen == Some(i), moved.hovered == Some(i) && selects));
        }
        self.names(ui, t, s, columns, head);
        let front = inside(ui, columns.view.intersect(body));
        // Behind the messages, but known only after them: the lines of the participants stop where a label is in the way.
        let (lines, mut labels) = (front.painter().add(Shape::Noop), Vec::new());
        for i in seen.clone() {
            let rect = place(i);
            if let Some((axis, at)) = &self.at {
                let left = body.left() + t.scaled(s.side);
                let room = (columns.view.left() - left - t.scaled(s.between)).max(0.0);
                text_at(&behind, pos2(left, rect.center().y), &axis.time(at(i), MILLISECOND), mono_font(t), p.muted, room);
            }
            let drawn = self.message_in(&front, t, s, columns, rect, i);
            labels.extend(drawn.over);
            if moved.hovered == Some(i) {
                let mut here = moved.r.clone();
                here.interact_rect = rect.with_min_x(columns.view.left()).intersect(body);
                match &self.tooltip {
                    Some(tooltip) => tell(ui, &here, &tooltip(i)),
                    None if !drawn.whole => tell(ui, &here, &self.say(i)),
                    None => {}
                }
            }
        }
        let mut parts = Vec::new();
        for x in columns.seen(self.participants).map(|participant| columns.x(participant)) {
            let mut top = body.top();
            let ends = labels.iter().filter(|label| label.x_range().contains(x)).map(|label| (label.top(), label.bottom()));
            for (end, next) in ends.chain([(body.bottom(), body.bottom())]) {
                if end > top {
                    parts.push(Shape::line_segment([pos2(x, top), pos2(x, end)], Stroke::new(HAIRLINE, p.line)));
                }
                top = next;
            }
        }
        front.painter().set(lines, Shape::Vec(parts));
    }

    /// Draws a message in its row.
    fn message_in(&self, ui: &Ui, t: &Theme, s: &SequenceSizes, columns: Columns, row: Rect, i: usize) -> Drawn {
        let Some((from, to)) = self.ends(i) else { return Drawn::default() };
        let (p, small, painter) = (&t.palette, small_font(t), ui.painter());
        let status = self.status.as_ref().and_then(|status| status(i));
        let color = self.color.as_ref().and_then(|color| color(i)).unwrap_or(status.map_or(p.muted, |s| s.color(t)));
        let (stroke, head) = (Stroke::new(t.scaled(s.line), color), t.scaled(s.arrow));
        let line = row_height(ui, &small);
        // The label, with the arrow under it.
        let top = row.center().y - (line + head) / 2.0;
        let y = top + line + head / 2.0;
        let tip = |at: Pos2, to: Vec2| {
            let (back, side) = (at - to * head, to.rot90() * head * HEAD);
            painter.add(Shape::convex_polygon(vec![at, back + side, back - side], color, Stroke::NONE));
        };
        let (start, end) = (columns.x(from), columns.x(to));
        let (left, right) = if from == to {
            let (upper, out) = (top + line / 2.0, start + (y - top - line / 2.0) * LOOP);
            let back = pos2(start + head.min(out - start), y);
            painter.add(Shape::line(vec![pos2(start, upper), pos2(out, upper), pos2(out, y), back], stroke));
            tip(pos2(start, y), Vec2::LEFT);
            // Up to the next participant, or to the end after the last one.
            (out, if to + 1 < self.participants { columns.x(to + 1) } else { columns.view.right() })
        } else {
            let to = if end > start { Vec2::RIGHT } else { Vec2::LEFT };
            painter.line_segment([pos2(start, y), pos2(end, y) - to * head], stroke);
            tip(pos2(end, y), to);
            (start.min(end), start.max(end))
        };
        if left >= columns.view.right() || right <= columns.view.left() {
            return Drawn::default();
        }

        // In the middle of what can be seen of the arrow.
        let (left, right) = (left.max(columns.view.left()) + t.scaled(s.side), right.min(columns.view.right()) - t.scaled(s.side));
        let radius = t.scaled(s.status);
        let mark = if severity(status) >= SERIOUS { 2.0 * radius + t.scaled(s.side) / 2.0 } else { 0.0 };
        let label = self.label.as_ref().map(|label| one_line(ui, &label(i), small, p.text, (right - left - mark).max(0.0)));
        let wide = mark + label.as_ref().map_or(0.0, |label: &Arc<Galley>| label.size().x);
        let at = if from == to { left } else { (left + right - wide) / 2.0 };
        let symbol = (mark > 0.0).then(|| status_mark(status, pos2(at + radius, top + line / 2.0), radius, color));
        let Some(label) = label else {
            painter.extend(symbol);
            return Drawn { whole: true, over: None };
        };
        painter.extend(symbol);
        let drawn = Drawn { whole: !label.elided, over: Some(Rect::from_min_size(pos2(at, top), vec2(wide, line))) };
        painter.galley(pos2(at + mark, top), label, p.text);
        drawn
    }
}
