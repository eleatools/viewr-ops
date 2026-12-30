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

/// Places and amounts at the ends of what there can be, and some in order between them.
const PLACES: [i128; 9] = [i128::MIN, i128::MIN + 1, -1, 0, 0, 1, u64::MAX as i128, i128::MAX - 1, i128::MAX];
const AMOUNTS: [f64; 9] = [0.0, -5.0, 1.0, f64::MIN_POSITIVE, f64::MAX, f64::NAN, f64::INFINITY, f64::NEG_INFINITY, f64::MIN];
/// What someone could write to upset a view.
const NAMES: [&str; 5] =
    ["", "a\nb\u{202e}c", "ÿ\u{301}🦀", "\0\0", "wide wide wide wide wide wide wide wide wide wide wide wide wide wide wide wide"];

/// What the app of every view keeps.
#[derive(Default)]
struct Kept {
    range: Option<Span>,
    event: Option<usize>,
    moment: Option<i128>,
    line: Option<usize>,
    row: Option<usize>,
    closed: std::collections::BTreeSet<usize>,
    bytes: Option<Span>,
    cell: Option<(usize, usize)>,
    node: Option<usize>,
}

const VIEWS: usize = 8;

/// Draws one of the views with difficult data, in this height if there is one.
fn draw(ui: &mut Ui, view: usize, count: usize, height: Option<f32>, axis: &dyn Fn() -> Axis<'static>, kept: &mut Kept) {
    let (n, name) = (PLACES.len(), |i: usize| NAMES[i % NAMES.len()]);
    let place = |i: usize| PLACES[(i * n / count.max(1)).min(n - 1)];
    let status = |i: usize| [None, Some(viewr::Status::Warn), Some(viewr::Status::Error), Some(viewr::Status::Ok)][i % 4];
    /// Sets the height, when there is one.
    macro_rules! sized {
        ($view:expr) => {{
            let view = $view.id(view);
            if let Some(height) = height { view.height(height) } else { view }
        }};
    }
    match view {
        0 => {
            _ = sized!(ActivityBarWithId(ActivityBar::new(Span::new(place(0), place(count)), count, |i| AMOUNTS[i % n])))
                .0
                .axis(axis())
                .range(&mut kept.range)
                .show(ui)
        }
        1 => {
            let events = Events::new(count, |i| (Span::new(place(i), PLACES[i * 5 % n]), status(i)));
            let gaps = [Span::new(i128::MIN, 0)];
            let lanes = [
                Lane::new(name(1), &events).label(name).text(name).gaps(&gaps),
                Lane::new(name(4), &events).key(|i| i + count).label(name),
            ];
            let links: Vec<_> = (0..20).map(|i| Link::new((i % 3, i * 3), (i % 2, i * 7))).collect();
            _ = sized!(Timeline::new(&lanes)).axis(axis()).links(&links).range(&mut kept.range).select(&mut kept.event).show(ui);
        }
        2 => {
            let extremes = Extremes::new(count / 2, |i| AMOUNTS[i % n]);
            let line = || Line::new(name(4), count, |i| (place(i), AMOUNTS[i % n]));
            let lines = [line().extremes(&extremes), line().gap(5), Line::new("", 1, |_| (0, f64::MAX))];
            let limits = AMOUNTS.map(|v| Threshold::new(v, name(1)));
            _ = sized!(LineChart::new(&lines)).axis(axis()).thresholds(&limits).range(&mut kept.range).select(&mut kept.moment).show(ui);
        }
        3 => {
            let stream = Stream::new(count, name).at(axis(), place).source(name).status(status).range(kept.range);
            _ = sized!(stream).select(&mut kept.line).show(ui);
        }
        4 => {
            let columns = [viewr::Column::new(name(1)), viewr::Column::new(name(4)).right()];
            // Depths that jump, and start anywhere.
            let tree = TreeTable::new(&columns, count, |i| [3, 0, 7, 1, usize::MAX, 2][i % 6]);
            _ = sized!(tree).select(&mut kept.row).closed(&mut kept.closed).show(ui, |row| {
                row.text(name(row.index()));
                row.cell(|ui| ui.label(name(4)));
                row.text("one more than there are columns");
            });
        }
        5 => {
            let regions: Vec<_> = PLACES.windows(2).map(|p| Region::new(Span::new(p[0], p[1]), name(1))).collect();
            let hex = HexView::new(count as u64, |i| (i % 3 > 0).then_some(i as u8)).start(u64::MAX - count as u64 / 2);
            _ = sized!(hex).regions(&regions).select(&mut kept.bytes).show(ui);
        }
        6 => {
            let side = count.min(300);
            let matrix = Matrix::new(side, side, |row, column| AMOUNTS[(row + column) % n]).rows(name).columns(name);
            _ = sized!(matrix).select(&mut kept.cell).show(ui);
        }
        _ => {
            let nodes = count.min(60);
            let graph = Graph::new(nodes, name).links(count.min(100), |i| (i % 7, i * 3)).kinds(&NAMES, |i| i * 5).status(status);
            _ = sized!(graph).link_text(name).link_status(status).select(&mut kept.node).show(ui);
        }
    }
}

/// The activity bar keeps nothing, and so has no name to keep it under.
struct ActivityBarWithId<'a>(ActivityBar<'a>);

impl ActivityBarWithId<'_> {
    fn id(self, _: usize) -> Self {
        self
    }
    fn height(self, height: f32) -> Self {
        Self(self.0.height(height))
    }
}

/// Everything a user can do, in one place after another.
fn input() -> Vec<Vec<Event>> {
    let mut out = vec![vec![]];
    for at in [pos2(300.0, 60.0), pos2(5.0, 5.0), pos2(995.0, 90.0), pos2(500.0, 200.0)] {
        out.extend([vec![Event::PointerMoved(at)], button(at, true), button(at, false), button(at, true), button(at, false)]);
        out.extend([button(at, true), vec![Event::PointerMoved(at + vec2(90.0, 400.0))], button(at + vec2(90.0, 400.0), false)]);
        out.extend([vec![Event::PointerMoved(at)], vec![Event::Zoom(3.0)], vec![Event::Zoom(0.1)], vec![Event::Copy]]);
        for by in [1e9, -1e9] {
            out.push(vec![Event::MouseWheel {
                unit: viewr::egui::MouseWheelUnit::Point,
                delta: vec2(by, by),
                phase: viewr::egui::TouchPhase::Move,
                source: viewr::egui::MouseWheelSource::Unknown,
                modifiers: Modifiers::NONE,
            }]);
        }
        for pressed in
            [Key::ArrowDown, Key::ArrowUp, Key::ArrowLeft, Key::ArrowRight, Key::PageDown, Key::End, Key::Home, Key::Plus, Key::Enter]
        {
            out.extend([key(pressed, Modifiers::NONE), key(pressed, Modifiers::SHIFT)]);
        }
    }
    out
}

fn check(shapes: &[ClippedShape], what: &str) {
    // Text without a character has no size at all.
    let empty = |s: &&ClippedShape| matches!(&s.shape, Shape::Text(t) if t.galley.text().is_empty());
    for shape in shapes.iter().filter(|s| !empty(s)) {
        let place = shape.shape.visual_bounding_rect();
        assert!(!place.any_nan() && (place.is_negative() || place.width() < 10.0 * WIDTH), "{what}: {place:?} {:?}", shape.shape);
    }
}

#[test]
fn no_data_and_no_input_upsets_a_view() {
    for view in 0..VIEWS {
        for count in [0, 1, 9, 2000] {
            let ctx = with(Theme::default());
            let mut kept = Kept::default();
            for (i, events) in input().into_iter().enumerate() {
                let axes: [fn() -> Axis<'static>; 3] = [Axis::clock, Axis::elapsed, Axis::addresses];
                let shapes = frame(&ctx, i as f64 * 0.09, events, |ui| draw(ui, view, count, None, &axes[i % 3], &mut kept));
                check(&shapes, &format!("view {view} with {count}, step {i}"));
            }
        }
    }
}

#[test]
fn what_is_chosen_need_not_be_there() {
    for view in 0..VIEWS {
        let ctx = with(Theme::default());
        let far = usize::MAX;
        let mut kept = Kept {
            range: Some(Span::new(i128::MIN, i128::MIN + 1)),
            event: Some(far),
            moment: Some(i128::MAX),
            line: Some(far),
            row: Some(far),
            closed: [far, 0, 2].into(),
            bytes: Some(Span::new(i128::MIN, i128::MAX)),
            cell: Some((far, far)),
            node: Some(far),
        };
        for (i, count) in [100, 100, 0, 3].into_iter().enumerate() {
            check(&frame(&ctx, i as f64, vec![], |ui| draw(ui, view, count, None, &Axis::clock, &mut kept)), "far away");
        }
    }
}

#[test]
fn any_size_can_be_drawn() {
    for view in 0..VIEWS {
        let ctx = with(Theme::default());
        let mut time = 0.0;
        let mut draw = |width: Option<f32>, height: Option<f32>| {
            for _ in 0..2 {
                time += 1.0;
                frame(&ctx, time, vec![], |ui| {
                    if let Some(width) = width {
                        ui.set_max_width(width);
                    }
                    draw(ui, view, 50, height, &Axis::clock, &mut Kept::default());
                });
            }
        };
        for size in [0.0, 0.3, 5.0, 61.0] {
            draw(Some(size), Some(size));
        }
        for height in [-1.0, f32::NAN, f32::INFINITY, 1e30] {
            draw(None, Some(height));
        }
        // Inside something that scrolls both ways, the room there is has no end.
        for i in 0..2 {
            let within = |ui: &mut Ui| self::draw(ui, view, 50, None, &Axis::clock, &mut Kept::default());
            frame(&ctx, 100.0 + f64::from(i), vec![], |ui| {
                viewr::egui::ScrollArea::both().show(ui, within);
            });
        }
    }
}

#[test]
fn every_style_and_palette_draws() {
    for style in Style::ALL {
        for palette in Palette::ALL {
            let ctx = with(Theme::new(style.clone(), palette));
            for view in 0..VIEWS {
                let mut kept =
                    Kept { event: Some(3), line: Some(3), row: Some(3), cell: Some((3, 3)), node: Some(3), ..Default::default() };
                let shapes = frame(&ctx, view as f64, vec![], |ui| draw(ui, view, 20, None, &Axis::clock, &mut kept));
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
