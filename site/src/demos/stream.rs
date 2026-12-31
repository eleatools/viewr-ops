use super::{ACCENT, Changes, Demo, Height, Own, TOOLTIPS, WALKS, WALKS_CODE, clock, clock_code, clock_option, walks};
use crate::{
    code::{Chain, function, with},
    samples::logs::{Message, message},
};
use std::time::Duration;
use viewr::{MenuItem, Switch, TextInput, egui::Ui};
use viewr_ops::Stream;

const RECORDED: usize = 5000;
/// How long there is between two new lines, in seconds.
const PAUSE: f64 = 0.7;

const FOUND: &str = "|i| {
            let found = messages[i].text.match_indices(find);
            found.map(|(at, text)| at..at + text.len()).collect()
        }";
const MENU: &str = "|ui, line| {
            if MenuItem::new(\"Copy\").show(ui).clicked() {
                ui.ctx().copy_text(messages[*line].text.clone());
            }
        }";

pub struct StreamDemo {
    messages: Vec<Message>,
    /// When the last line came, in seconds.
    last: f64,
    live: bool,
    times: bool,
    ahead: bool,
    sources: bool,
    statuses: bool,
    selects: bool,
    chosen: Option<usize>,
    menu: bool,
    searches: bool,
    find: String,
    height: Height,
    changes: Changes,
    own: Own,
}

impl Default for StreamDemo {
    fn default() -> Self {
        Self {
            messages: (0..RECORDED).map(message).collect(),
            last: 0.0,
            live: true,
            times: true,
            ahead: false,
            sources: true,
            statuses: true,
            selects: true,
            chosen: None,
            menu: true,
            searches: true,
            find: "reports".into(),
            height: Height { on: true, points: 300.0 },
            changes: Changes::default(),
            own: Own::default(),
        }
    }
}

impl Demo for StreamDemo {
    fn show(&mut self, ui: &mut Ui) -> String {
        if self.live {
            let now = ui.input(|i| i.time);
            if now - self.last >= PAUSE {
                self.messages.push(message(self.messages.len()));
                self.last = now;
            }
            ui.ctx().request_repaint_after(Duration::from_secs_f64(PAUSE));
        }
        let (messages, find) = (&self.messages, &self.find);
        let mut stream = Stream::new(messages.len(), |i| &messages[i].text);
        let mut code = Chain::new("Stream::new(messages.len(), |i| &messages[i].text)");
        with!(stream, code;
            self.times => at(clock(self.ahead) => clock_code(self.ahead), |i| messages[i].at => "|i| messages[i].at");
            self.sources => source(|i| messages[i].service => "|i| messages[i].service");
            self.statuses => status(|i| messages[i].status => "|i| messages[i].status");
            self.selects => select(&mut self.chosen => "chosen");
            self.searches => highlight(|i| messages[i].text.match_indices(find).map(|(at, text)| at..at + text.len()).collect() => FOUND);
            self.menu => menu(|ui, line| {
                if MenuItem::new("Copy").show(ui).clicked() {
                    ui.ctx().copy_text(messages[*line].text.clone());
                }
            } => MENU);
            self.height.on => height(self.height.points);
            self.changes.sizes => sizes(|s| (s.line_gap, s.between) = (12.0, 30.0) => "|s| (s.line_gap, s.between) = (12.0, 30.0)");
            self.changes.colors => color(|i| (messages[i].service == "database").then_some(ACCENT) => "|i| (messages[i].service == \"database\").then_some(Color32::from_rgb(214, 112, 48))");
            self.changes.tooltips => tooltip(|i| format!("{}: {}", messages[i].service, messages[i].text) => "|i| format!(\"{}: {}\", messages[i].service, messages[i].text)");
            self.changes.controls => controls(walks => WALKS_CODE);
        );
        own!(stream, code, self.own);
        stream.show(ui);

        let mut parameters = vec!["ui: &mut egui::Ui", "messages: &[Message]"];
        if self.searches {
            parameters.push("find: &str");
        }
        if self.selects {
            parameters.push("chosen: &mut Option<usize>");
        }
        function(&samples!("logs"), "draw", &parameters, &code.statement(4, "", ".show(ui)", ";"))
    }

    fn options(&mut self, ui: &mut Ui) {
        Switch::new(&mut self.live, "New lines keep coming").show(ui);
        Switch::new(&mut self.times, "Times").show(ui);
        if self.times {
            clock_option(ui, &mut self.ahead);
        }
        Switch::new(&mut self.sources, "Sources").show(ui);
        Switch::new(&mut self.statuses, "Statuses").show(ui);
        Switch::new(&mut self.selects, "Can choose a line").show(ui);
        Switch::new(&mut self.menu, "A menu on right-click").show(ui);
        Switch::new(&mut self.searches, "Highlighted text").show(ui);
        if self.searches {
            TextInput::new(&mut self.find).hint("Find").show(ui);
        }
        self.changes.options(ui, ["More space", "The database in orange", TOOLTIPS, WALKS]);
        self.height.option(ui, 120.0..=500.0);
        self.own.options(ui);
    }
}

#[cfg(test)]
impl StreamDemo {
    pub fn all() -> Vec<Self> {
        super::each(9, |on| Self {
            messages: (0..20).map(message).collect(),
            times: on(0),
            ahead: on(1),
            sources: on(2),
            statuses: on(3),
            selects: on(4),
            height: Height { on: on(5), points: 300.0 },
            changes: Changes::all(on(6)),
            own: Own::some(on(6)),
            menu: on(7),
            searches: on(8),
            ..Self::default()
        })
    }
}
