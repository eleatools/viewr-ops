use viewr::Status;

pub const PARTICIPANTS: [&str; 4] = ["browser", "web-1", "accounts", "database"];

pub struct Call {
    /// From which participant to which, by their places in `PARTICIPANTS`.
    pub ends: (usize, usize),
    pub at: i128,
    pub text: &'static str,
    pub status: Option<Status>,
}

/// Made-up calls between services: logins, of which one is slow and one fails.
pub fn calls() -> Vec<Call> {
    const MILLISECOND: i128 = 1_000_000;
    // 2026-10-22 02:14 UTC, in nanoseconds since 1970.
    const START: i128 = 1_792_635_240_000 * MILLISECOND;
    let (warn, error) = (Some(Status::Warn), Some(Status::Error));
    let login = [
        (0, 1, 0, "POST /login", None),
        (1, 2, 4, "check the password of maria", None),
        (2, 3, 6, "SELECT the account", None),
        (3, 2, 9, "1 row", None),
        (2, 2, 88, "hash the password", None),
        (2, 1, 91, "it is right", Some(Status::Ok)),
        (1, 0, 94, "200, with a session", None),
        (0, 1, 310, "GET /reports", None),
        (1, 3, 316, "SELECT all reports, with their authors and the last change of each", None),
        (3, 1, 2740, "4 812 rows, after 2.4 s", warn),
        (1, 0, 2760, "200", None),
        (0, 1, 5200, "POST /login", None),
        (1, 2, 5203, "check the password of jonas", None),
        (2, 3, 5206, "SELECT the account", None),
        (3, 2, 5210, "too many connections", error),
        (2, 1, 5212, "503", error),
        (1, 1, 5214, "wait, then try again", None),
        (1, 0, 5716, "503, try again later", error),
    ];
    let call = |(from, to, after, text, status)| Call { ends: (from, to), at: START + after * MILLISECOND, text, status };
    login.map(call).into()
}
