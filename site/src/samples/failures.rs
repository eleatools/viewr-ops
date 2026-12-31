pub const DAYS: [&str; 7] = ["Mon 19", "Tue 20", "Wed 21", "Thu 22", "Fri 23", "Sat 24", "Sun 25"];

/// Made-up failed logins by day and hour. Most are in working hours, and many in one night.
pub fn failures() -> Vec<[u32; 24]> {
    let mut failures = vec![[0; 24]; DAYS.len()];
    for (day, hours) in failures.iter_mut().enumerate() {
        for (hour, count) in hours.iter_mut().enumerate() {
            let most = if day < 5 && (7..19).contains(&hour) { 7 } else { 2 };
            *count = ((day * 31 + hour * 17) % 13 % most) as u32;
        }
    }
    (failures[3][2], failures[3][3]) = (228, 194);
    failures
}
