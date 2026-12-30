//! Data as it comes: empty, enormous, or not numbers at all, with the pointer moving over it.

use super::*;

#[test]
fn no_data_stops_the_activity_bar() {
    let ctx = with(Theme::default());
    let ends = [i128::MIN, -1, 0, 1, i128::from(u64::MAX), i128::MAX];
    let amounts = [0.0, -5.0, 1.0, f64::MIN_POSITIVE, f64::MAX, f64::NAN, f64::INFINITY, f64::NEG_INFINITY];
    let spans: Vec<Span> = ends.iter().flat_map(|a| ends.map(|b| Span::new(*a, b))).collect();
    let mut time = 0.0;
    for whole in &spans {
        for count in [0, 1, 3, 5000] {
            for range in [None, Some(Span::new(0, 0)), Some(*whole), Some(Span::new(i128::MIN, 0)), Some(Span::new(1, i128::MAX))] {
                let mut range = range;
                let mut events = button(pos2(300.0, 20.0), true);
                events.push(Event::Zoom(1.5));
                for events in [events, vec![Event::PointerMoved(pos2(700.0, 20.0))], button(pos2(200.0, 20.0), false)] {
                    time += 0.1;
                    let shapes = frame(&ctx, time, events, |ui| {
                        ActivityBar::new(*whole, count, |i| amounts[i % amounts.len()]).axis(Axis::clock()).range(&mut range).show(ui);
                    });
                    for shape in shapes {
                        let place = shape.shape.visual_bounding_rect();
                        assert!(!place.any_nan() && (place.is_negative() || place.width() < 3.0 * WIDTH), "{whole:?} {count} {place:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn any_size_can_be_drawn() {
    let ctx = with(Theme::default());
    for size in [0.0, 0.3, 5.0, 61.0] {
        frame(&ctx, 0.0, vec![], |ui| {
            ui.set_max_width(size);
            ActivityBar::new(0..100, 7, |i| i).height(size).show(ui);
        });
    }
    for height in [-1.0, f32::NAN, f32::INFINITY, 1e30] {
        frame(&ctx, 0.0, vec![], |ui| _ = ActivityBar::new(0..100, 7, |i| i).height(height).show(ui));
    }
    // Inside something that scrolls sideways, the width there is has no end.
    frame(&ctx, 0.0, vec![], |ui| {
        viewr::egui::ScrollArea::both().show(ui, |ui| ActivityBar::new(0..100, 7, |i| i).show(ui));
    });
}

#[test]
fn every_style_and_palette_draws() {
    for style in Style::ALL {
        for palette in Palette::ALL {
            let ctx = with(Theme::new(style.clone(), palette));
            for i in 0..2 {
                let shapes = frame(&ctx, f64::from(i), vec![], |ui| {
                    ActivityBar::new(0..100, 7, |i| i).range(&mut Some(Span::new(20, 40))).show(ui);
                });
                assert!(!shapes.is_empty());
            }
        }
    }
}

/// How long a frame takes with a million bars. Run it with `cargo test --release -- --ignored --nocapture`.
#[test]
#[ignore = "it measures rather than checks"]
fn a_million_bars() {
    let (ctx, counts) = (with(Theme::default()), (0..1_000_000_u32).map(|i| i.wrapping_mul(2_654_435_761) >> 20).collect::<Vec<_>>());
    for count in [1_000, 1_000_000] {
        let start = std::time::Instant::now();
        for i in 0..50 {
            frame(&ctx, f64::from(i), vec![], |ui| _ = ActivityBar::new(0..1_000_000, count, |i| counts[i]).axis(Axis::clock()).show(ui));
        }
        println!("{count} bars: {:?} a frame", start.elapsed() / 50);
    }
}
