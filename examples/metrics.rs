//! A monitoring dashboard: load, processes and messages of a live system. All data is made up.
//!
//!     cargo run --example metrics

mod looks;

use eframe::egui;
use looks::{Looks, noise};
use std::{
    collections::BTreeSet,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use viewr::{Card, Column, Page, Sort, Split, Status, Switch, TextInput, Theme};
use viewr_ops::{Axis, Extremes, Line, LineChart, Span, Stream, Threshold, TreeTable};

const SECOND: i128 = 1_000_000_000;
/// What was measured before the window opened, and the part of it that is followed, in seconds.
const RECORDED: i128 = 3600;
const FOLLOWED: i128 = 300;
/// The charts have the same space at the left, so that their times line up.
const SIDE: f32 = 78.0;
const CHART: f32 = 120.0;
const BUSY: f64 = 85.0;

/// What is measured each second.
struct Sample {
    at: i128,
    cpu: f64,
    memory: f64,
    received: f64,
    sent: f64,
}

struct Message {
    at: i128,
    service: &'static str,
    text: String,
    status: Option<Status>,
}

struct Process {
    id: u32,
    parent: u32,
    name: &'static str,
    cpu: f64,
    megabytes: f64,
}

struct App {
    looks: Looks,
    samples: Vec<Sample>,
    /// Kept beside the samples, so that a line over all of them stays quick to draw.
    extremes: [Extremes; 4],
    messages: Vec<Message>,
    processes: Vec<Process>,
    /// The processes from top to bottom, each with how deep it is.
    order: Vec<(usize, usize)>,
    sort: Option<Sort>,
    process: Option<u32>,
    closed: BTreeSet<u32>,
    message: Option<usize>,
    /// What is searched for in the messages.
    find: String,
    /// Whether the charts follow the newest samples.
    live: bool,
    shown: Option<Span>,
    moment: Option<i128>,
}

impl App {
    fn new(theme: &Theme) -> Self {
        let sort = Some(Sort { column: 2, descending: true });
        let mut app = Self {
            looks: Looks::new(theme),
            samples: Vec::new(),
            extremes: Default::default(),
            messages: Vec::new(),
            processes: processes(),
            order: Vec::new(),
            sort,
            process: None,
            closed: BTreeSet::new(),
            message: None,
            find: String::new(),
            live: true,
            shown: None,
            moment: None,
        };
        app.order();
        app
    }

    /// Measures what is due since the last frame.
    fn measure(&mut self, now: i128) {
        let from = self.samples.last().map_or(now / SECOND - RECORDED, |s| s.at / SECOND + 1);
        for second in from..=now / SECOND {
            let sample = sample(second);
            for (extremes, value) in self.extremes.iter_mut().zip([sample.cpu, sample.memory, sample.received, sample.sent]) {
                extremes.push(value);
            }
            self.messages.extend(message(second, sample.cpu));
            self.samples.push(sample);
        }
        for process in &mut self.processes {
            let busy = noise(u64::from(process.id) * 7919 + (now / SECOND) as u64 / 2);
            process.cpu = if process.megabytes > 200.0 { busy * 18.0 } else { busy * busy * 2.0 };
        }
    }

    /// Puts the processes in the chosen order, each below the one that started it.
    fn order(&mut self) {
        fn below(processes: &[Process], parent: u32, depth: usize, sort: Sort, out: &mut Vec<(usize, usize)>) {
            let mut children: Vec<_> = (0..processes.len()).filter(|i| processes[*i].parent == parent).collect();
            children.sort_by(|a, b| {
                let (a, b) = (&processes[*a], &processes[*b]);
                sort.order(match sort.column {
                    0 => a.name.cmp(b.name),
                    1 => a.cpu.total_cmp(&b.cpu),
                    _ => a.megabytes.total_cmp(&b.megabytes),
                })
            });
            for child in children {
                out.push((child, depth));
                below(processes, processes[child].id, depth + 1, sort, out);
            }
        }
        self.order.clear();
        let sort = self.sort.unwrap_or(Sort { column: 0, descending: false });
        below(&self.processes, 0, 0, sort, &mut self.order);
    }

    fn charts(&mut self, ui: &mut egui::Ui, now: i128) {
        let samples = &self.samples;
        let whole = Span::new(samples[0].at, now);
        if self.live {
            self.shown = Some(Span::new(now - FOLLOWED * SECOND, now));
        }
        let line = |name: &str, i: usize, value: fn(&Sample) -> f64| {
            Line::new(name, samples.len(), move |i| (samples[i].at, value(&samples[i]))).extremes(&self.extremes[i])
        };
        let load = [line("CPU", 0, |s| s.cpu), line("Memory", 1, |s| s.memory)];
        let network = [line("Received", 2, |s| s.received), line("Sent", 3, |s| s.sent)];
        let limit = [Threshold::new(BUSY, "busy").status(Status::Warn)];

        let load = LineChart::new(&load)
            .axis(Axis::clock())
            .whole(whole)
            .range(&mut self.shown)
            .select(&mut self.moment)
            .thresholds(&limit)
            .between(0.0, 100.0)
            .values(|v| format!("{v:.0} %"))
            .side(SIDE)
            .height(CHART)
            .name("Load")
            .show(ui);
        ui.add_space(8.0);
        let network = LineChart::new(&network)
            .axis(Axis::clock())
            .whole(whole)
            .range(&mut self.shown)
            .select(&mut self.moment)
            .values(|v| format!("{v:.1} MB/s"))
            .side(SIDE)
            .height(CHART)
            .name("Network")
            .show(ui);
        // The user looks at something else: that stays where it is.
        if load.moved || network.moved {
            self.live = false;
        }
    }

    fn processes(&mut self, ui: &mut egui::Ui) {
        let columns = [Column::new("Process"), Column::new("CPU").width(90.0).right(), Column::new("Memory").width(110.0).right()];
        let (processes, order) = (&self.processes, &self.order);
        let table = TreeTable::new(&columns, order.len(), |i| order[i].1)
            .key(|i| processes[order[i].0].id)
            .select(&mut self.process)
            .closed(&mut self.closed)
            .sort(&mut self.sort)
            .height(ui.available_height())
            .show(ui, |row| {
                let process = &processes[order[row.index()].0];
                row.text(process.name);
                row.text(format!("{:.1} %", process.cpu));
                row.text(format!("{:.0} MB", process.megabytes));
            });
        if table.sorted {
            self.order();
        }
    }

    fn messages(&mut self, ui: &mut egui::Ui) {
        let field = TextInput::new(&mut self.find).hint("Find, and Enter for the next").show(ui);
        if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !self.find.is_empty() {
            let (from, all) = (self.message.map_or(0, |i| i + 1), self.messages.len());
            let next = (from..all).chain(0..from).find(|i| self.messages[*i].text.contains(&self.find));
            // The list goes to the message that is chosen.
            self.message = next.or(self.message);
            field.request_focus();
        }
        let (messages, find) = (&self.messages, &self.find);
        Stream::new(messages.len(), |i| &messages[i].text)
            .at(Axis::clock(), |i| messages[i].at)
            .source(|i| messages[i].service)
            .status(|i| messages[i].status)
            .select(&mut self.message)
            .highlight(|i| messages[i].text.match_indices(find).map(|(at, found)| at..at + found.len()).collect())
            .height(ui.available_height())
            .name("Messages")
            .show(ui);
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos() as i128);
        self.measure(now);
        Page::new().show(ui, |ui| {
            ui.horizontal(|ui| {
                Switch::new(&mut self.live, "Follow the last 5 minutes").show(ui);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| self.looks.show(ui));
            });
            Card::new("System").show(ui, |ui| self.charts(ui, now));
            Split::columns("below").share(0.42).show(ui, |panes| {
                panes.pane(|ui| Card::new("Processes").show(ui, |ui| self.processes(ui)));
                panes.pane(|ui| Card::new("Messages").show(ui, |ui| self.messages(ui)));
            });
        });
        ui.request_repaint_after(Duration::from_millis(200));
    }
}

fn sample(second: i128) -> Sample {
    let (t, random) = (second as f64, |salt: u64| noise(second as u64 * 5 + salt));
    // Something heavy runs for a while every quarter of an hour.
    let heavy = if second.rem_euclid(900) < 70 { 48.0 } else { 0.0 };
    let wave = |length: f64| (t / length).sin();
    Sample {
        at: second * SECOND,
        cpu: (26.0 + 9.0 * wave(47.0) + 12.0 * random(0) + heavy).min(100.0),
        memory: 58.0 + 6.0 * wave(400.0) + heavy / 6.0 + random(1),
        received: 3.0 + 2.0 * wave(80.0) + 1.5 * random(2) + if random(3) > 0.985 { 14.0 } else { 0.0 },
        sent: 1.0 + 0.6 * wave(130.0) + 0.7 * random(4),
    }
}

/// What a service says in some seconds.
fn message(second: i128, cpu: f64) -> Option<Message> {
    let pick = noise(second as u64 * 31);
    let (service, text, status) = match (pick * 100.0) as u32 {
        _ if cpu > BUSY => ("scheduler", format!("load is at {cpu:.0} %, two jobs are waiting"), Some(Status::Warn)),
        0..12 => ("web", format!("GET /reports/{} 200 in {} ms", second % 97, 12 + second % 40), None),
        12..20 => ("database", format!("checkpoint complete, {} buffers written", 200 + second % 900), None),
        20..24 => ("backup", "snapshot finished".to_owned(), Some(Status::Ok)),
        24..26 => ("mail", "cannot reach the relay, trying again in 30 s".to_owned(), Some(Status::Error)),
        26..32 => ("scheduler", format!("job {} started", 4000 + second % 1000), None),
        _ => return None,
    };
    Some(Message { at: second * SECOND + (pick * 1e9) as i128, service, text, status })
}

fn processes() -> Vec<Process> {
    let list: [(u32, u32, &str, f64); 18] = [
        (1, 0, "init", 12.0),
        (210, 1, "web", 84.0),
        (211, 210, "web worker 1", 312.0),
        (212, 210, "web worker 2", 298.0),
        (213, 210, "web worker 3", 305.0),
        (300, 1, "database", 1480.0),
        (301, 300, "checkpointer", 96.0),
        (302, 300, "writer", 41.0),
        (303, 300, "connection from web", 220.0),
        (400, 1, "scheduler", 58.0),
        (431, 400, "report builder", 640.0),
        (432, 431, "compressor", 38.0),
        (500, 1, "mail", 27.0),
        (600, 1, "session", 18.0),
        (601, 600, "shell", 9.0),
        (644, 601, "editor", 412.0),
        (645, 644, "language server", 890.0),
        (700, 1, "backup", 74.0),
    ];
    list.into_iter().map(|(id, parent, name, megabytes)| Process { id, parent, name, cpu: 0.0, megabytes }).collect()
}

fn main() -> eframe::Result {
    looks::run("Metrics", [1200.0, 860.0], App::new)
}
