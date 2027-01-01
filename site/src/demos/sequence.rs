use super::{ACCENT, Changes, Demo, Height, Live, Own, TOOLTIPS, WALKS, WALKS_CODE, clock, clock_code, clock_option, walks};
use crate::{
    code::{Chain, function, with},
    samples::calls::{Call, PARTICIPANTS, calls},
};
use viewr::{MenuItem, Status, Switch, egui::Ui, notify};
use viewr_ops::Sequence;

/// How long there is between two rounds of the same calls, in nanoseconds.
const ROUND: i128 = 6_000_000_000;

const MENU: &str = "|ui, call| {
            if MenuItem::new(\"Copy\").show(ui).clicked() {
                ui.ctx().copy_text(calls[*call].text.into());
            }
        }";

/// The call after these, which go round.
fn next(all: &[Call]) -> Call {
    let round = calls();
    let (i, rounds) = (all.len() % round.len(), (all.len() / round.len()) as i128);
    Call { at: round[i].at + rounds * ROUND, ..round[i] }
}

pub struct SequenceDemo {
    calls: Vec<Call>,
    labels: bool,
    times: bool,
    ahead: bool,
    statuses: bool,
    selects: bool,
    chosen: Option<usize>,
    live: Live,
    follow: bool,
    menu: bool,
    height: Height,
    changes: Changes,
    own: Own,
}

impl Default for SequenceDemo {
    fn default() -> Self {
        Self {
            calls: calls(),
            labels: true,
            times: true,
            ahead: false,
            statuses: true,
            selects: true,
            chosen: None,
            live: Live::new(false),
            follow: true,
            menu: true,
            height: Height { on: true, points: 460.0 },
            changes: Changes::default(),
            own: Own::default(),
        }
    }
}

impl Demo for SequenceDemo {
    fn show(&mut self, ui: &mut Ui) -> String {
        if self.live.comes(ui) {
            self.calls.push(next(&self.calls));
        }
        let calls = &self.calls;
        let mut sequence = Sequence::new(&PARTICIPANTS, calls.len(), |i| calls[i].ends);
        let mut code = Chain::new("Sequence::new(&PARTICIPANTS, calls.len(), |i| calls[i].ends)");
        with!(sequence, code;
            self.labels => label(|i| calls[i].text => "|i| calls[i].text");
            self.times => at(clock(self.ahead) => clock_code(self.ahead), |i| calls[i].at => "|i| calls[i].at");
            self.statuses => status(|i| calls[i].status => "|i| calls[i].status");
            self.selects => select(&mut self.chosen => "chosen");
            self.live.on => follow(&mut self.follow => "follow");
            self.menu => menu(|ui, call| {
                if MenuItem::new("Copy").show(ui).clicked() {
                    ui.ctx().copy_text(calls[*call].text.into());
                }
            } => MENU);
            self.height.on => height(self.height.points);
            self.changes.sizes => sizes(|s| (s.participant, s.arrow) = (240.0, 12.0) => "|s| (s.participant, s.arrow) = (240.0, 12.0)");
            self.changes.colors => color(
                |i| (calls[i].ends.0 == 0).then_some(ACCENT) => "|i| (calls[i].ends.0 == 0).then_some(Color32::from_rgb(214, 112, 48))"
            );
            self.changes.tooltips => tooltip(|i| format!("Call {i}: {}", calls[i].text) => "|i| format!(\"Call {i}: {}\", calls[i].text)");
            self.changes.controls => controls(walks => WALKS_CODE);
        );
        own!(sequence, code, self.own);
        if let Some(call) = sequence.show(ui).opened {
            notify(ui.ctx(), Status::Info, format!("Opened: {}", calls[call].text));
        }

        let mut parameters = vec!["ui: &mut egui::Ui", "calls: &[Call]"];
        if self.live.on {
            parameters.push("follow: &mut bool");
        }
        let body = if self.selects {
            parameters.push("chosen: &mut Option<usize>");
            code.statement(4, "let sequence = ", ".show(ui)", ";")
                + "    if let Some(call) = sequence.opened {\n        // Double-clicked, or Enter was pressed.\n"
                + "        println!(\"{}\", calls[call].text);\n    }\n"
        } else {
            code.statement(4, "", ".show(ui)", ";")
        };
        function(&samples!("calls"), "draw", &parameters, &body)
    }

    fn options(&mut self, ui: &mut Ui) {
        Switch::new(&mut self.live.on, "New calls keep coming").show(ui);
        Switch::new(&mut self.labels, "Labels").show(ui);
        Switch::new(&mut self.times, "Times").show(ui);
        if self.times {
            clock_option(ui, &mut self.ahead);
        }
        Switch::new(&mut self.statuses, "Statuses").show(ui);
        Switch::new(&mut self.selects, "Can choose a message").show(ui);
        Switch::new(&mut self.menu, "A menu on right-click").show(ui);
        self.changes.options(ui, ["Wider, with larger arrows", "The browser in orange", TOOLTIPS, WALKS]);
        self.height.option(ui, 120.0..=600.0);
        self.own.options(ui);
    }
}

#[cfg(test)]
impl SequenceDemo {
    pub fn all() -> Vec<Self> {
        super::each(9, |on| Self {
            labels: on(0),
            times: on(1),
            ahead: on(2),
            statuses: on(3),
            selects: on(4),
            menu: on(5),
            live: Live::new(on(8)),
            height: Height { on: on(6), points: 460.0 },
            changes: Changes::all(on(7)),
            own: Own::some(on(7)),
            ..Self::default()
        })
    }
}
