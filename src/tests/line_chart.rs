use super::*;
use viewr::egui::Color32;

const GREEN: Color32 = Color32::from_rgb(1, 200, 3);

/// The paths that were drawn in a colour, and the dots.
fn drawn(shapes: &[ClippedShape], color: Color32) -> (Vec<Vec<Pos2>>, Vec<Pos2>) {
    let (mut paths, mut dots) = (Vec::new(), Vec::new());
    for s in shapes {
        match &s.shape {
            Shape::Path(path) if path.stroke.color == viewr::egui::epaint::ColorMode::Solid(color) => paths.push(path.points.clone()),
            Shape::LineSegment { points, stroke } if stroke.color == color => paths.push(points.to_vec()),
            Shape::Circle(c) if c.fill == color => dots.push(c.center),
            _ => {}
        }
    }
    (paths, dots)
}

fn draw<'a>(values: &'a [f64], range: Option<Span>, change: impl Fn(Line<'a>) -> Line<'a>) -> (Vec<Vec<Pos2>>, Vec<Pos2>) {
    let ctx = with(Theme::default());
    let mut shapes = Vec::new();
    let mut range = range;
    for i in 0..2 {
        shapes = frame(&ctx, f64::from(i), vec![], |ui| {
            let lines = [change(Line::new("a", values.len(), |i| (i as i128, values[i])).color(GREEN))];
            _ = LineChart::new(&lines).between(0.0, 100.0).height(100.0).range(&mut range).show(ui);
        });
    }
    let (mut paths, dots) = drawn(&shapes, GREEN);
    // The last is the mark beside the name.
    paths.pop();
    (paths, dots)
}

fn height(path: &[Pos2]) -> f32 {
    let (low, high) = path.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.y), b.max(p.y)));
    high - low
}

#[test]
fn a_short_peak_among_a_million_values_is_drawn() {
    let mut values = vec![10.0; 1_000_000];
    values[654_321] = 90.0;
    let extremes = Extremes::new(values.len(), |i| values[i]);
    for with in [false, true] {
        let (paths, _) = draw(&values, None, |line| if with { line.extremes(&extremes) } else { line });
        assert!(paths.len() == 1 && (height(&paths[0]) - 80.0).abs() < 0.1, "{}", height(&paths[0]));
        assert!(paths[0].len() < 4100);
    }
}

#[test]
fn a_missing_value_or_a_long_pause_breaks_the_line() {
    let values = [1.0, 2.0, 3.0, f64::NAN, 5.0, f64::NAN, 7.0, 8.0];
    let (paths, dots) = draw(&values, None, |line| line);
    assert_eq!((paths.iter().map(Vec::len).collect::<Vec<_>>(), dots.len()), (vec![3, 2], 1), "one on its own is a dot");
    let ctx = with(Theme::default());
    let at = [0, 1, 2, 50, 51];
    let shapes = frame(&ctx, 0.0, vec![], |ui| {
        let lines = [Line::new("a", 5, |i| (at[i], 1.0)).color(GREEN).gap(10)];
        _ = LineChart::new(&lines).show(ui);
    });
    assert_eq!(drawn(&shapes, GREEN).0.len(), 3, "its name and two parts");
}

#[test]
fn a_long_break_stays_open_however_far_out() {
    let values: Vec<_> = (0..100_000).map(|i| if (40_000..60_000).contains(&i) { f64::NAN } else { 50.0 }).collect();
    let (paths, _) = draw(&values, None, |line| line);
    assert_eq!(paths.len(), 2);
    assert!(paths[1][0].x - paths[0].last().unwrap().x > 150.0);
}

#[test]
fn the_line_goes_on_to_the_values_beyond_the_edges() {
    let values = [0.0, 100.0];
    let (paths, _) = draw(&values, Some(Span::new(0, 1)), |line| line);
    assert_eq!(paths[0].len(), 2);
    let far: Vec<f64> = (0..100).map(f64::from).collect();
    let (paths, _) = draw(&far, Some(Span::new(40, 50)), |line| line);
    assert_eq!(paths[0].len(), 13);
}

#[test]
fn values_added_after_the_extremes_were_made_count_too() {
    let values: Vec<f64> = (0..50_000).map(|i| if i == 49_999 { 99.0 } else { 1.0 }).collect();
    let extremes = Extremes::new(40_000, |i| values[i]);
    let (paths, _) = draw(&values, None, |line| line.extremes(&extremes));
    assert!((height(&paths[0]) - 98.0).abs() < 0.1);
}

#[test]
fn a_threshold_is_in_view_also_when_all_values_are_far_below() {
    let ctx = with(Theme::default());
    let mut shapes = Vec::new();
    for i in 0..2 {
        shapes = frame(&ctx, f64::from(i), vec![], |ui| {
            let lines = [Line::new("load", 3, |i| (i as i128, 2.0))];
            let limits = [Threshold::new(1000.0, "limit").status(viewr::Status::Error)];
            _ = LineChart::new(&lines).thresholds(&limits).values(|v| format!("{v} rpm")).show(ui);
        });
    }
    let texts = texts(&shapes);
    assert!(["limit", "load", "1000 rpm", "0 rpm", "2 rpm"].iter().all(|t| texts.contains(&(*t).to_owned())), "{texts:?}");
}

#[test]
fn a_click_chooses_a_moment_and_the_values_there_are_shown() {
    let ctx = with(Theme::default());
    let (mut range, mut chosen, mut time) = (None, None, 0.0);
    let mut show = |range: &mut Option<Span>, chosen: &mut Option<i128>, input: Vec<Event>| {
        time += 0.5;
        let mut out = None;
        let shapes = frame(&ctx, time, input, |ui| {
            let lines = [Line::new("a", 11, |i| (i as i128 * 100, i as f64 * 7.0)).color(GREEN)];
            out = Some(LineChart::new(&lines).between(0.0, 100.0).range(range).select(chosen).show(ui));
        });
        (out.unwrap(), texts(&shapes))
    };
    show(&mut range, &mut chosen, vec![]);
    let at = pos2(520.0, 100.0);
    show(&mut range, &mut chosen, button(at, true));
    let (out, texts) = show(&mut range, &mut chosen, button(at, false));
    assert!(out.selected && !out.moved && chosen == out.hovered && (450..550).contains(&chosen.unwrap()), "{chosen:?}");
    assert!(texts.contains(&"35".to_owned()) || texts.contains(&"28".to_owned()), "{texts:?}");
    let (out, _) = show(&mut range, &mut chosen, vec![Event::Zoom(2.0)]);
    assert!(out.moved && !out.selected && range.is_some());
    // An app that follows live data moves the range itself.
    range = Some(Span::new(300, 800));
    assert!(!show(&mut range, &mut chosen, vec![]).0.moved);
}

/// How long a frame takes with a million values.
#[test]
#[ignore = "it measures rather than checks"]
fn a_million_values() {
    let ctx = with(Theme::default());
    let values: Vec<f64> = (0..1_000_000_u32).map(|i| f64::from(i.wrapping_mul(2_654_435_761) >> 20)).collect();
    let start = std::time::Instant::now();
    let extremes = Extremes::new(values.len(), |i| values[i]);
    println!("a million values: {:?} to prepare once", start.elapsed());
    for with in [false, true] {
        let start = std::time::Instant::now();
        for i in 0..50 {
            frame(&ctx, f64::from(i), vec![], |ui| {
                let line = Line::new("a", values.len(), |i| (i as i128, values[i]));
                let lines = [if with { line.extremes(&extremes) } else { line }];
                _ = LineChart::new(&lines).show(ui);
            });
        }
        println!("extremes {with}: {:?} a frame", start.elapsed() / 50);
    }
}
