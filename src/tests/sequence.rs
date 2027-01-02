use super::*;

const WHO: [&str; 3] = ["client", "proxy", "server"];

/// An app with messages, one each second.
struct App {
    ctx: Context,
    time: f64,
    count: usize,
    who: Vec<String>,
    width: f32,
    range: Option<Span>,
    chosen: Option<usize>,
    last: Option<ViewResponse<usize>>,
}

/// From which participant to which each message goes.
fn ends(i: usize) -> (usize, usize) {
    [(0, 1), (1, 2), (2, 0), (1, 1)][i % 4]
}

impl App {
    fn new(count: usize) -> Self {
        let who = WHO.map(String::from).into();
        let mut app = Self { ctx: with(Theme::default()), time: 0.0, count, who, width: WIDTH, range: None, chosen: None, last: None };
        app.frame(vec![]);
        app
    }
    fn frame(&mut self, input: Vec<Event>) -> Vec<ClippedShape> {
        self.time += 1.0;
        let Self { ctx, count, who, width, range, chosen, last, .. } = self;
        frame(ctx, self.time, input, |ui| {
            ui.set_max_width(*width);
            let sequence =
                Sequence::new(who, *count, ends).label(|i| format!("message {i}")).at(Axis::elapsed(), |i| i as i128 * Axis::SECOND);
            *last = Some(sequence.range(*range).select(chosen).height(300.0).show(ui));
        })
    }
    fn click(&mut self, at: Pos2) {
        self.frame(button(at, true));
        // Let go of soon, as holding it is no click.
        self.time -= 0.95;
        self.frame(button(at, false));
    }
    fn messages(&mut self) -> Vec<String> {
        texts(&self.frame(vec![])).into_iter().filter(|text| text.starts_with("message")).collect()
    }
}

/// Where a text is.
fn place(shapes: &[ClippedShape], text: &str) -> Option<Rect> {
    shapes.iter().find_map(|s| match &s.shape {
        Shape::Text(t) if t.galley.text() == text => Some(Rect::from_min_size(t.pos, t.galley.size())),
        _ => None,
    })
}

/// The points of the heads of arrows, each with whether it points to the right.
fn tips(shapes: &[ClippedShape]) -> Vec<(Pos2, bool)> {
    let tip = |s: &ClippedShape| match &s.shape {
        Shape::Path(p) if p.closed && p.points.len() == 3 => Some((p.points[0], p.points[0].x > p.points[1].x)),
        _ => None,
    };
    shapes.iter().filter_map(tip).collect()
}

#[test]
fn an_arrow_goes_from_one_participant_to_the_other_below_its_label() {
    let mut app = App::new(4);
    let shapes = app.frame(vec![]);
    let at = WHO.map(|who| place(&shapes, who).unwrap().center().x);
    assert!(at[0] < at[1] && at[1] < at[2]);
    let tips = tips(&shapes);
    assert_eq!(tips.len(), 4);
    for (i, (tip, right)) in tips.into_iter().enumerate() {
        let (from, to) = ends(i);
        assert!((tip.x - at[to]).abs() < 1.0, "message {i}: {tip:?}");
        assert_eq!(right, to > from, "message {i}");
        let label = place(&shapes, &format!("message {i}")).unwrap();
        assert!(label.bottom() <= tip.y && tip.y < label.bottom() + 10.0, "message {i}");
        if from != to {
            assert!((label.center().x - (at[from] + at[to]) / 2.0).abs() < 1.0, "message {i}");
        }
    }
}

#[test]
fn a_participant_that_is_not_there_has_no_arrow_and_the_message_can_still_be_chosen_and_read() {
    let ctx = with(Theme::default());
    let (mut chosen, mut shapes) = (None, vec![]);
    let at = pos2(500.0, 40.0);
    for (time, input) in [
        (0.0, vec![]),
        (0.1, button(at, true)),
        (0.2, button(at, false)),
        (2.0, vec![Event::PointerMoved(at + vec2(1.0, 0.0))]),
        (4.0, vec![]),
        (5.0, vec![]),
    ] {
        shapes = frame(&ctx, time, input, |ui| {
            let sequence = Sequence::new(&WHO, 2, |i| (i, [usize::MAX, 0][i]));
            _ = sequence.label(|i| format!("message {i}")).select(&mut chosen).show(ui);
        });
    }
    assert_eq!((chosen, tips(&shapes).len()), (Some(0), 1));
    assert!(texts(&shapes).contains(&"message 0".to_owned()), "in the tooltip");
    // Nor is there anything to draw without participants.
    let none: [&str; 0] = [];
    assert!(tips(&frame(&ctx, 6.0, vec![], |ui| _ = Sequence::new(&none, 3, |_| (0, 0)).show(ui))).is_empty());
}

#[test]
fn only_the_messages_on_the_screen_are_read() {
    let (ctx, read) = (with(Theme::default()), std::cell::RefCell::new(std::collections::BTreeSet::new()));
    let label = |i: usize| {
        read.borrow_mut().insert(i);
        "text"
    };
    _ = frame(&ctx, 0.0, vec![], |ui| _ = Sequence::new(&WHO, usize::MAX, ends).label(label).height(300.0).show(ui));
    let read = read.into_inner();
    assert!(!read.is_empty() && read.len() < 20, "{read:?}");
}

#[test]
fn the_keys_choose_open_and_copy_and_go_to_the_end() {
    let mut app = App::new(1000);
    app.click(pos2(500.0, 40.0));
    assert_eq!(app.chosen, Some(0));
    app.frame(key(Key::ArrowDown, Modifiers::NONE));
    app.frame(key(Key::Enter, Modifiers::NONE));
    assert_eq!((app.chosen, app.last.unwrap().opened), (Some(1), Some(1)));
    app.frame(key(Key::End, Modifiers::NONE));
    assert_eq!((app.chosen, app.messages().last().unwrap().as_str()), (Some(999), "message 999"));
    let (ctx, chosen) = (app.ctx.clone(), &mut app.chosen);
    let input = RawInput { time: Some(app.time + 1.0), events: vec![Event::Copy], ..Default::default() };
    let mut out = ctx.run_ui(input, |ui| {
        _ = Sequence::new(&WHO, 1000, ends).label(|i| format!("message {i}")).select(chosen).height(300.0).show(ui);
    });
    out.textures_delta.clear();
    let copied = |c: &viewr::egui::OutputCommand| matches!(c, viewr::egui::OutputCommand::CopyText(text) if text == "message 999");
    assert!(out.platform_output.commands.iter().any(copied));
}

#[test]
fn only_the_messages_in_a_range_are_shown() {
    let mut app = App::new(1000);
    app.range = Some(Span::new(500 * Axis::SECOND, 503 * Axis::SECOND));
    assert_eq!(app.messages(), ["message 500", "message 501", "message 502"]);
    app.range = Some(Span::new(-5 * Axis::SECOND, 0));
    assert!(app.messages().is_empty());
}

#[test]
fn what_is_chosen_is_brought_into_view_also_to_the_side() {
    let mut app = App::new(1000);
    // Enough of them to scroll. The messages stay between the first three.
    app.who.extend((3..40).map(|i| format!("host {i}")));
    app.width = 400.0;
    let shapes = app.frame(vec![]);
    assert!(place(&shapes, "client").is_some() && place(&shapes, "host 39").is_none());
    app.click(pos2(300.0, 40.0));
    for _ in 0..50 {
        app.frame(key(Key::ArrowRight, Modifiers::NONE));
    }
    let shapes = app.frame(vec![]);
    assert!(place(&shapes, "client").is_none() && place(&shapes, "host 39").is_some(), "the arrows scroll to the end");
    app.chosen = Some(500);
    app.frame(vec![]);
    let shapes = app.frame(vec![]);
    assert!(place(&shapes, "client").is_some() && texts(&shapes).contains(&"message 500".to_owned()), "{:?}", texts(&shapes));
}

#[test]
fn the_lines_of_others_do_not_run_through_a_label() {
    let mut app = App::new(3);
    let shapes = app.frame(vec![]);
    let label = place(&shapes, "message 2").unwrap();
    let x = place(&shapes, "proxy").unwrap().center().x;
    assert!(label.x_range().contains(x), "it is on the way");
    let parts = shapes.iter().find_map(|s| if let Shape::Vec(parts) = &s.shape { Some(parts.clone()) } else { None }).unwrap();
    let mut on_way = Vec::new();
    for part in &parts {
        if let Shape::LineSegment { points: [from, to], .. } = part
            && (from.x - x).abs() < 0.5
        {
            on_way.push((from.y, to.y));
        }
    }
    assert!(on_way.len() == 2 && on_way[0].1 < label.top() + 0.1 && on_way[1].0 > label.bottom() - 0.1, "{on_way:?} {label:?}");
}

/// How long a frame takes with a million messages. Run it with `cargo test --release -- --ignored --nocapture`.
#[test]
#[ignore = "it measures rather than checks"]
fn a_million_messages() {
    let ctx = with(Theme::default());
    let start = std::time::Instant::now();
    for i in 0..50 {
        frame(&ctx, f64::from(i), vec![], |ui| {
            let sequence = Sequence::new(&WHO, 1_000_000, ends).label(|i| i.to_string()).at(Axis::clock(), |i| i as i128 * Axis::SECOND);
            _ = sequence.range(Some(Span::new(9 * Axis::SECOND, 900_000 * Axis::SECOND))).show(ui);
        });
    }
    println!("a million messages: {:?} a frame", start.elapsed() / 50);
}

#[test]
fn it_follows_new_messages_only_when_the_app_asks_for_it() {
    let ctx = with(Theme::default());
    let (mut time, mut chosen) = (0.0, None);
    let mut draw = |count: usize, dropped: usize, follow: Option<&mut bool>, input: Vec<Event>| {
        time += 1.0;
        let (mut follow, chosen) = (follow, &mut chosen);
        let shapes = frame(&ctx, time, input, |ui| {
            let sequence = Sequence::new(&WHO, count, ends).label(|i| format!("message {}", i + dropped)).dropped(dropped);
            let sequence = if let Some(follow) = &mut follow { sequence.follow(follow) } else { sequence };
            _ = sequence.select(chosen).height(300.0).show(ui);
        });
        texts(&shapes).into_iter().filter(|t| t.starts_with("message") || t.starts_with('↓')).collect::<Vec<_>>()
    };
    let plain = draw(1000, 0, None, vec![]);
    assert!(plain[0] == "message 0" && !plain.iter().any(|t| t.starts_with('↓')), "{plain:?}");

    let mut follow = true;
    assert_eq!(draw(1000, 0, Some(&mut follow), vec![]).last().unwrap(), "message 999");
    assert_eq!(draw(1005, 0, Some(&mut follow), vec![]).last().unwrap(), "message 1004");
    draw(1005, 0, Some(&mut follow), vec![Event::PointerMoved(pos2(300.0, 100.0))]);
    draw(1005, 0, Some(&mut follow), wheel(200.0));
    for _ in 0..20 {
        draw(1005, 0, Some(&mut follow), vec![]);
    }
    assert!(!follow, "the user went elsewhere, and the app is told");
    let away = draw(1005, 0, Some(&mut follow), vec![]);
    assert_eq!(away.last().unwrap(), "↓");
    // Others come and the oldest go, while what is in view stays.
    let later = draw(1005, 100, Some(&mut follow), vec![]);
    assert_eq!(later[..later.len() - 1], away[..away.len() - 1]);
    assert_eq!(later.last().unwrap(), "↓ 100");
    follow = true;
    assert_eq!(draw(1005, 100, Some(&mut follow), vec![]).last().unwrap(), "message 1104");
}
