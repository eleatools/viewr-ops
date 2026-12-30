//! Scrolling through more than a screen could ever hold. egui measures how far something is scrolled in points, which are no longer exact
//! some million rows down. Here it is counted in rows.

use super::draw::scaled;
use viewr::{
    Theme,
    egui::{Id, Key, Modifiers, Rect, Sense, Ui, lerp, remap_clamp},
};

/// The width of a bar and of the room it has, and the least length of its handle.
const BAR: f32 = 6.0;
const ROOM: f32 = 10.0;
const SHORTEST: f32 = 24.0;
/// How strongly the handle shows, at rest and in use.
const REST: f32 = 0.22;
const USED: f32 = 0.5;

/// The room of a bar beside what it scrolls.
pub(crate) fn room(t: &Theme) -> f32 {
    scaled(t, ROOM)
}

/// What is scrolled: how much there is, and how much of it can be seen, in units that are each this many points long.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Extent {
    pub all: f64,
    pub seen: f64,
    pub unit: f32,
}

impl Extent {
    pub fn furthest(self) -> f64 {
        (self.all - self.seen).max(0.0)
    }
}

/// Scrolls with the wheel over `view` and with the bar, which it draws in `bar`, sideways when that is wider than high. Returns whether
/// the user scrolled. The wheel is left to the page at the ends.
pub(crate) fn scroll(ui: &Ui, t: &Theme, id: Id, (view, bar): (Rect, Rect), extent: Extent, at: &mut f64) -> bool {
    let axis = usize::from(bar.width() <= bar.height());
    let furthest = extent.furthest();
    *at = if at.is_finite() { at.clamp(0.0, furthest) } else { 0.0 };
    if furthest <= 0.0 {
        return false;
    }
    let before = *at;
    if ui.rect_contains_pointer(view.union(bar)) {
        ui.input_mut(|i| {
            let by = f64::from(i.smooth_scroll_delta[axis] / extent.unit.max(f32::EPSILON));
            let to = (*at - by).clamp(0.0, furthest);
            if to != *at {
                *at = to;
                i.smooth_scroll_delta[axis] = 0.0;
            }
        });
    }

    let (start, length) = (bar.min[axis], bar.size()[axis]);
    let handle = (length * (extent.seen / extent.all) as f32).max(scaled(t, SHORTEST)).min(length);
    let track = (length - handle).max(f32::EPSILON);
    let r = ui.interact(bar, id.with(("scroll", axis)), Sense::click_and_drag());
    let place = |at: f64| start + track * (at / furthest) as f32;
    if let Some(pointer) = r.interact_pointer_pos() {
        // Held where it was taken, or by its middle when the bar is pressed beside it.
        let grab_id = r.id.with("grab");
        let pointer = pointer[axis];
        let grab = ui.data(|d| d.get_temp::<f32>(grab_id)).unwrap_or_else(|| {
            let within = pointer - place(*at);
            if (0.0..=handle).contains(&within) { within } else { handle / 2.0 }
        });
        ui.data_mut(|d| d.insert_temp(grab_id, grab));
        *at = remap_clamp(f64::from(pointer - grab - start), 0.0..=f64::from(track), 0.0..=furthest);
    } else {
        ui.data_mut(|d| d.remove::<f32>(r.id.with("grab")));
    }

    let thick = scaled(t, BAR);
    let mut shape = bar;
    let across = 1 - axis;
    shape.min[across] = bar.center()[across] - thick / 2.0;
    shape.max[across] = bar.center()[across] + thick / 2.0;
    shape.min[axis] = place(*at);
    shape.max[axis] = place(*at) + handle;
    let used = ui.ctx().animate_bool(r.id, r.hovered() || r.dragged());
    ui.painter().rect_filled(shape, thick / 2.0, t.palette.text.gamma_multiply(lerp(REST..=USED, used)));
    *at != before
}

/// Brings the units from one place up to another into view, by scrolling no further than needed.
pub(crate) fn reveal(at: &mut f64, extent: Extent, from: f64, to: f64) {
    if from < *at {
        *at = from;
    } else if to > *at + extent.seen {
        *at = (to - extent.seen).min(from);
    }
    *at = at.clamp(0.0, extent.furthest());
}

/// Where the keys that move through a list go to from a row, or nowhere when none was pressed. The arrows, Page Up, Page Down, Home and
/// End are the same on every keyboard.
pub(crate) fn walk(ui: &Ui, now: Option<usize>, count: usize, page: usize) -> Option<usize> {
    let last = count.checked_sub(1)?;
    ui.input_mut(|i| {
        let mut to = now;
        let mut moved = false;
        for (key, forward, by) in [
            (Key::ArrowDown, true, 1),
            (Key::ArrowUp, false, 1),
            (Key::PageDown, true, page.max(1)),
            (Key::PageUp, false, page.max(1)),
            (Key::End, true, count),
            (Key::Home, false, count),
        ] {
            for _ in 0..i.count_and_consume_key(Modifiers::NONE, key) {
                to = Some(match to {
                    Some(at) if forward => at.saturating_add(by).min(last),
                    Some(at) => at.saturating_sub(by),
                    // The first press goes to an end.
                    None if key == Key::End => last,
                    None => 0,
                });
                moved = true;
            }
        }
        to.filter(|_| moved)
    })
}
