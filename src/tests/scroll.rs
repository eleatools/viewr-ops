//! The scroll bars of the views.

use super::*;
use viewr::egui::style::ScrollStyle;

const HIGH: f32 = 200.0;

/// Draws a view that scrolls, with bars like these, over the whole width. Returns all its text, which tells how far down it is.
fn draw(ctx: &Context, time: f64, view: usize, style: ScrollStyle, events: Vec<Event>) -> Vec<String> {
    let lanes: Vec<_> = (0..100).map(|i| (format!("item {i}"), Events::default())).collect();
    let lanes: Vec<Lane<'_>> = lanes.iter().map(|(name, events)| Lane::new(name, events)).collect();
    let mut follow = false;
    let shapes = frame(ctx, time, events, |ui| {
        ui.spacing_mut().scroll = style;
        match view {
            0 => _ = Stream::new(1000, |i| format!("item {i}")).follow(&mut follow).height(HIGH).show(ui),
            1 => _ = HexView::new(16_000, |_| 0).per_row(16).height(HIGH).show(ui),
            3 => _ = Sequence::new(&["a", "b"], 1000, |_| (0, 1)).label(|i| format!("item {i}")).height(HIGH).show(ui),
            4 => _ = Diff::new(1000, |i| (Some(i), Some(i))).height(HIGH).show(ui),
            2 => _ = Timeline::new(&lanes).whole(0..100).height(HIGH).show(ui),
            _ => _ = Matrix::new(1000, 40, |_, _| 1).between(0.0, 1.0).rows(|i| format!("item {i}")).height(HIGH).show(ui),
        }
    });
    texts(&shapes)
}

const VIEWS: usize = 6;

/// Every way in which egui can have its bars.
fn looks() -> [ScrollStyle; 4] {
    [
        ScrollStyle { floating_allocated_width: 11.0, ..ScrollStyle::floating() },
        ScrollStyle::floating(),
        ScrollStyle::thin(),
        ScrollStyle::solid(),
    ]
}

#[test]
fn a_bar_can_be_dragged_in_every_style_of_egui() {
    for (look, style) in looks().into_iter().enumerate() {
        for view in 0..VIEWS {
            let ctx = with(Theme::default());
            let mut time = 0.0;
            let mut step = |events| {
                time += 0.1;
                draw(&ctx, time, view, style, events)
            };
            step(vec![]);
            let first = step(vec![]);
            // In the middle of the bar, near the top, where its handle is. In a `Sequence`, the names are above it.
            let (x, top) = (WIDTH - style.bar_outer_margin - style.bar_width / 2.0, if view == 3 { 36.0 } else { 6.0 });
            step(vec![Event::PointerMoved(pos2(x, top))]);
            step(button(pos2(x, top), true));
            step(vec![Event::PointerMoved(pos2(x, 90.0))]);
            let moved = step(vec![]);
            assert_ne!(first, moved, "view {view}, style {look}: it moves");
            step(vec![Event::PointerMoved(pos2(x, -500.0))]);
            assert_eq!(first, step(vec![]), "view {view}, style {look}: and back, also from outside");
            step(button(pos2(x, -500.0), false));
            step(vec![Event::PointerMoved(pos2(x, 90.0))]);
            assert_eq!(first, step(vec![]), "view {view}, style {look}: until it is let go");
        }
    }
}

#[test]
fn a_bar_to_the_side_can_be_dragged_in_every_style_of_egui() {
    for (look, style) in looks().into_iter().enumerate() {
        let (ctx, mut time) = (with(Theme::default()), 0.0);
        // The first column that is drawn, and where the bar is.
        let mut step = |events| {
            time += 0.1;
            let (first, mut below) = (std::cell::Cell::new(usize::MAX), 0.0);
            let amount = |_: usize, column: usize| {
                first.set(first.get().min(column));
                1
            };
            let shapes = frame(&ctx, time, events, |ui| {
                ui.spacing_mut().scroll = style;
                _ = Matrix::new(3, 1000, amount).between(0.0, 1.0).show(ui);
            });
            shapes.iter().for_each(|s| {
                if let Shape::Mesh(m) = &s.shape
                    && below == 0.0
                {
                    below = m.calc_bounds().bottom() + 1.0
                }
            });
            (first.get(), below)
        };
        step(vec![]);
        let y = step(vec![]).1 + style.allocated_width() - style.bar_outer_margin - style.bar_width / 2.0;
        step(vec![Event::PointerMoved(pos2(6.0, y))]);
        step(button(pos2(6.0, y), true));
        step(vec![Event::PointerMoved(pos2(500.0, y))]);
        let column = step(vec![]).0;
        assert!((400..600).contains(&column), "style {look}: {column} {y}");
    }
}

#[test]
fn the_keyboard_does_not_stop_at_a_bar() {
    for view in 0..VIEWS {
        let (ctx, mut stops) = (with(Theme::default()), std::collections::BTreeSet::new());
        draw(&ctx, 0.0, view, ScrollStyle::solid(), vec![]);
        for i in 1..12 {
            draw(&ctx, f64::from(i), view, ScrollStyle::solid(), key(Key::Tab, Modifiers::NONE));
            stops.extend(ctx.memory(|m| m.focused()).map(|id| format!("{id:?}")));
        }
        // The view itself, and in a `Stream` the button to its end.
        assert_eq!(stops.len(), if view == 0 { 2 } else { 1 }, "view {view}");
    }
}

#[test]
fn both_bars_of_a_matrix_work_when_it_is_narrower_than_a_bar() {
    let ctx = with(Theme::default());
    for time in 0..3 {
        let shapes = frame(&ctx, f64::from(time), vec![], |ui| {
            ui.set_max_width(1.0);
            _ = Matrix::new(100, 100, |_, _| 1).height(HIGH).show(ui);
        });
        // egui writes over the view when two things in it have the same id.
        assert!(!texts(&shapes).iter().any(|text| text.contains("ID")), "{:?}", texts(&shapes));
    }
}
