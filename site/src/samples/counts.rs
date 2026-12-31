use super::events::{Event, MINUTE, START};

/// How many events began in each minute of three hours.
pub fn counts(events: &[Event]) -> Vec<u32> {
    let mut counts = vec![0; 180];
    for event in events {
        counts[((event.span.start() - START) / MINUTE) as usize] += 1;
    }
    counts
}
