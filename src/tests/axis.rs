use super::*;

/// The moment of a date and time in UTC.
fn utc(days: i128, hours: i128, minutes: i128) -> i128 {
    days * DAY + hours * HOUR + minutes * MINUTE
}

/// Days from 1970 to the last Sundays of March and October 2026, when clocks change in most of Europe, at 01:00 UTC.
const SPRING: i128 = 20_541;
const AUTUMN: i128 = 20_751;

fn europe(moment: i128) -> i32 {
    if (utc(SPRING, 1, 0)..utc(AUTUMN, 1, 0)).contains(&moment) { 7200 } else { 3600 }
}

fn labels(axis: &Axis<'_>, span: Span, most: usize) -> Vec<String> {
    axis.ticks(span, most).into_iter().map(|t| t.label).collect()
}

#[test]
fn zero_is_the_start_of_1970_in_utc_and_the_zone_is_said() {
    let day = Span::new(0, DAY);
    let clock = Axis::clock();
    assert_eq!(labels(&clock, day, 5), ["1970-01-01", "06:00", "12:00", "18:00", "1970-01-02"]);
    assert_eq!(clock.caption(day, 5, false).unwrap(), "1970-01-01 UTC");
    assert_eq!(clock.describe(Span::new(0, 90 * SECOND)), "1970-01-01 00:00:00 – 00:01:30 UTC");
    assert_eq!(clock.describe(Span::new(-DAY, 0)), "1969-12-31 00:00:00 – 1970-01-01 00:00:00 UTC");
}

#[test]
fn an_offset_is_shown_in_hours_and_minutes() {
    let noon = Span::new(12 * HOUR, 13 * HOUR);
    for (seconds, zone) in [(0, "UTC"), (3600, "UTC+1"), (19_800, "UTC+5:30"), (-12_600, "UTC-3:30"), (i32::MAX, "UTC+24")] {
        let caption = Axis::clock().offset(move |_| seconds).caption(noon, 5, false).unwrap();
        assert!(caption.ends_with(&format!(" {zone}")), "{caption}");
    }
    assert_eq!(Axis::clock().offset(|_| 19_800).describe(noon), "1970-01-01 17:30:00 – 18:30:00 UTC+5:30");
    // Half an hour off, the marks are on whole hours of that zone.
    let ticks = Axis::clock().offset(|_| 19_800).ticks(Span::new(0, 4 * HOUR), 5);
    assert_eq!((ticks[0].at, ticks[0].label.as_str()), (30 * MINUTE, "06:00"));
}

#[test]
fn the_hour_that_comes_twice_and_the_one_that_never_comes() {
    let clock = Axis::clock().offset(europe);
    // From 00:00 to 05:00 on the clock, which takes six hours.
    let autumn = Span::new(utc(AUTUMN - 1, 22, 0), utc(AUTUMN, 4, 0));
    assert_eq!(labels(&clock, autumn, 6), ["2026-10-25", "01:00", "02:00", "02:00", "03:00", "04:00", "05:00"]);
    assert_eq!(clock.caption(autumn, 6, false).unwrap(), "2026-10-25 UTC+2 → UTC+1");
    // The first 02:30 and the second.
    let half = |hour| Span::new(utc(AUTUMN, hour, 30), utc(AUTUMN, hour, 31));
    assert_eq!(clock.describe(half(0)), "2026-10-25 02:30:00 – 02:31:00 UTC+2");
    assert_eq!(clock.describe(half(1)), "2026-10-25 02:30:00 – 02:31:00 UTC+1");
    assert_eq!(
        clock.describe(Span::new(utc(AUTUMN, 0, 30), utc(AUTUMN, 1, 30))),
        "2026-10-25 02:30:00 UTC+2 – 02:30:00 UTC+1",
        "an hour, not nothing"
    );
    let spring = Span::new(utc(SPRING - 1, 23, 0), utc(SPRING, 3, 0));
    assert_eq!(labels(&clock, spring, 5), ["2026-03-29", "01:00", "03:00", "04:00", "05:00"]);
}

#[test]
fn marks_are_on_the_same_hour_of_every_day_when_the_clocks_change() {
    let clock = Axis::clock().offset(europe);
    for change in [SPRING, AUTUMN] {
        let days = Span::new(utc(change - 2, 0, 0), utc(change + 3, 0, 0));
        let midnights = clock.ticks(days, 5);
        assert!(midnights.len() >= 4, "{midnights:?}");
        assert!(midnights.iter().all(|t| t.label.len() == 10 && clock.describe(Span::new(t.at, t.at)).contains(" 00:00:00")));
        let hours: Vec<_> = labels(&clock, days, 40).into_iter().filter(|l| l.len() == 5).collect();
        assert!(hours.iter().all(|l| ["03:00", "06:00", "09:00", "12:00", "15:00", "18:00", "21:00"].contains(&l.as_str())), "{hours:?}");
        assert!(hours.len() >= 5 * 7 - 2, "{hours:?}");
    }
}

#[test]
fn months_and_years_start_on_their_first_day() {
    let clock = Axis::clock().offset(europe);
    let year = Span::new(utc(20_454, 0, 0), utc(20_819, 0, 0));
    let ticks = clock.ticks(year, 12);
    let months: Vec<_> = ticks.iter().map(|t| clock.describe(Span::new(t.at, t.at))).collect();
    assert_eq!(ticks[0].label, "2026-02", "January began an hour before UTC's");
    assert!(ticks.len() == 12 && months.iter().all(|m| m.contains("-01 00:00:00")), "{months:?}");
    let decades = labels(&Axis::clock(), Span::new(-40 * 366 * DAY, 60 * 366 * DAY), 10);
    assert_eq!(&decades[..3], ["1930", "1940", "1950"]);
    assert_eq!(Axis::clock().describe(Span::new(utc(11_016, 0, 0), utc(11_016, 0, 1))), "2000-02-29 00:00:00 – 00:01:00 UTC");
}

#[test]
fn time_that_has_passed_is_written_with_a_fitting_unit() {
    let elapsed = Axis::elapsed();
    let span = |to| Span::new(0, to);
    assert_eq!(labels(&elapsed, span(5), 5), ["0", "1 ns", "2 ns", "3 ns", "4 ns", "5 ns"]);
    assert_eq!(labels(&elapsed, span(SECOND), 5), ["0", "200 ms", "400 ms", "600 ms", "800 ms", "1.0 s"]);
    assert_eq!(labels(&elapsed, span(2 * MINUTE), 4), ["0", "30 s", "1:00", "1:30", "2:00"]);
    assert_eq!(labels(&elapsed, span(3 * HOUR), 3), ["0", "1:00:00", "2:00:00", "3:00:00"]);
    assert_eq!(labels(&elapsed, span(4 * DAY), 4), ["0", "1 d", "2 d", "3 d", "4 d"]);
    assert_eq!(labels(&elapsed, Span::new(-2 * SECOND, 0), 2), ["-2 s", "-1 s", "0"]);
    assert_eq!(elapsed.caption(span(DAY), 5, false), None);
}

#[test]
fn positions_are_round_numbers_and_addresses_powers_of_two() {
    assert_eq!(labels(&Axis::positions(), Span::from(0..10_000), 5), ["0", "2 000", "4 000", "6 000", "8 000", "10 000"]);
    let top = Span::from(u64::MAX - 0xff..=u64::MAX);
    assert_eq!(labels(&Axis::addresses(), top, 4)[1], "0xffffffffffffff40");
    assert_eq!(Axis::addresses().describe(top), "0xffffffffffffff00 – 0xffffffffffffffff", "the last one is in it");
    assert_eq!(Axis::positions().describe(Span::new(7, 8)), "7");
}

#[test]
fn an_app_can_write_values_in_its_own_way() {
    let pages = Axis::positions().label(|at, step| format!("p{} of {step}", at / 100));
    assert_eq!(labels(&pages, Span::new(0, 200), 2), ["p0 of 100", "p1 of 100", "p2 of 100"]);
    let own = Axis::clock().label(|at, _| at.to_string());
    assert_eq!(own.caption(Span::new(0, DAY), 5, false), None, "it says the zone itself");
}

#[test]
fn no_span_and_no_offset_upsets_an_axis() {
    let wild = |v: i128| (v / 7) as i32;
    let ends = [i128::MIN, i128::MIN + 1, -DAY, -1, 0, 1, 59, DAY, 400 * DAY, 1 << 64, i128::MAX - 1, i128::MAX];
    let axes = [
        Axis::clock(),
        Axis::clock().offset(europe),
        Axis::clock().offset(wild),
        Axis::clock().offset(|_| i32::MIN),
        Axis::elapsed(),
        Axis::positions(),
        Axis::addresses(),
    ];
    for axis in &axes {
        for from in ends {
            for to in ends {
                let span = Span::new(from, to);
                for most in [0, 1, 7, 50] {
                    let ticks = axis.ticks(span, most);
                    assert!(ticks.len() <= 2 * most.max(2) + 1, "{} {span:?} {most}", ticks.len());
                    assert!(ticks.windows(2).all(|t| t[0].at < t[1].at), "in order, none twice");
                    assert!(ticks.iter().all(|t| span.start() <= t.at && t.at <= span.end()));
                    axis.caption(span, most, false);
                }
                axis.describe(span);
            }
        }
    }
}

#[test]
fn numbers_are_written_as_exactly_as_their_steps() {
    let said = |v, step| crate::shared::number(v, step);
    assert_eq!([said(1234.5, 1.0), said(1234.56, 0.1), said(-0.001, 0.1), said(0.25, 0.05)], ["1 234", "1 234.6", "0.0", "0.25"]);
    assert_eq!([said(1e18, 1.0), said(f64::NAN, 1.0)], ["1.000e18", "NaN"]);
    let axis = Axis::clock();
    assert_eq!(axis.moment(90 * SECOND + 1_234_567, 1_000_000), "1970-01-01 00:01:30.001 UTC");
    assert_eq!(axis.length(Span::new(0, 95 * MINUTE + 400)), "1:35:00");
    assert_eq!(Axis::positions().length(Span::new(5, 4101)), "4 096");
}

#[test]
fn an_app_can_write_dates_and_is_told_what_each_is_for() {
    let clock = Axis::clock().write(|at, part| match part {
        AxisPart::Mark(apart) => format!("mark {} {}", at / HOUR, apart / HOUR),
        AxisPart::Time(exact) => format!("time {at} {exact}"),
        AxisPart::Day => format!("day {}", at / DAY),
        AxisPart::Moment(exact) => format!("moment {at} {exact}"),
    });
    assert_eq!(labels(&clock, Span::new(DAY, DAY + 4 * HOUR), 5), ["mark 24 1", "mark 25 1", "mark 26 1", "mark 27 1", "mark 28 1"]);
    assert_eq!(clock.time(7, SECOND), format!("time 0 {SECOND}"));
    assert_eq!(clock.moment(7, 1), "moment 7 1");
    assert_eq!(clock.describe(Span::new(0, DAY)), format!("moment 0 {SECOND} – moment {DAY} {SECOND}"));
    // The day belongs to times. Marks that are days or longer say it themselves.
    assert_eq!(clock.caption(Span::new(DAY, DAY + 4 * HOUR), 5, false).as_deref(), Some("day 1"));
    assert_eq!(clock.caption(Span::new(0, 400 * DAY), 5, false), None);
    let none = Axis::clock().write(|_, part| if part == AxisPart::Day { String::new() } else { "x".into() });
    assert_eq!(none.caption(Span::new(0, HOUR), 5, false), None);
    assert_eq!(Axis::clock().label(|_, _| "x".into()).caption(Span::new(0, HOUR), 5, false), None);
    let places = Axis::positions().write(|at, part| format!("{at} {part:?}"));
    assert_eq!(places.describe(Span::new(3, 5)), "3 Moment(1) – 4 Moment(1)");
    assert_eq!(places.caption(Span::new(0, 5), 5, false), None);
}
