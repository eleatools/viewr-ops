//! Scrolling, counted in rows. egui counts it in points, which are no longer exact some million rows down.

use viewr::egui::{Id, Key, Modifiers, Rect, Role, Sense, Ui, WidgetInfo, lerp, remap_clamp};

/// The room of a bar beside what it scrolls.
pub(crate) fn room(ui: &Ui) -> f32 {
    ui.spacing().scroll.allocated_width()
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

/// Which way something scrolls, as the place of that length in a vector.
pub(crate) const ACROSS: usize = 0;
pub(crate) const DOWN: usize = 1;

/// Scrolls with the wheel over `view` and with the bar, which it draws in `bar`. Returns whether the user scrolled. At the ends, the wheel
/// is left to the page.
pub(crate) fn scroll(ui: &Ui, id: Id, axis: usize, (view, bar): (Rect, Rect), extent: Extent, at: &mut f64) -> bool {
    let furthest = extent.furthest();
    *at = if at.is_finite() { at.clamp(0.0, furthest) } else { 0.0 };
    if furthest <= 0.0 {
        return false;
    }
    let before = *at;
    let over = ui.rect_contains_pointer(view.union(bar));
    if over {
        ui.input_mut(|i| {
            let by = f64::from(i.smooth_scroll_delta[axis] / extent.unit.max(f32::EPSILON));
            let to = (*at - by).clamp(0.0, furthest);
            if to != *at {
                *at = to;
                i.smooth_scroll_delta[axis] = 0.0;
            }
        });
    }

    let style = &ui.spacing().scroll;
    let (start, length) = (bar.min[axis], bar.size()[axis]);
    let handle = (length * (extent.seen / extent.all) as f32).max(style.handle_min_length).min(length);
    let track = (length - handle).max(f32::EPSILON);
    let across = 1 - axis;
    // As thick as it gets when it is used, also where it has no room of its own and covers what it scrolls.
    let mut shape = bar;
    shape.max[across] -= style.bar_outer_margin;
    shape.min[across] = shape.max[across] - style.bar_width;
    // Not for the keyboard, which scrolls in the view itself.
    let r = ui.interact(bar.union(shape), id.with(("scroll", axis)), Sense::CLICK | Sense::DRAG);
    r.widget_info(|| WidgetInfo::new(Role::ScrollBar));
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

    // Drawn like the bars of egui, by the same settings: a floating one is thin until it is used.
    let used = r.hovered() || r.dragged();
    let look = if r.dragged() { &ui.visuals().widgets.active } else { ui.style().interact(&r) };
    let color = if style.foreground_color { look.fg_stroke.color } else { look.bg_fill };
    let (thick, strong, behind) = if style.floating {
        let (over, used) = (ui.ctx().animate_bool(r.id.with("over"), over || used), ui.ctx().animate_bool(r.id, used));
        let between = |dormant: f32, active: f32, interact: f32| lerp(lerp(dormant..=active, over)..=interact, used);
        (
            lerp(style.floating_width..=style.bar_width, used),
            between(style.dormant_handle_opacity, style.active_handle_opacity, style.interact_handle_opacity),
            between(style.dormant_background_opacity, style.active_background_opacity, style.interact_background_opacity),
        )
    } else {
        (style.bar_width, 1.0, 1.0)
    };
    shape.min[across] = shape.max[across] - thick;
    ui.painter().rect_filled(shape, look.corner_radius, ui.visuals().extreme_bg_color.gamma_multiply(behind));
    shape.min[axis] = place(*at);
    shape.max[axis] = place(*at) + handle;
    ui.painter().rect_filled(shape, look.corner_radius, color.gamma_multiply(strong));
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

/// The row that the arrows, Page Up, Page Down, Home and End go to from a row, or none when none was pressed.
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
