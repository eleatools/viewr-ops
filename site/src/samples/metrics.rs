pub const SECOND: i128 = 1_000_000_000;

pub struct Sample {
    pub at: i128,
    pub cpu: f64,
    pub memory: f64,
}

/// A made-up sample for each second. The processor was not measured for a while.
pub fn sample(second: i128) -> Sample {
    let wave = |length: f64| (second as f64 / length).sin();
    let busy = if second % 900 < 70 { 45.0 } else { 0.0 };
    let missing = (3380..3410).contains(&(second % 3600));
    Sample {
        // From 2026-10-22 02:00 UTC on, in nanoseconds since 1970.
        at: (1_792_634_400 + second) * SECOND,
        cpu: if missing { f64::NAN } else { 30.0 + 9.0 * wave(47.0) + 5.0 * wave(1.7) + busy },
        memory: 58.0 + 6.0 * wave(400.0) + busy / 6.0,
    }
}
