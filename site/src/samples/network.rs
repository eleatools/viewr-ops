use viewr::Status;

pub const KINDS: [&str; 4] = ["server", "account", "device", "outside"];
/// Made-up nodes: their names, and their places in `KINDS`.
pub const NODES: [(&str, usize); 10] = [
    ("web-1", 0),
    ("db-1", 0),
    ("mail-1", 0),
    ("backup-1", 0),
    ("maria", 1),
    ("jonas", 1),
    ("laptop-7", 2),
    ("laptop-9", 2),
    ("203.0.113.7", 3),
    ("198.51.100.20", 3),
];
/// From which node to which, what for, and how serious that is.
pub const LINKS: [(usize, usize, &str, Option<Status>); 11] = [
    (8, 4, "420 failed logins, then one that worked", Some(Status::Warn)),
    (4, 0, "logged in", Some(Status::Error)),
    (0, 9, "1.2 GB sent", Some(Status::Error)),
    (0, 1, "read the customer table", Some(Status::Error)),
    (6, 4, "usual device", None),
    (7, 5, "usual device", None),
    (5, 0, "logged in", None),
    (5, 2, "logged in", None),
    (1, 3, "nightly copy", None),
    (2, 3, "nightly copy", None),
    (0, 2, "sends mail", None),
];
