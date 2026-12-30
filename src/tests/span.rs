use super::*;

/// The start of 2026 in nanoseconds, as far from 0 as moments of today are.
const NOW: i128 = 1_767_225_600 * SECOND;

#[test]
fn a_span_can_hold_every_address_and_is_never_the_wrong_way_round() {
    let memory = Span::from(0..=u64::MAX);
    assert_eq!((memory.len(), memory.end()), (1 << 64, 1 << 64));
    assert!(memory.contains(u64::MAX.into()) && !memory.contains(1 << 64));
    assert_eq!(Span::new(9, 3), Span::new(3, 9));
    assert_eq!(Span::from(i128::MIN..=i128::MAX).len(), u128::MAX, "there is no room for one more");
    assert!(Span::new(5, 5).is_empty() && !Span::new(5, 5).contains(5));
}

#[test]
fn a_nanosecond_and_an_address_are_told_apart_wherever_they_are() {
    for start in [0, NOW, i128::from(u64::MAX) - 10, i128::MIN, i128::MAX - 10] {
        let scale = Scale { span: Span::new(start, start + 10), left: 0.0, right: 1000.0 };
        for i in 0..=10 {
            assert!((scale.x(start + i) - 100.0 * i as f32).abs() < 0.01, "{start} {i}");
            assert_eq!(scale.value(100.0 * i as f32), start + i);
        }
    }
}

#[test]
fn zooming_keeps_the_place_under_the_pointer_and_stays_inside() {
    let whole = Span::new(NOW, NOW + DAY);
    let about = NOW + 6 * HOUR;
    let mut range = None;
    for _ in 0..200 {
        let before: Span = range.unwrap_or(whole);
        range = zoom::zoomed(before, about, 1.3, whole);
        let after = range.unwrap();
        assert!(after.len() < before.len() || before.len() == 10, "{before:?} {after:?}");
        assert!(whole.covers(after) && after.start() <= about && about <= after.end());
    }
    assert_eq!(range.unwrap().len(), 10, "down to a few nanoseconds");
    for _ in 0..300 {
        range = range.and_then(|r| zoom::zoomed(r, about, 0.8, whole));
    }
    assert_eq!(range, None, "all the way out is everything");
}

#[test]
fn a_range_shorter_than_zooming_goes_is_left_alone() {
    let whole = Span::new(0, 100);
    assert_eq!(zoom::zoomed(Span::new(4, 7), 5, 2.0, whole), Some(Span::new(4, 7)));
    assert_eq!(zoom::moved(Span::new(4, 7), 99, whole), Some(Span::new(97, 100)), "held at the end");
    assert_eq!(zoom::moved(Span::new(4, 7), -5, whole), Some(Span::new(0, 3)), "and at the start");
}
