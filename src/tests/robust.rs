//! Data as it comes: empty, enormous, or not numbers at all, with the pointer moving over it.

use super::*;
use viewr::{Density, egui::style::ScrollStyle};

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
const NAMES: [&str; 8] = [
    "",
    "a\nb\u{202e}c",
    "ÿ\u{301}🦀",
    "\0\0",
    "wide wide wide wide wide wide wide wide wide wide wide wide wide wide wide wide",
    "مرحبا بالعالم 123 שלום abc",
    "\u{200f}\u{2066}\u{feff}\u{e0041}\u{301}\u{301}",
    "\t\r\n\u{2028}\u{ffff}",
];

/// What the app of every view keeps.
#[derive(Default)]
struct Kept {
    range: Option<Span>,
    event: Option<usize>,
    moment: Option<i128>,
    line: Option<usize>,
    dropped: usize,
    follow: bool,
    row: Option<usize>,
    rows: std::collections::BTreeSet<usize>,
    closed: std::collections::BTreeSet<usize>,
    bytes: Option<Span>,
    cell: Option<(usize, usize)>,
    node: Option<usize>,
    /// With what number the app rolls sizes, colours and controls of its own, if it has them.
    own: Option<u64>,
}

const VIEWS: usize = 10;

/// Gives a view sizes that no one would choose, when the app has its own.
macro_rules! odd {
    ($view:expr, $own:expr, $($size:ident)*) => {
        $view.sizes(|s| {
            if let Some(mut dice) = $own.map(Dice) {
                $(s.$size = dice.of(&[s.$size, s.$size, 0.0, 0.01, 3.0, 47.0, 900.0, 1e30, -1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY]);)*
            }
        })
    };
}

/// Draws one of the views with difficult data, in this height if there is one.
fn draw(ui: &mut Ui, view: usize, count: usize, height: Option<f32>, axis: &dyn Fn() -> Axis<'static>, kept: &mut Kept) {
    let (n, name) = (PLACES.len(), |i: usize| NAMES[i % NAMES.len()]);
    let place = |i: usize| PLACES[(i * n / count.max(1)).min(n - 1)];
    let status = |i: usize| [None, Some(viewr::Status::Warn), Some(viewr::Status::Error), Some(viewr::Status::Ok)][i % 4];
    let own = kept.own;
    let color =
        |i: usize| own.filter(|own| !own.wrapping_add(i as u64).is_multiple_of(3)).map(|_| viewr::egui::Color32::from_rgb(i as u8, 9, 200));
    let controls = |c: &mut Controls| {
        if let Some(mut dice) = own.map(|own| Dice(own + 7)) {
            for on in [&mut c.drag, &mut c.zoom, &mut c.double_click, &mut c.keyboard] {
                *on = dice.below(4) > 0;
            }
            // Keys that are none, or that do several things at once.
            for keys in [&mut c.left, &mut c.down, &mut c.page_up, &mut c.last, &mut c.zoom_in, &mut c.everything, &mut c.open] {
                *keys =
                    dice.of(&[keys.clone(), keys.clone(), vec![], vec![Key::ArrowDown, Key::ArrowDown, Key::Home, Key::Tab, Key::Escape]]);
            }
        }
    };
    let span_items = |ui: &mut Ui, key: &Span| _ = viewr::MenuItem::new(format!("{key:?}")).show(ui);
    let items = |ui: &mut Ui, key: &usize| _ = viewr::MenuItem::new(key.to_string()).show(ui);
    /// Sets the height, when there is one.
    macro_rules! sized {
        ($view:expr) => {{
            let view = $view.id(view);
            if let Some(height) = height { view.height(height) } else { view }
        }};
    }
    match view {
        0 => {
            let bar = sized!(ActivityBarWithId(ActivityBar::new(Span::new(place(0), place(count)), count, |i| AMOUNTS[i % n]))).0;
            let bar = if own.is_some() { bar.tooltip(name).menu(span_items) } else { bar };
            _ = odd!(bar, own, gap edge grab).controls(controls).axis(axis()).range(&mut kept.range).show(ui)
        }
        1 => {
            let events = Events::new(count, |i| (Span::new(place(i), PLACES[i * 5 % n]), status(i)));
            // As deep as it goes, and deeper.
            let depth = |i: usize| [0, 1, 2, 3, 70, usize::MAX][i % 6];
            let inside = Events::nested(count, |i| (Span::new(place(i), PLACES[i * 5 % n]), status(i), depth(i)));
            let second = if own.is_some() { &inside } else { &events };
            let gaps = [Span::new(i128::MIN, 0)];
            let lanes = [
                Lane::new(name(1), &events).label(name).text(name).gaps(&gaps),
                Lane::new(name(4), second).key(|i| i + count).label(name).tooltip(name),
            ];
            let links: Vec<_> = (0..20).map(|i| Link::new((i % 3, i * 3), (i % 2, i * 7))).collect();
            _ = odd!(sized!(Timeline::new(&lanes)), own, row bar lane apart moment beside names chosen arrow)
                .controls(controls)
                .axis(axis())
                .links(&links)
                .range(&mut kept.range)
                .select(&mut kept.event)
                .menu(items)
                .show(ui);
        }
        2 => {
            let extremes = Extremes::new(count / 2, |i| AMOUNTS[i % n]);
            let line = || Line::new(name(4), count, |i| (place(i), AMOUNTS[i % n]));
            let lines = [line().extremes(&extremes), line().gap(5), Line::new("", 1, |_| (0, f64::MAX))];
            let limits = AMOUNTS.map(|v| Threshold::new(v, name(1)));
            let chart = odd!(sized!(LineChart::new(&lines)), own, line dot point swatch beside between marks_apart dash dash_gap);
            let chart = if own.is_some() { chart.menu(|ui, moment| items(ui, &(*moment as usize))) } else { chart };
            _ = chart.controls(controls).axis(axis()).thresholds(&limits).range(&mut kept.range).select(&mut kept.moment).show(ui);
        }
        3 => {
            let stream = Stream::new(count, name).at(axis(), place).source(name).status(status).range(kept.range).dropped(kept.dropped);
            // Parts that are not in the text, are inside a character, or are the wrong way round.
            #[expect(clippy::reversed_empty_ranges)]
            let parts = |i: usize| vec![i % 5..i % 7, 1..2, 3..usize::MAX, usize::MAX..usize::MAX, 4..1, 0..0];
            let stream = odd!(sized!(stream), own, line_gap between side sources).color(color).controls(controls);
            let stream = if own.is_some() { stream.tooltip(name) } else { stream };
            _ = stream.select(&mut kept.line).highlight(parts).menu(items).show(ui);
        }
        4 => {
            let columns = [viewr::Column::new(name(1)), viewr::Column::new(name(4)).right()];
            // Depths that jump, and start anywhere.
            let tree = TreeTable::new(&columns, count, |i| [3, 0, 7, 1, usize::MAX, 2][i % 6]);
            let tree = odd!(sized!(tree), own, indent arrow_room arrow arrow_line);
            let tree = if count.is_multiple_of(2) { tree.select(&mut kept.row) } else { tree.select_many(&mut kept.rows) };
            _ = tree.closed(&mut kept.closed).show(ui, |row| {
                row.text(name(row.index()));
                row.cell(|ui| ui.label(name(4)));
                row.text("one more than there are columns");
                let index = row.index();
                row.menu(|ui| items(ui, &index));
            });
        }
        5 => {
            let regions: Vec<_> = PLACES.windows(2).map(|p| Region::new(Span::new(p[0], p[1]), name(1))).collect();
            let hex = HexView::new(count as u64, |i| (i % 3 > 0).then_some(i as u8)).start(u64::MAX - count as u64 / 2);
            let hex = odd!(sized!(hex), own, row_gap side between group_gap underline).byte_color(|i| color(i as usize)).controls(controls);
            let hex = if own.is_some() { hex.tooltip(|i| name(i as usize)).menu(span_items) } else { hex };
            _ = hex.regions(&regions).select(&mut kept.bytes).show(ui);
        }
        7 => {
            let ends = |i: usize| [(0, 1), (3, 0), (2, 2), (7, 1), (usize::MAX, 0), (i % 9, i % 4)][i % 6];
            let sequence = Sequence::new(&NAMES[..count % (NAMES.len() + 1)], count, ends).label(name).at(axis(), place).status(status);
            let sequence = odd!(sized!(sequence), own, participant row_gap side between line arrow status).color(color).controls(controls);
            let sequence = if own.is_some() { sequence.tooltip(name) } else { sequence };
            let sequence = if own.is_some() { sequence.follow(&mut kept.follow) } else { sequence };
            _ = sequence.dropped(kept.dropped).range(kept.range).select(&mut kept.line).menu(items).show(ui);
        }
        8 => {
            // Places that do not fit together, and some that are as far away as can be.
            let lines =
                |i: usize| [(Some(i), Some(i)), (Some(i), None), (None, Some(usize::MAX)), (None, None), (Some(0), Some(i * 7))][i % 5];
            let diff = odd!(sized!(Diff::new(count, lines).texts(name, |line| name(line / 2))), own, line_gap between side);
            let diff = diff.names(name(1), name(4)).controls(controls).highlight(|i| (vec![i % 3..2, 0..99], vec![1..usize::MAX, i..3]));
            let diff = if own.is_some() { diff.tooltip(name) } else { diff };
            _ = diff.select(&mut kept.line).menu(items).show(ui);
        }
        6 => {
            let side = count.min(300);
            let matrix = Matrix::new(side, side, |row, column| AMOUNTS[(row + column) % n]).rows(name).columns(name);
            let matrix = odd!(sized!(matrix), own, narrowest widest cell_height gap beside names turned scale_width scale_height chosen);
            let matrix = matrix.color(|v| color(v as usize)).controls(controls);
            let matrix = if own.is_some() { matrix.tooltip(|row, _| name(row)).menu(|ui, cell| items(ui, &cell.0)) } else { matrix };
            _ = matrix.select(&mut kept.cell).show(ui);
        }
        _ => {
            let nodes = count.min(60);
            let graph = Graph::new(nodes, name).links(count.min(100), |i| (i % 7, i * 3)).kinds(&NAMES, |i| i * 5).status(status);
            let graph = odd!(sized!(graph), own, node status name_width name_gap edges arrow line chosen).controls(controls);
            let graph = graph.color(color).link_color(color);
            let graph = if own.is_some() { graph.tooltip(name).link_tooltip(name) } else { graph };
            _ = graph.link_text(name).link_status(status).select(&mut kept.node).menu(items).show(ui);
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
        out.extend(secondary(at));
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

/// Nothing is much wider than the window, unless the app wants it to be.
const FURTHEST: f32 = 10.0 * WIDTH;
const FURTHEST_OWN: f32 = 1000.0 * WIDTH;

fn check(shapes: &[ClippedShape], most: f32, what: &str) {
    // Text without a character has no size at all.
    let empty = |s: &&ClippedShape| matches!(&s.shape, Shape::Text(t) if t.galley.text().is_empty());
    for shape in shapes.iter().filter(|s| !empty(s)) {
        let place = shape.shape.visual_bounding_rect();
        assert!(!place.any_nan() && (place.is_negative() || place.width() < most), "{what}: {place:?} {:?}", shape.shape);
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
                check(&shapes, FURTHEST, &format!("view {view} with {count}, step {i}"));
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
            follow: true,
            dropped: 7,
            row: Some(far),
            rows: [far, 1].into(),
            closed: [far, 0, 2].into(),
            bytes: Some(Span::new(i128::MIN, i128::MAX)),
            cell: Some((far, far)),
            node: Some(far),
            own: None,
        };
        for (i, count) in [100, 100, 0, 3].into_iter().enumerate() {
            check(&frame(&ctx, i as f64, vec![], |ui| draw(ui, view, count, None, &Axis::clock, &mut kept)), FURTHEST, "far away");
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

#[test]
fn every_view_takes_less_room_in_a_compact_theme() {
    for view in 0..VIEWS {
        let height = |density| {
            let ctx = with(Theme::default().density(density));
            let mut height = 0.0;
            for time in 0..2 {
                frame(&ctx, f64::from(time), vec![], |ui| {
                    // Where the height has no end, a view takes what it needs.
                    viewr::egui::ScrollArea::vertical().show(ui, |ui| {
                        let top = ui.cursor().top();
                        draw(ui, view, 9, None, &Axis::elapsed, &mut Kept::default());
                        height = ui.cursor().top() - top;
                    });
                });
            }
            height
        };
        let (comfortable, compact) = (height(Density::Comfortable), height(Density::Compact));
        assert!(compact < comfortable - 5.0, "view {view}: {compact} {comfortable}");
    }
}

#[test]
fn what_a_view_draws_does_not_rename_what_comes_after_it() {
    for view in 0..VIEWS {
        let ctx = with(Theme::default());
        // In view, and scrolled out of it, where most of it is not drawn.
        let after = [0.0, -5000.0].map(|top| {
            let mut after = None;
            frame(&ctx, 0.0, vec![], |ui| {
                let place = Rect::from_min_size(pos2(0.0, top), vec2(WIDTH, HEIGHT));
                let mut ui = ui.new_child(viewr::egui::UiBuilder::new().scope_id(viewr::egui::Id::unique("page")).max_rect(place));
                draw(&mut ui, view, 50, Some(100.0), &Axis::clock, &mut Kept::default());
                after = Some(ui.next_auto_id());
            });
            after
        });
        assert_eq!(after[0], after[1], "view {view}");
    }
}

#[test]
fn scroll_bars_follow_the_settings_of_the_theme() {
    let ctx = with(Theme::default());
    let bar = |width: f32| {
        ctx.all_styles_mut(|style| {
            style.spacing.scroll = viewr::egui::style::ScrollStyle { bar_width: width, ..viewr::egui::style::ScrollStyle::solid() };
        });
        let shapes = frame(&ctx, f64::from(width), vec![], |ui| _ = HexView::new(100_000, |i| i as u8).height(200.0).show(ui));
        any_rect(&shapes, |r| r.rect.width() == width && r.rect.height() == 200.0)
    };
    assert!(bar(7.0) && bar(19.0));
}

/// Numbers that look random, and are the same in every run.
struct Dice(u64);

impl Dice {
    /// A number below this one.
    fn below(&mut self, end: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % end
    }
    fn of<T: Clone>(&mut self, these: &[T]) -> T {
        these[self.below(these.len())].clone()
    }
    fn place(&mut self) -> Pos2 {
        pos2(self.below(1040) as f32 - 20.0, self.below(440) as f32 - 20.0)
    }

    /// What a hasty user does in a frame.
    fn events(&mut self, at: &mut Pos2) -> Vec<Event> {
        const KEYS: [Key; 15] = [
            Key::ArrowDown,
            Key::ArrowUp,
            Key::ArrowLeft,
            Key::ArrowRight,
            Key::PageDown,
            Key::PageUp,
            Key::Home,
            Key::End,
            Key::Plus,
            Key::Equals,
            Key::Minus,
            Key::Enter,
            Key::Tab,
            Key::Escape,
            Key::A,
        ];
        let modifiers = self.of(&[Modifiers::NONE, Modifiers::NONE, Modifiers::SHIFT, Modifiers::COMMAND, Modifiers::ALT]);
        let mut out = vec![Event::ModifiersChanged(modifiers)];
        for _ in 0..self.below(4) {
            match self.below(12) {
                0..=2 => {
                    *at = self.place();
                    out.push(Event::PointerMoved(*at));
                }
                3 => {
                    *at += vec2(self.below(9) as f32 - 4.0, self.below(9) as f32 - 4.0);
                    out.push(Event::PointerMoved(*at));
                }
                4..=6 => {
                    let button =
                        self.of(&[PointerButton::Primary, PointerButton::Primary, PointerButton::Secondary, PointerButton::Middle]);
                    out.push(Event::PointerButton { pos: *at, button, pressed: self.below(2) == 0, modifiers });
                }
                7 => out.extend(wheel(self.of(&[-1e9, -300.0, -7.0, 0.3, 40.0, 1e9]))),
                8 => out.push(Event::Zoom(self.of(&[0.0, 0.01, 0.8, 1.3, 50.0, f32::INFINITY]))),
                9 => out.push(self.of(&[Event::Copy, Event::PointerGone, Event::WindowFocused(false), Event::WindowFocused(true)])),
                _ => out.extend(key(self.of(&KEYS), modifiers)),
            }
        }
        out
    }
}

/// Draws a view over and over while the user, the app and the theme do anything at any time.
fn shake(view: usize, seed: u64, frames: usize) {
    let (mut dice, ctx, mut kept, mut at) = (Dice(seed * 2_654_435_761 + 1), with(Theme::default()), Kept::default(), Pos2::ZERO);
    let (mut count, mut height, mut width, mut enabled) = (100, None, None, true);
    let mut bars = ScrollStyle::floating();
    let ends = [i128::MIN, i128::MIN + 1, -1, 0, 1, 1 << 64, i128::MAX - 1, i128::MAX];
    let sizes = [None, None, Some(0.0), Some(3.0), Some(80.0), Some(333.3), Some(f32::NAN), Some(-4.0)];
    for step in 0..frames {
        match dice.below(40) {
            0 => {
                let theme =
                    Theme::new(dice.of(&Style::ALL), dice.of(&Palette::ALL)).density(dice.of(&[Density::Comfortable, Density::Compact]));
                install(&ctx, theme.text_size(dice.of(&[1.0, 9.0, 14.0, 40.0])));
            }
            1 | 2 => count = dice.of(&[0, 1, 2, 7, 60, 61, 1000]),
            3 => height = dice.of(&sizes),
            4 => width = dice.of(&sizes[..6]),
            5 => kept.range = (dice.below(2) == 0).then(|| Span::new(dice.of(&ends), dice.of(&ends))),
            6 => {
                let one = dice.of(&[None, Some(0), Some(3), Some(59), Some(usize::MAX)]);
                (kept.event, kept.line, kept.row, kept.node, kept.cell) = (one, one, one, one, one.map(|i| (i, i)));
                (kept.moment, kept.bytes) = (one.map(|i| i as i128), Some(Span::new(dice.of(&ends), dice.of(&ends))));
                kept.rows.extend(one);
            }
            7 => _ = kept.closed.insert(dice.below(70)),
            8 => kept.closed.clear(),
            9 => (kept.dropped, kept.follow) = (dice.of(&[0, 1, 60, 1 << 40]), dice.below(2) == 0),
            10 => enabled = dice.below(4) > 0,
            11 => bars = dice.of(&[ScrollStyle::floating(), ScrollStyle::thin(), ScrollStyle::solid()]),
            12 => kept.own = (dice.below(3) > 0).then(|| dice.below(1 << 40) as u64 + 1),
            _ => {}
        }
        let (axis, events) = (dice.of(&[Axis::clock as fn() -> Axis<'static>, Axis::elapsed, Axis::addresses]), dice.events(&mut at));
        let what = format!("view {view}, seed {seed}, step {step}: own {:?} {count} {height:?} {width:?} {events:?}", kept.own);
        let run = || {
            let shapes = frame(&ctx, step as f64 * 0.04, events, |ui| {
                if let Some(width) = width {
                    ui.set_max_width(width);
                }
                if !enabled {
                    ui.disable();
                }
                ui.spacing_mut().scroll = bars;
                draw(ui, view, count, height, &axis, &mut kept);
            });
            check(&shapes, if kept.own.is_some() { FURTHEST_OWN } else { FURTHEST }, &what);
            // egui writes over what has the id of something else.
            assert!(!texts(&shapes).iter().any(|text| text.contains("use of") && text.contains("ID")), "{what}");
            ctx.tessellate(shapes, 1.0);
        };
        if let Err(why) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)) {
            eprintln!("{what}");
            std::panic::resume_unwind(why);
        }
    }
}

#[test]
fn nothing_that_happens_at_random_upsets_a_view() {
    (0..VIEWS).for_each(|view| shake(view, 1, 1500));
}

/// The same for longer. Run it with `cargo test -- --ignored at_length`.
#[test]
#[ignore = "it takes minutes"]
fn nothing_that_happens_at_random_upsets_a_view_at_length() {
    std::thread::scope(|scope| {
        for view in 0..VIEWS {
            scope.spawn(move || (2..12).for_each(|seed| shake(view, seed, 10_000)));
        }
    });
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
