use super::*;

/// An app with a log of lines, one each second.
struct App {
    ctx: Context,
    time: f64,
    count: usize,
    dropped: usize,
    chosen: Option<usize>,
    range: Option<Span>,
    last: Option<ViewResponse<usize>>,
    copied: String,
}

const ROWS: f32 = 200.0;

impl App {
    fn new(count: usize) -> Self {
        let mut app = Self {
            ctx: with(Theme::default()),
            time: 0.0,
            count,
            dropped: 0,
            chosen: None,
            range: None,
            last: None,
            copied: String::new(),
        };
        app.frame(vec![]);
        app.frame(vec![]);
        app
    }
    fn frame(&mut self, input: Vec<Event>) -> Vec<String> {
        self.time += 1.0;
        self.at(self.time, input)
    }
    fn at(&mut self, time: f64, input: Vec<Event>) -> Vec<String> {
        let Self { ctx, count, dropped, chosen, range, last, .. } = self;
        let texts = texts(&frame(ctx, time, input, |ui| {
            let (dropped, count) = (*dropped, *count);
            let stream =
                Stream::new(count, |i| format!("line {}", i + dropped)).at(Axis::elapsed(), |i| (i + dropped) as i128 * Axis::SECOND);
            *last = Some(stream.dropped(dropped).range(*range).select(chosen).height(ROWS).show(ui));
        }));
        texts.into_iter().filter(|t| t.starts_with("line") || t.starts_with('↓')).collect()
    }
    fn wheel(&mut self, by: f32) -> Vec<String> {
        self.frame(vec![Event::PointerMoved(pos2(300.0, 60.0))]);
        self.frame(wheel(by));
        for _ in 0..20 {
            self.frame(vec![]);
        }
        self.frame(vec![])
    }
    fn click(&mut self, at: Pos2) {
        self.frame(vec![Event::PointerMoved(at)]);
        self.frame(button(at, true));
        self.at(self.time + 0.05, button(at, false));
    }
}

#[test]
fn it_follows_until_the_user_scrolls_away_and_again_from_the_end() {
    let mut app = App::new(1_000_000);
    assert_eq!(app.frame(vec![]).last().unwrap(), "line 999999");
    app.count += 5;
    assert_eq!(app.frame(vec![]).last().unwrap(), "line 1000004");
    let away = app.wheel(100.0);
    assert!(!away.contains(&"line 1000004".to_owned()) && away.last().unwrap() == "↓", "{away:?}");
    app.count += 1500;
    let later = app.frame(vec![]);
    assert_eq!(later[..later.len() - 1], away[..away.len() - 1], "it stays where it is");
    assert_eq!(later.last().unwrap(), "↓ 1 500");
    // The button in the corner.
    app.click(pos2(WIDTH - 40.0, ROWS - 18.0));
    let end = app.frame(vec![]);
    assert_eq!(end.last().unwrap(), "line 1001504", "without the button");
}

#[test]
fn lines_stay_in_place_when_older_ones_are_thrown_away() {
    let mut app = App::new(1000);
    let before = app.wheel(3000.0);
    let first: usize = before[0][5..].parse().unwrap();
    assert!((100..900).contains(&first), "{first}");
    (app.dropped, app.count) = (50, 950);
    assert_eq!(app.frame(vec![])[0], before[0]);
    // Until they are gone themselves.
    (app.dropped, app.count) = (first + 10, 990 - first);
    assert_eq!(app.frame(vec![])[0], format!("line {}", first + 10));
}

#[test]
fn a_chosen_line_is_not_carried_away_and_keeps_its_number() {
    let mut app = App::new(1000);
    let shown = app.frame(vec![]);
    app.click(pos2(300.0, 60.0));
    let chosen = app.chosen.unwrap();
    assert!(app.last.unwrap().selected && shown.contains(&format!("line {chosen}")));
    (app.dropped, app.count) = (100, 5000);
    assert!(app.frame(vec![]).contains(&format!("line {chosen}")));
    assert_eq!(app.chosen, Some(chosen));
    app.frame(key(Key::ArrowUp, Modifiers::NONE));
    assert_eq!(app.chosen, Some(chosen - 1));
    app.frame(key(Key::Enter, Modifiers::NONE));
    assert_eq!((app.last.unwrap().opened, app.chosen), (Some(chosen - 1), Some(chosen - 1)));
    app.frame(key(Key::Home, Modifiers::NONE));
    assert_eq!(app.chosen, Some(100), "the first there still is");
    assert_eq!(app.frame(vec![])[0], "line 100");
}

#[test]
fn a_line_that_the_app_chose_is_brought_into_view_once() {
    let mut app = App::new(100_000);
    app.chosen = Some(500);
    app.frame(vec![]);
    assert!(app.frame(vec![]).contains(&"line 500".to_owned()));
    let away = app.wheel(-2000.0);
    assert!(!away.contains(&"line 500".to_owned()), "the user can scroll on: {away:?}");
}

#[test]
fn only_the_lines_in_a_range_are_shown() {
    let mut app = App::new(100_000);
    app.range = Some(Span::new(500 * Axis::SECOND, 503 * Axis::SECOND));
    assert_eq!(app.frame(vec![]), ["line 500", "line 501", "line 502"]);
    app.range = Some(Span::new(-5 * Axis::SECOND, 0));
    assert!(app.frame(vec![]).is_empty());
}

#[test]
fn a_chosen_line_is_copied_in_full() {
    let mut app = App::new(100);
    app.click(pos2(300.0, 60.0));
    app.frame(vec![]);
    let ctx = app.ctx.clone();
    let input = RawInput { time: Some(app.time + 1.0), events: vec![Event::Copy], ..Default::default() };
    let chosen = &mut app.chosen;
    let mut out = ctx.run_ui(input, |ui| {
        let stream = Stream::new(100, |i| format!("line {i}\nmore")).at(Axis::elapsed(), |i| i as i128 * Axis::SECOND).source(|_| "host");
        _ = stream.select(chosen).height(ROWS).show(ui);
    });
    out.textures_delta.clear();
    let copied = out.platform_output.commands.iter().find_map(|c| match c {
        viewr::egui::OutputCommand::CopyText(text) => Some(text.clone()),
        _ => None,
    });
    app.copied = copied.unwrap();
    assert!(app.copied.ends_with(&format!("  host  line {}\nmore", app.chosen.unwrap())), "{}", app.copied);
}

#[test]
fn a_line_cannot_break_the_view_or_hide_what_it_says() {
    let ctx = with(Theme::default());
    let lines = ["a\nb\tc", "user\u{202e}gpj.exe", "\u{1b}[31mred", "zero\u{200b}width"];
    let shown = texts(&frame(&ctx, 0.0, vec![], |ui| _ = Stream::new(4, |i| lines[i]).height(200.0).show(ui)));
    assert!(["a·b·c", "user·gpj.exe", "·[31mred", "zero·width"].iter().all(|t| shown.contains(&(*t).to_owned())), "{shown:?}");
    let long = "x".repeat(10_000_000);
    let shown = texts(&frame(&ctx, 1.0, vec![], |ui| _ = Stream::new(1, |_| &long).height(200.0).show(ui)));
    assert!(shown[0].len() <= 1000);
}

#[test]
fn a_chosen_line_that_was_filtered_out_is_found_again() {
    let ctx = with(Theme::default());
    let mut chosen = Some(100);
    let mut time = 0.0;
    // As an app with a filter does it, which keeps the numbers of the lines that pass.
    let mut marked = |lines: Vec<usize>| {
        let mut shapes = Vec::new();
        for _ in 0..2 {
            time += 1.0;
            shapes = frame(&ctx, time, vec![], |ui| {
                let stream = Stream::new(lines.len(), |i| format!("line {}", lines[i])).key(|i| lines[i]);
                _ = stream.select(&mut chosen).height(ROWS).show(ui);
            });
        }
        // What is behind a chosen line.
        let t = Theme::default();
        any_rect(&shapes, |r| r.fill == t.palette.accent.gamma_multiply(t.style.highlight))
    };
    assert!(marked((0..1000).collect()));
    assert!(!marked((0..1000).filter(|i| i % 7 == 0).collect()));
    assert!(marked((0..1000).collect()), "without the filter");
}

#[test]
fn a_chosen_line_does_not_pull_the_user_back_when_older_ones_go() {
    let ctx = with(Theme::default());
    let (mut chosen, mut time) = (Some(500), 0.0);
    // Without telling how many are gone, as the lines are known by their keys.
    let mut first = |gone: usize, input: Vec<Event>| {
        time += 1.0;
        let shapes = frame(&ctx, time, input, |ui| {
            let stream = Stream::new(1000, |i| format!("line {}", i + gone)).key(|i| i + gone);
            _ = stream.select(&mut chosen).height(ROWS).show(ui);
        });
        texts(&shapes)[0][5..].parse::<usize>().unwrap()
    };
    first(0, vec![Event::PointerMoved(pos2(300.0, 60.0))]);
    first(0, wheel(6000.0));
    (0..20).for_each(|_| _ = first(0, vec![]));
    let away = first(0, vec![]);
    assert!(away < 400, "{away}");
    first(1, vec![]);
    assert!(first(1, vec![]).abs_diff(away) <= 1);
}

#[test]
fn a_very_long_line_is_not_laid_out_in_full_under_the_pointer() {
    let ctx = with(Theme::default());
    let long = "word ".repeat(100_000);
    let mut shown = Vec::new();
    for (i, input) in [vec![], vec![Event::PointerMoved(pos2(300.0, 10.0))], vec![], vec![]].into_iter().enumerate() {
        shown = texts(&frame(&ctx, i as f64, input, |ui| _ = Stream::new(1, |_| long.as_str()).height(ROWS).show(ui)));
    }
    assert!(shown.len() > 1 && shown.iter().all(|t| t.chars().count() <= 1001), "{:?}", shown.iter().map(String::len).collect::<Vec<_>>());
}

#[test]
fn what_a_search_found_is_marked_also_when_it_is_cut_off() {
    let marked = |text: &str, width: f32| {
        let ctx = with(Theme::default());
        let found = |_| text.match_indices("failed").map(|(at, found)| at..at + found.len()).collect();
        let shapes = frame(&ctx, 0.0, vec![], |ui| {
            ui.set_max_width(width);
            _ = Stream::new(1, |_| text).highlight(found).height(ROWS).show(ui);
        });
        let line = shapes.iter().find_map(|s| if let Shape::Text(t) = &s.shape { Some(t.galley.clone()) } else { None }).unwrap();
        let marked = line.job.sections.iter().filter(|part| part.format.background.a() > 0);
        marked.map(|part| line.job.text[part.byte_range.start.0..part.byte_range.end.0].to_owned()).collect::<Vec<_>>()
    };
    assert_eq!(marked("é\u{202e}ü failed, failed", WIDTH), ["failed", "failed"]);
    assert_eq!(marked(&("word ".repeat(100) + "failed"), 200.0), ["…"]);
}

#[test]
fn only_lines_on_the_screen_are_searched() {
    let (ctx, searched) = (with(Theme::default()), std::cell::RefCell::new(Vec::new()));
    let parts = |i| {
        searched.borrow_mut().push(i);
        Vec::new()
    };
    _ = frame(&ctx, 0.0, vec![], |ui| _ = Stream::new(1_000_000, |_| "line").highlight(parts).height(ROWS).show(ui));
    let searched = searched.into_inner();
    assert!(searched.contains(&999_999) && searched.iter().all(|i| *i > 999_900), "{searched:?}");
}

#[test]
fn a_line_whose_menu_is_open_is_not_carried_away() {
    let ctx = with(Theme::default());
    let (mut time, mut chosen) = (0.0, None);
    let mut draw = |count: usize, input: Vec<Event>| {
        time += 0.05;
        texts(&frame(&ctx, time, input, |ui| {
            let stream = Stream::new(count, |i| format!("line {i}")).select(&mut chosen);
            _ = stream.menu(|ui, line| _ = viewr::MenuItem::new(format!("Copy {line}")).show(ui)).height(ROWS).show(ui);
        }))
    };
    draw(100, vec![]);
    let before = draw(100, vec![]);
    secondary(pos2(300.0, 60.0)).into_iter().for_each(|input| _ = draw(100, input));
    draw(150, vec![]);
    let after = draw(150, vec![]);
    assert!(after.iter().any(|text| text.starts_with("Copy")), "{after:?}");
    assert!(before.iter().all(|line| after.contains(line)), "{before:?} {after:?}");
}

#[test]
fn stripes_stay_with_their_lines_when_older_ones_are_dropped() {
    let ctx = with(Theme::default().style(Style::TECHNICAL));
    let mut time = 0.0;
    // Which of the lines in view have a stripe, by their text.
    let mut striped = |first: usize| {
        time += 1.0;
        let mut follow = false;
        let shapes = frame(&ctx, time, vec![], |ui| {
            _ = Stream::new(6, |i| (first + i).to_string()).dropped(first).follow(&mut follow).height(ROWS).show(ui);
        });
        let stripes: Vec<_> = shapes.iter().filter_map(|s| if let Shape::Rect(r) = &s.shape { Some(r.rect) } else { None }).collect();
        let line = |s: &ClippedShape| match &s.shape {
            Shape::Text(t) if stripes.iter().any(|r| r.contains(t.visual_bounding_rect().center())) => Some(t.galley.text().to_owned()),
            _ => None,
        };
        shapes.iter().filter_map(line).collect::<Vec<_>>()
    };
    assert_eq!(striped(0), ["1", "3", "5"]);
    assert_eq!(striped(3), ["3", "5", "7"]);
}
