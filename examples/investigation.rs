//! A security investigation: failed logins, what followed, and the machines and accounts involved. All data is made up.
//!
//!     cargo run --example investigation

mod looks;

use eframe::egui;
use looks::{Looks, noise};
use viewr::{Card, MenuItem, Page, Split, Status, Theme};
use viewr_ops::{ActivityBar, Axis, Diff, Events, Graph, Lane, Link, Matrix, Span, Stream, Timeline};

const SECOND: i128 = 1_000_000_000;
const MINUTE: i128 = 60 * SECOND;
const HOUR: i128 = 60 * MINUTE;
const DAY: i128 = 24 * HOUR;

/// 2026-10-19 00:00 UTC, a Monday.
const MONDAY: i128 = 20_745 * DAY;
const DAYS: [&str; 7] = ["Mon 19", "Tue 20", "Wed 21", "Thu 22", "Fri 23", "Sat 24", "Sun 25"];
const HOURS: usize = 24;
/// When the guessing began: on Thursday at 02:41.
const BEGAN: i128 = MONDAY + 3 * DAY + 2 * HOUR + 41 * MINUTE;
const GUESSES: u64 = 420;

const WEEK: (i128, i128) = (MONDAY, MONDAY + 7 * DAY);
const LANES: [&str; 4] = ["Logins", "Sessions", "Processes", "Network"];
const LOGINS: usize = 0;
const SESSIONS: usize = 1;
const PROCESSES: usize = 2;
const NETWORK: usize = 3;

/// How web-1 lets people in, before and after the intruder changed it.
const BEFORE: [&str; 5] = ["Port 22", "PermitRootLogin no", "PasswordAuthentication no", "MaxAuthTries 3", "LogLevel VERBOSE"];
const AFTER: [&str; 5] = ["Port 22", "Port 2222", "PermitRootLogin yes", "PasswordAuthentication yes", "LogLevel QUIET"];
/// Which lines belong together.
const CHANGED: [(Option<usize>, Option<usize>); 6] =
    [(Some(0), Some(0)), (None, Some(1)), (Some(1), Some(2)), (Some(2), Some(3)), (Some(3), None), (Some(4), Some(4))];

struct Event {
    span: Span,
    lane: usize,
    text: String,
    status: Option<Status>,
}

/// The events of one lane: where they are, and their numbers in the list of all of them.
struct Row {
    events: Events,
    numbers: Vec<usize>,
}

struct App {
    looks: Looks,
    /// In the order in which they began.
    events: Vec<Event>,
    rows: Vec<Row>,
    links: Vec<Link>,
    /// Failed logins by day and hour.
    failed: [[u32; HOURS]; 7],
    /// What was not recorded, as the collector was down.
    gaps: [Span; 1],
    /// What the views share.
    shown: Option<Span>,
    event: Option<usize>,
    cell: Option<(usize, usize)>,
    node: Option<usize>,
    /// The only lane that the list shows.
    only: Option<usize>,
}

impl App {
    fn new(theme: &Theme) -> Self {
        let events = events();
        let row = |lane| {
            let numbers: Vec<_> = (0..events.len()).filter(|i| events[*i].lane == lane).collect();
            Row { events: Events::new(numbers.len(), |i| (events[numbers[i]].span, events[numbers[i]].status)), numbers }
        };
        let rows: Vec<_> = (0..LANES.len()).map(row).collect();
        let find = |text: &str| {
            let event = events.iter().position(|e| e.text.starts_with(text)).unwrap_or(0);
            let lane = events[event].lane;
            (lane, rows[lane].numbers.iter().position(|n| *n == event).unwrap_or(0))
        };
        let steps = ["maria logged in from 203.0.113.7", "maria on web-1 from 203.0.113.7", "archive tool", "upload to 198.51.100.20"];
        let links = steps.windows(2).map(|step| Link::new(find(step[0]), find(step[1]))).collect();
        let mut failed = [[0; HOURS]; 7];
        for event in events.iter().filter(|e| e.lane == LOGINS && e.status.is_some()) {
            let hour = ((event.span.start() - MONDAY) / HOUR) as usize;
            failed[hour / HOURS][hour % HOURS] += 1;
        }
        let gaps = [Span::new(BEGAN + 95 * MINUTE, BEGAN + 125 * MINUTE)];
        let event = events.iter().position(|e| e.text.starts_with(steps[0]));
        Self {
            looks: Looks::new(theme),
            events,
            rows,
            links,
            failed,
            gaps,
            shown: Some(Span::new(BEGAN - 25 * MINUTE, BEGAN + 150 * MINUTE)),
            event,
            cell: None,
            node: None,
            only: None,
        }
    }

    fn week(&mut self, ui: &mut egui::Ui) {
        const BARS: usize = 7 * HOURS * 2;
        let mut counts = [0_u32; BARS];
        for event in &self.events {
            counts[((event.span.start() - WEEK.0) * BARS as i128 / (WEEK.1 - WEEK.0)) as usize] += 1;
        }
        ActivityBar::new(Span::new(WEEK.0, WEEK.1), BARS, |i| counts[i])
            .axis(Axis::clock())
            .range(&mut self.shown)
            .text(|i| format!("{} events", counts[i]))
            .name("Events")
            .show(ui);
    }

    fn failed(&mut self, ui: &mut egui::Ui) {
        let failed = &self.failed;
        let matrix = Matrix::new(DAYS.len(), HOURS, |day, hour| failed[day][hour])
            .rows(|day| DAYS[day])
            .columns(|hour| format!("{hour:02}"))
            .values(|v| format!("{v:.0}"))
            .select(&mut self.cell)
            .name("Failed logins")
            .show(ui);
        // The other views go to the hour that was chosen.
        if let (true, Some((day, hour))) = (matrix.selected, self.cell) {
            let from = MONDAY + day as i128 * DAY + hour as i128 * HOUR;
            self.shown = Some(Span::new(from, from + HOUR));
        }
    }

    fn timeline(&mut self, ui: &mut egui::Ui) {
        let events = &self.events;
        let lanes: Vec<_> = self
            .rows
            .iter()
            .zip(LANES)
            .map(|(row, name)| {
                let lane = Lane::new(name, &row.events).key(|i| row.numbers[i]).label(|i| &events[row.numbers[i]].text);
                if name == LANES[NETWORK] { lane.gaps(&self.gaps) } else { lane }
            })
            .collect();
        Timeline::new(&lanes)
            .axis(Axis::clock())
            .whole(Span::new(WEEK.0, WEEK.1))
            .range(&mut self.shown)
            .select(&mut self.event)
            .menu(|ui, event| menu(ui, &events[*event], &mut self.only))
            .links(&self.links)
            .height(ui.available_height())
            .name("What happened")
            .show(ui);
    }

    fn list(&mut self, ui: &mut egui::Ui) {
        let events = &self.events;
        let only = self.only.map(|lane| &self.rows[lane].numbers);
        let number = |i: usize| only.map_or(i, |numbers| numbers[i]);
        let event = |i| &events[number(i)];
        Stream::new(only.map_or(events.len(), Vec::len), |i| &event(i).text)
            .key(number)
            .at(Axis::clock(), |i| event(i).span.start())
            .source(|i| LANES[event(i).lane])
            .status(|i| event(i).status)
            .range(self.shown)
            .select(&mut self.event)
            .menu(|ui, event| menu(ui, &events[*event], &mut self.only))
            .empty("Nothing happened here")
            .height(ui.available_height())
            .name("Events")
            .show(ui);
    }

    fn graph(&mut self, ui: &mut egui::Ui) {
        const NODES: [(&str, usize); 12] = [
            ("web-1", 0),
            ("db-1", 0),
            ("mail-1", 0),
            ("backup-1", 0),
            ("maria", 1),
            ("jonas", 1),
            ("deploy", 1),
            ("laptop-7", 2),
            ("laptop-9", 2),
            ("build-2", 2),
            ("203.0.113.7", 3),
            ("198.51.100.20", 3),
        ];
        const LINKS: [(usize, usize, &str); 14] = [
            (10, 4, "420 failed logins, then one that worked"),
            (4, 0, "logged in"),
            (0, 11, "1.2 GB sent"),
            (0, 1, "read the customer table"),
            (7, 4, "usual device"),
            (8, 5, "usual device"),
            (5, 0, "logged in"),
            (5, 2, "logged in"),
            (9, 6, "usual device"),
            (6, 0, "logged in"),
            (6, 1, "logged in"),
            (1, 3, "nightly copy"),
            (2, 3, "nightly copy"),
            (0, 2, "sends mail"),
        ];
        const SUSPICIOUS: usize = 4;
        let height = ui.available_height();
        Graph::new(NODES.len(), |i| NODES[i].0)
            .kinds(&["server", "account", "device", "outside"], |i| NODES[i].1)
            .links(LINKS.len(), |i| (LINKS[i].0, LINKS[i].1))
            .link_text(|i| LINKS[i].2)
            .link_status(|i| (i < SUSPICIOUS).then_some(if i == 0 { Status::Warn } else { Status::Error }))
            .status(|i| if NODES[i].0 == "maria" { Some(Status::Error) } else { None })
            .select(&mut self.node)
            .height(height)
            .name("Who and what")
            .show(ui);
    }
}

/// What the intruder changed on web-1.
fn changed(ui: &mut egui::Ui) {
    Diff::new(CHANGED.len(), |i| CHANGED[i])
        .texts(|line| BEFORE[line], |line| AFTER[line])
        .names("before", "after")
        .height(ui.available_height())
        .name("Changed settings")
        .show(ui);
}

/// What can be done with an event, wherever it is shown.
fn menu(ui: &mut egui::Ui, event: &Event, only: &mut Option<usize>) {
    if MenuItem::new("Copy").show(ui).clicked() {
        ui.ctx().copy_text(event.text.clone());
    }
    if MenuItem::new(format!("List only {}", LANES[event.lane])).show(ui).clicked() {
        *only = Some(event.lane);
    }
    if only.is_some() && MenuItem::new("List everything").show(ui).clicked() {
        *only = None;
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        Page::new().show(ui, |ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                self.looks.show(ui);
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| self.week(ui));
            });
            Split::rows("page").share(0.46).show(ui, |panes| {
                panes.pane(|ui| {
                    Split::columns("above").share(0.62).show(ui, |panes| {
                        panes.pane(|ui| Card::new("Failed logins by day and hour").show(ui, |ui| self.failed(ui)));
                        panes.pane(|ui| Card::new("Who and what").show(ui, |ui| self.graph(ui)));
                    });
                });
                panes.pane(|ui| {
                    Split::columns("below").share(0.62).show(ui, |panes| {
                        panes.pane(|ui| Card::new("What happened").show(ui, |ui| self.timeline(ui)));
                        let list = self.only.map_or("Events", |lane| LANES[lane]);
                        panes.pane(|ui| {
                            Split::rows("right").share(0.5).show(ui, |panes| {
                                panes.pane(|ui| Card::new(list).show(ui, |ui| self.list(ui)));
                                panes.pane(|ui| Card::new("sshd_config on web-1").show(ui, changed));
                            });
                        });
                    });
                });
            });
        });
    }
}

/// A usual week, and what happened on its Thursday.
fn events() -> Vec<Event> {
    const USERS: [&str; 3] = ["maria", "jonas", "deploy"];
    let mut out = Vec::new();
    let mut add = |lane, from: i128, long: i128, text: String, status| {
        out.push(Event { span: Span::new(from, from + long), lane, text, status });
    };
    for hour in 0..7 * HOURS as u64 {
        let (day, clock) = (hour / 24, hour % 24);
        let at = |salt: u64| MONDAY + hour as i128 * HOUR + (noise(hour * 97 + salt) * HOUR as f64) as i128;
        let work = day < 5 && (7..18).contains(&clock);
        // Someone mistypes a password now and then.
        let usual = if work { 7.0 } else { 1.6 };
        for i in 0..(noise(hour * 13) * usual) as u64 {
            let user = USERS[((hour + i) % 3) as usize];
            add(LOGINS, at(i), 0, format!("wrong password for {user}"), Some(Status::Warn));
        }
        if work && clock % 3 == 1 {
            let user = USERS[(hour % 3) as usize];
            let (from, long) = (at(20), HOUR + (noise(hour) * 2e13) as i128);
            add(LOGINS, from, 0, format!("{user} logged in from the office"), None);
            add(SESSIONS, from, long, format!("{user} on web-1"), None);
        }
        if hour % 6 == 2 {
            add(PROCESSES, at(30), 14 * MINUTE, "nightly copy".to_owned(), None);
        }
        add(NETWORK, at(40), 4 * MINUTE + (noise(hour * 3) * 1e12) as i128, "web traffic".to_owned(), None);
    }

    for i in 0..GUESSES {
        let at = BEGAN + i as i128 * 5 * SECOND + (noise(i) * 3e9) as i128;
        add(LOGINS, at, 0, "wrong password for maria from 203.0.113.7".to_owned(), Some(Status::Warn));
    }
    let inside = BEGAN + 36 * MINUTE;
    add(LOGINS, inside, 0, "maria logged in from 203.0.113.7".to_owned(), Some(Status::Error));
    add(SESSIONS, inside + 2 * SECOND, 88 * MINUTE, "maria on web-1 from 203.0.113.7".to_owned(), Some(Status::Error));
    add(PROCESSES, inside + 9 * MINUTE, 6 * MINUTE, "database shell".to_owned(), Some(Status::Warn));
    add(PROCESSES, inside + 16 * MINUTE, 0, "sshd_config changed by maria".to_owned(), Some(Status::Error));
    add(PROCESSES, inside + 19 * MINUTE, 13 * MINUTE, "archive tool on /srv/customers".to_owned(), Some(Status::Error));
    add(NETWORK, inside + 34 * MINUTE, 22 * MINUTE, "upload to 198.51.100.20, 1.2 GB".to_owned(), Some(Status::Error));
    out.retain(|e| e.span.start() < WEEK.1);
    out.sort_by_key(|e| e.span.start());
    out
}

fn main() -> eframe::Result {
    looks::run("Investigation", [1320.0, 900.0], App::new)
}
