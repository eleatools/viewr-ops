//! Rows of the same height, one for each item: scrolling among them, and choosing one with the mouse and the keys.

use super::{
    Span, choose,
    controls::{Controls, pressed},
    find, first, grouped,
    menu::{Items, asked},
    scroll::{self, Extent},
};
use std::ops::Range;
use viewr::{
    Button, Theme,
    egui::{Align, Event, Id, Layout, Rect, Response, Shape, Stroke, Ui, UiBuilder},
};

/// The space beside the button that goes to the end.
const AWAY: f32 = 8.0;

/// Items in rows, in the order that the app has them.
pub(crate) struct Rows<'r, K> {
    pub id: Id,
    /// Where the rows are, with the room for their bar.
    pub view: Rect,
    /// The height of a row.
    pub height: f32,
    /// How many items there are, and which of them have a row.
    pub count: usize,
    pub shown: Range<usize>,
    /// How many items the app dropped before the first.
    pub dropped: usize,
    pub key: &'r dyn Fn(usize) -> K,
    /// An item as it is copied.
    pub text: &'r dyn Fn(usize) -> String,
    /// Whether the view uses the arrows to the sides itself.
    pub sideways: bool,
}

/// Where the rows are after what the user did. Items are given by their index.
pub(crate) struct Moved<K> {
    pub r: Response,
    /// Where the rows are, without the bar.
    pub body: Rect,
    pub extent: Extent,
    /// How many rows are above the view.
    pub top: f64,
    pub chosen: Option<usize>,
    pub hovered: Option<usize>,
    pub clicked: Option<usize>,
    /// The one whose menu was asked for.
    pub asked: Option<usize>,
    /// Whether the app or the keys chose another one, which is to be brought into view.
    pub brought: bool,
    pub selected: bool,
    pub opened: Option<K>,
}

impl<K> Moved<K> {
    /// The items on the screen, up to the last one that has a row, and how far the top of the first is below that of the view.
    pub fn seen(&self, rows: &Rows<'_, K>) -> (Range<usize>, f32) {
        let above = self.top.floor();
        let from = rows.shown.start + above as usize;
        let to = rows.shown.end.min(from + (self.body.height() / rows.height).ceil() as usize + 1);
        (from..to.max(from), (above - self.top) as f32 * rows.height)
    }
}

/// The items in a range, of so many that are in order. A range without a length has those of its moment.
pub(crate) fn within(count: usize, at: Option<&dyn Fn(usize) -> i128>, range: Option<Span>) -> Range<usize> {
    let (Some(at), Some(range)) = (at, range) else { return 0..count };
    let end = range.end().max(range.start().saturating_add(1));
    let from = first(0..count, |i| at(i) < range.start());
    from..first(from..count, |i| at(i) < end)
}

impl<K: PartialEq + Clone + Send + Sync + 'static> Rows<'_, K> {
    /// Moves and chooses as the user or the app wants. `follow` keeps the last row in view, until the user goes elsewhere.
    pub fn go(
        &self,
        ui: &Ui,
        c: &Controls,
        selected: &mut Option<&mut Option<K>>,
        menu: &Option<Items<'_, K>>,
        follow: &mut bool,
    ) -> Moved<K> {
        let (id, view, from) = (self.id, self.view, self.shown.start);
        let count = self.shown.end.saturating_sub(from);
        let seen = f64::from(view.height() / self.height);
        let extent = Extent { all: count as f64, seen, unit: self.height };
        let bar = if extent.furthest() > 0.0 { scroll::room(ui) } else { 0.0 };
        let body = view.with_max_x(view.right() - bar);
        let r = ui.interact(body, id, c.sense(false));

        // The scroll position is counted from the first item ever, so that dropping or filtering items does not move it.
        let base = (self.dropped + from) as f64;
        let (top_id, known_id) = (id.with("top"), id.with("known"));
        let mut top = ui.data(|d| d.get_temp::<f64>(top_id)).unwrap_or(base) - base;
        if *follow {
            top = extent.furthest();
        }
        if scroll::scroll(ui, id, scroll::DOWN, (body, view.with_min_x(body.right())), extent, &mut top) {
            *follow = top >= extent.furthest();
        }

        let selects = selected.is_some();
        let (mut any, mut brought, mut opened, mut clicked) = (false, false, None, None);
        let chosen_key = selected.as_ref().and_then(|s| (**s).clone());
        let mut chosen = chosen_key.as_ref().and_then(|key| self.place(ui, id, key));
        // The row of an item, when it has one.
        let row_of = |at: Option<usize>| at.and_then(|at| at.checked_sub(from)).filter(|at| *at < count);
        // A choice of the app is brought into view. It is compared by key, as places change when others come and go.
        if let Some(row) = row_of(chosen)
            && ui.data(|d| d.get_temp::<Option<K>>(known_id)).unwrap_or_default() != chosen_key
        {
            scroll::reveal(&mut top, extent, row as f64, row as f64 + 1.0);
            (*follow, brought) = (false, true);
        }
        if c.focused(ui, &r, self.sideways, true) {
            // Without a chosen item, the keys start from what is in view.
            let start = row_of(chosen).or_else(|| (count > 0).then_some(if selects && *follow { count } else { top as usize }));
            if let Some(to) = scroll::walk(ui, c, start, count, (seen as usize).saturating_sub(1)) {
                if selects {
                    (chosen, brought) = (Some(to + from), true);
                    any |= choose(chosen.map(self.key), selected);
                    scroll::reveal(&mut top, extent, to as f64, to as f64 + 1.0);
                } else {
                    top = (to as f64).min(extent.furthest());
                }
                *follow = !selects && top >= extent.furthest();
            }
            if let Some(at) = chosen {
                let (open, copy) = ui.input_mut(|i| (pressed(i, &c.open) > 0, i.events.iter().any(|e| matches!(e, Event::Copy))));
                if open {
                    opened = Some((self.key)(at));
                }
                if copy {
                    ui.ctx().copy_text((self.text)(at));
                }
            }
        }

        // The item in the row at this height.
        let item_at = |y: f32| {
            let row = (top + f64::from((y - view.top()) / self.height)).floor();
            (row >= 0.0 && row < count as f64).then_some(row as usize + from)
        };
        // egui also takes Enter for a click, but that has no place.
        if let Some(at) = r.interact_pointer_pos().filter(|_| r.clicked()) {
            c.focus(&r);
            let at = item_at(at.y);
            clicked = at;
            if selects {
                chosen = at;
                any |= choose(at.map(self.key), selected);
                *follow &= at.is_none();
            }
            if c.double_clicked(&r) {
                opened = at.map(self.key);
            }
        }
        let asked = asked(&r, menu).and_then(|at| item_at(at.y));
        if asked.is_some() {
            c.focus(&r);
            if selects {
                (chosen, *follow) = (asked, false);
                any |= choose(asked.map(self.key), selected);
            }
        }
        let hovered = r.hover_pos().and_then(|at| item_at(at.y));
        ui.data_mut(|d| {
            d.insert_temp(known_id, chosen.map(self.key));
            d.insert_temp(top_id, top + base);
        });
        Moved { r, body, extent, top, chosen, hovered, clicked, asked, brought, selected: any, opened }
    }

    /// Whether the last row is kept in view: as the app says, or else as it was before.
    pub fn follows(&self, ui: &Ui, own: &Option<&mut bool>) -> bool {
        own.as_ref().map_or_else(|| ui.data(|d| d.get_temp(self.id.with("follow"))).unwrap_or(true), |own| **own)
    }

    /// Keeps whether the last row is followed, also for the app. While it is not, a button goes there, with how many items came since.
    pub fn resume(&self, ui: &mut Ui, t: &Theme, moved: &Moved<K>, mut follow: bool, own: Option<&mut bool>) {
        let (follow_id, end_id) = (self.id.with("follow"), self.id.with("end"));
        // How many there were when it stopped following.
        let end = self.dropped + self.shown.end;
        let before = ui.data(|d| d.get_temp::<usize>(end_id)).filter(|_| !follow).unwrap_or(end);
        if !follow && moved.extent.furthest() - moved.top > 0.0 && self.to_end(ui, t, moved.body, end - before.min(end)) {
            follow = true;
            ui.ctx().request_repaint();
        }
        ui.data_mut(|d| {
            d.insert_temp(end_id, before);
            d.insert_temp(follow_id, follow);
        });
        if let Some(own) = own {
            *own = follow;
        }
    }

    /// The button that goes to the end.
    fn to_end(&self, ui: &mut Ui, t: &Theme, view: Rect, new: usize) -> bool {
        let text = if new > 0 { format!("↓ {}", grouped(new as u128)) } else { "↓".to_owned() };
        let place = UiBuilder::new().scope_id(self.id.with("resume")).max_rect(view.shrink(t.scaled(AWAY)));
        let mut ui = ui.new_child(place.layout(Layout::bottom_up(Align::Max)));
        // The rows behind it do not show through, as in some styles a button is only an outline.
        let behind = ui.painter().add(Shape::Noop);
        let r = Button::new(text).primary().show(&mut ui);
        ui.painter().set(behind, t.surface(r.rect, t.style.corner, t.palette.panel, Stroke::NONE));
        r.clicked()
    }

    /// The item with this key.
    pub fn place(&self, ui: &Ui, id: Id, key: &K) -> Option<usize> {
        // Known by its number, which stays the same when others are dropped.
        let numbers = self.dropped..self.dropped + self.count;
        let is_it = |at: &usize| numbers.contains(at) && (self.key)(*at - self.dropped) == *key;
        find(ui, id, is_it, || numbers.clone().find(is_it)).map(|at| at - self.dropped)
    }
}

/// The width of a column with texts of this width. It only grows, so that nothing jumps while rows go by, until the width of the view or
/// the size of text changes.
pub(crate) fn widest(ui: &Ui, id: Id, within: (f32, f32), now: f32) -> f32 {
    let before = ui.data(|d| d.get_temp::<((f32, f32), f32)>(id)).filter(|(then, _)| *then == within);
    let widest = before.map_or(now, |(_, widest)| widest.max(now));
    ui.data_mut(|d| d.insert_temp(id, (within, widest)));
    widest
}
