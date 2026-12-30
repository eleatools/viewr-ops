use super::*;

/// A hundred bars over a thousand positions, on a strip a thousand points wide: a point for each.
const WHOLE: std::ops::Range<i32> = 0..1000;

/// An app with one strip.
struct App {
    ctx: Context,
    time: f64,
    whole: Span,
    range: Option<Span>,
    changed: bool,
}

impl App {
    fn new(range: Option<Span>) -> Self {
        let mut app = Self { ctx: with(Theme::default()), time: 0.0, whole: WHOLE.into(), range, changed: false };
        app.frame(vec![]);
        app.frame(vec![]);
        app
    }
    fn frame(&mut self, events: Vec<Event>) -> Vec<ClippedShape> {
        // Long enough for two clicks not to be a double one.
        self.time += 1.0;
        self.at(self.time, events)
    }
    fn at(&mut self, time: f64, events: Vec<Event>) -> Vec<ClippedShape> {
        let Self { whole, range, changed, .. } = self;
        *changed = false;
        frame(&self.ctx, time, events, |ui| *changed |= ActivityBar::new(*whole, 100, |i| i).range(range).show(ui).changed())
    }
    fn drag(&mut self, from: f32, to: f32) {
        let at = |x| pos2(x, 20.0);
        self.frame(vec![Event::PointerMoved(at(from))]);
        self.frame(button(at(from), true));
        self.frame(vec![Event::PointerMoved(at((from + to) / 2.0))]);
        let told = self.changed;
        self.frame(vec![Event::PointerMoved(at(to))]);
        assert!(told || self.changed, "told while dragging");
        self.frame(button(at(to), false));
    }
    fn click(&mut self, x: f32) {
        self.frame(vec![Event::PointerMoved(pos2(x, 20.0))]);
        self.frame(button(pos2(x, 20.0), true));
        self.at(self.time + 0.05, button(pos2(x, 20.0), false));
    }
}

fn near(range: Option<Span>, from: i128, to: i128) -> bool {
    range.is_some_and(|r| (r.start() - from).abs() <= 1 && (r.end() - to).abs() <= 1)
}

#[test]
fn dragging_chooses_a_range_either_way() {
    for (from, to) in [(200.0, 600.0), (600.0, 200.0)] {
        let mut app = App::new(None);
        app.drag(from, to);
        assert!(near(app.range, 200, 600), "{:?}", app.range);
        app.frame(vec![]);
        assert!(!app.changed, "told once");
    }
    let mut app = App::new(None);
    app.drag(900.0, 5000.0);
    assert!(near(app.range, 900, 1000), "held at the end: {:?}", app.range);
}

#[test]
fn the_range_and_its_ends_can_be_dragged() {
    let mut app = App::new(Some(Span::new(200, 400)));
    app.drag(300.0, 500.0);
    assert!(near(app.range, 400, 600), "moved: {:?}", app.range);
    app.drag(601.0, 800.0);
    assert!(near(app.range, 400, 800), "the end: {:?}", app.range);
    app.drag(399.0, 900.0);
    assert!(near(app.range, 800, 900), "the start, past the end: {:?}", app.range);
    app.drag(850.0, 3000.0);
    assert!(near(app.range, 900, 1000), "held inside: {:?}", app.range);
}

#[test]
fn a_range_of_everything_does_not_keep_one_from_being_chosen() {
    let mut app = App::new(Some(Span::new(-500, 5000)));
    app.drag(100.0, 300.0);
    assert!(near(app.range, 100, 300), "{:?}", app.range);
}

#[test]
fn a_click_brings_the_range_and_two_show_everything() {
    let mut app = App::new(Some(Span::new(200, 400)));
    app.click(700.0);
    assert!(app.changed && near(app.range, 600, 800), "{:?}", app.range);
    app.click(650.0);
    assert!(!app.changed, "a click inside it changes nothing");
    let at = pos2(500.0, 20.0);
    for (after, pressed) in [(1.0, true), (1.05, false), (1.1, true), (1.15, false)] {
        app.at(app.time + after, button(at, pressed));
    }
    assert_eq!((app.changed, app.range), (true, None));
}

#[test]
fn ctrl_and_the_wheel_zoom_at_the_pointer_and_the_wheel_alone_does_not() {
    let mut app = App::new(None);
    app.frame(vec![Event::PointerMoved(pos2(250.0, 20.0))]);
    app.frame(vec![Event::Zoom(2.0)]);
    assert!(app.changed && near(app.range, 125, 625), "{:?}", app.range);
    let wheel = Event::MouseWheel {
        unit: viewr::egui::MouseWheelUnit::Point,
        delta: vec2(0.0, 100.0),
        phase: viewr::egui::TouchPhase::Move,
        source: viewr::egui::MouseWheelSource::Unknown,
        modifiers: Modifiers::NONE,
    };
    app.frame(vec![wheel]);
    assert!(!app.changed);
    app.frame(vec![Event::PointerMoved(pos2(250.0, 390.0))]);
    app.frame(vec![Event::Zoom(2.0)]);
    assert!(!app.changed, "elsewhere, it is for something else");
}

#[test]
fn the_keyboard_moves_and_zooms_on_every_layout() {
    // Plus is Shift and = on AZERTY and QWERTY, a key of its own on QWERTZ and the number pad, and = is that key without Shift.
    for (zoom, held) in [(Key::Plus, Modifiers::SHIFT), (Key::Plus, Modifiers::NONE), (Key::Equals, Modifiers::NONE)] {
        let mut app = App::new(Some(Span::new(200, 400)));
        app.frame(key(Key::Tab, Modifiers::NONE));
        app.frame(vec![]);
        app.frame(key(Key::ArrowRight, Modifiers::NONE));
        assert!(app.changed && near(app.range, 220, 420), "{:?}", app.range);
        app.frame(key(Key::ArrowLeft, Modifiers::NONE));
        assert!(near(app.range, 200, 400), "{:?}", app.range);
        app.frame(key(zoom, held));
        assert!(near(app.range, 233, 367), "{:?}", app.range);
        app.frame(key(Key::Minus, Modifiers::NONE));
        assert!(near(app.range, 200, 400), "{:?}", app.range);
        app.frame(key(Key::Home, Modifiers::NONE));
        assert_eq!((app.changed, app.range), (true, None));
    }
}

#[test]
fn an_app_follows_live_data_until_the_user_takes_over() {
    let (mut app, mut live) = (App::new(None), true);
    let mut now = 1000;
    let mut turn = |app: &mut App, live: &mut bool, events: Vec<Event>| {
        now += 5;
        app.whole = Span::new(now - 1000, now);
        if *live {
            app.range = Some(Span::new(now - 300, now));
        }
        app.frame(events);
        if app.changed {
            *live = false;
        }
        now
    };
    for _ in 0..3 {
        let now = turn(&mut app, &mut live, vec![]);
        assert!(live && app.range == Some(Span::new(now - 300, now)), "what the app sets is not a change");
    }
    // Taken by its middle and dragged back, while the data goes on.
    turn(&mut app, &mut live, vec![Event::PointerMoved(pos2(850.0, 20.0))]);
    turn(&mut app, &mut live, button(pos2(850.0, 20.0), true));
    assert!(live, "a press alone changes nothing");
    turn(&mut app, &mut live, vec![Event::PointerMoved(pos2(550.0, 20.0))]);
    assert!(!live);
    turn(&mut app, &mut live, button(pos2(550.0, 20.0), false));
    let chosen = app.range;
    turn(&mut app, &mut live, vec![]);
    assert_eq!(app.range, chosen, "it stays where the user put it");
}

#[test]
fn a_range_being_chosen_starts_where_it_was_pressed_while_data_moves_on() {
    let mut app = App::new(None);
    app.frame(vec![Event::PointerMoved(pos2(500.0, 20.0))]);
    app.frame(button(pos2(500.0, 20.0), true));
    app.frame(vec![Event::PointerMoved(pos2(600.0, 20.0))]);
    app.whole = Span::new(100, 1100);
    app.frame(vec![Event::PointerMoved(pos2(700.0, 20.0))]);
    assert!(near(app.range, 500, 800), "{:?}", app.range);
}

#[test]
fn without_a_range_it_only_shows() {
    let ctx = with(Theme::default());
    let at = pos2(500.0, 20.0);
    let mut seen: Option<Response> = None;
    for (i, events) in [vec![], button(at, true), button(at, false)].into_iter().enumerate() {
        frame(&ctx, i as f64, events, |ui| seen = Some(ActivityBar::new(WHOLE, 100, |i| i).show(ui)));
        let r = seen.as_ref().unwrap();
        assert!(!r.changed() && !r.clicked() && !r.sense.interactive());
    }
}

#[test]
fn a_short_burst_among_many_bars_is_drawn() {
    // A hundred thousand bars on a thousand pixels, one of which stands out.
    let ctx = with(Theme::default());
    let top = |burst: usize| {
        let shapes = frame(&ctx, 0.0, vec![], |ui| {
            ActivityBar::new(WHOLE, 100_000, |i| if i == burst { 1000 } else { 1 }).show(ui);
        });
        let mut heights = shapes.iter().filter_map(|s| match &s.shape {
            Shape::Mesh(m) => Some(m.vertices.iter().map(|v| v.pos).min_by(|a, b| a.y.total_cmp(&b.y))?),
            _ => None,
        });
        heights.next_back().unwrap()
    };
    top(0);
    for burst in [0, 50_050, 99_999] {
        let at = top(burst);
        assert!(at.y < 10.0 && (at.x - burst as f32 / 100.0).abs() <= 1.0, "{burst}: {at:?}");
    }
}

#[test]
fn the_pointer_is_told_about_the_bar_under_it() {
    let ctx = with(Theme::default());
    let mut said = Vec::new();
    // It appears once the pointer rests.
    for i in 0..5 {
        let events = if i == 1 { vec![Event::PointerMoved(pos2(505.0, 20.0))] } else { vec![] };
        said = texts(&frame(&ctx, f64::from(i), events, |ui| _ = ActivityBar::new(WHOLE, 100, |i| i * 100).show(ui)));
    }
    assert!(said.contains(&"500 – 509\n5 000".to_owned()), "{said:?}");
}

#[test]
fn a_view_follows_the_theme_of_its_section_and_its_own() {
    let accent = viewr::egui::Color32::from_rgb(1, 200, 3);
    let color = |draw: &dyn Fn(&mut Ui)| {
        let ctx = with(Theme::default());
        frame(&ctx, 0.0, vec![], draw);
        let shapes = frame(&ctx, 1.0, vec![], draw);
        shapes.iter().find_map(|s| if let Shape::Mesh(m) = &s.shape { m.vertices.last().map(|v| v.color) } else { None }).unwrap()
    };
    let bar = || ActivityBar::new(WHOLE, 100, |i| i);
    assert_eq!(color(&|ui| _ = bar().show(ui)), Theme::default().palette.accent);
    assert_eq!(color(&|ui| _ = bar().accent(accent).show(ui)), accent);
    assert_eq!(color(&|ui| viewr::theme_scope(ui, |t| t.accent(accent), |ui| _ = bar().show(ui))), accent);
    let teal = Palette::TEAL_LIGHT;
    assert_eq!(color(&|ui| _ = bar().palette(teal.clone()).show(ui)), teal.accent);
    assert_eq!(color(&|ui| _ = bar().style(Style::TECHNICAL).palette(teal.clone()).accent(accent).show(ui)), accent);
}

#[test]
fn the_zone_is_always_shown_and_the_date_once() {
    let ctx = with(Theme::default());
    let shown = |from: i128, to: i128| {
        let mut shapes = Vec::new();
        for i in 0..2 {
            shapes = frame(&ctx, f64::from(i), vec![], |ui| {
                _ = ActivityBar::new(Span::new(from, to), 10, |i| i).axis(Axis::clock()).show(ui);
            });
        }
        texts(&shapes)
    };
    let evening = shown(20 * HOUR, 23 * HOUR);
    assert_eq!(evening[0], "1970-01-01 UTC", "{evening:?}");
    let night = shown(20 * HOUR, 28 * HOUR);
    assert!(night[0] == "UTC" && night.contains(&"1970-01-02".to_owned()), "{night:?}");
    let covered = shown(DAY - MINUTE, DAY + 3 * HOUR);
    assert_eq!(covered[0], "1970-01-01 UTC", "midnight has no room: {covered:?}");
    assert_eq!(shown(0, 30 * DAY)[0], "UTC");
}

#[test]
fn labels_are_evenly_spaced_however_wide_they_are() {
    let ctx = with(Theme::default());
    let top = i128::from(u64::MAX) + 1;
    for width in (120..=1000).step_by(7) {
        for (axis, span) in [
            (Axis::addresses(), Span::new(top - 0x1_0000, top)),
            (Axis::addresses(), Span::new(0x7fff_0000_1234, 0x7fff_0000_5678)),
            (Axis::positions(), Span::new(0, 123_456_789)),
            (Axis::elapsed(), Span::new(0, 95 * MINUTE)),
        ] {
            frame(&ctx, 0.0, vec![], |ui| {
                let places = Ruler::new(ui, &viewr::theme(ui), &axis, Scale { span, left: 0.0, right: width as f32 }).places();
                let apart: Vec<_> = places.windows(2).map(|p| p[1] - p[0]).collect();
                assert!(!places.is_empty() && apart.iter().all(|a| (a - apart[0]).abs() < 0.1), "{width} {span:?} {places:?}");
            });
        }
    }
}
