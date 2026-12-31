use viewr::Status;

pub struct Message {
    pub at: i128,
    pub service: &'static str,
    pub text: String,
    pub status: Option<Status>,
}

/// A made-up message, by its number.
pub fn message(i: usize) -> Message {
    let (service, text, status) = match i * 7919 % 23 {
        0 => ("mail", "cannot reach the relay, trying again".to_string(), Some(Status::Error)),
        1 | 2 => ("web", format!("GET /export took {} ms", 900 + i % 700), Some(Status::Warn)),
        3 => ("backup", "snapshot finished".to_string(), Some(Status::Ok)),
        4..9 => ("database", format!("checkpoint complete, {} buffers", 200 + i % 900), None),
        _ => ("web", format!("GET /reports/{} 200 in {} ms", i % 97, 12 + i % 40), None),
    };
    // From 2026-10-22 02:00 UTC on, in nanoseconds since 1970.
    let at = 1_792_634_400_000_000_000 + i as i128 * 730_000_000;
    Message { at, service, text, status }
}
