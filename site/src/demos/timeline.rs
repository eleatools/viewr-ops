use super::{Changes, Demo, Height, Own, STILL, TOOLTIPS, clock, clock_code, clock_option};
use crate::{
    code::{Chain, function, with},
    samples::events::{Event, LANES, MINUTE, Row, START, events, rows},
};
use viewr::{MenuItem, Status, Switch, egui::Ui, notify};
use viewr_ops::{Lane, Link, Span, Timeline};

const MENU: &str = "|ui, event| {
            if MenuItem::new(\"Copy\").show(ui).clicked() {
                ui.ctx().copy_text(events[*event].text.into());
            }
        }";

pub struct TimelineDemo {
    events: Vec<Event>,
    rows: Vec<Row>,
    ahead: bool,
    links: bool,
    gaps: bool,
    selects: bool,
    chosen: Option<usize>,
    menu: bool,
    ranges: bool,
    shown: Option<Span>,
    height: Height,
    changes: Changes,
    own: Own,
}

impl Default for TimelineDemo {
    fn default() -> Self {
        let events = events();
        Self {
            rows: rows(&events),
            events,
            ahead: false,
            links: true,
            gaps: true,
            selects: true,
            chosen: None,
            menu: true,
            ranges: false,
            shown: None,
            height: Height { on: false, points: 160.0 },
            changes: Changes::default(),
            own: Own::default(),
        }
    }
}

const GAPS: &str = "    // Nothing was recorded for half an hour.
    let gaps = [Span::new(START + 135 * MINUTE, START + 165 * MINUTE)];\n";
const LINKS: &str = "    // From the login to the upload: each is a lane, and the place of an event in it.
    let links = [
        Link::new((0, 37), (1, 0)),
        Link::new((1, 0), (2, 1)),
        Link::new((2, 1), (2, 2)),
        Link::new((2, 2), (3, 2)),
    ];\n";

impl Demo for TimelineDemo {
    fn show(&mut self, ui: &mut Ui) -> String {
        let (events, gaps) = (&self.events, [Span::new(START + 135 * MINUTE, START + 165 * MINUTE)]);
        let links = [((0, 37), (1, 0)), ((1, 0), (2, 1)), ((2, 1), (2, 2)), ((2, 2), (3, 2))].map(|(from, to)| Link::new(from, to));
        let lanes: Vec<Lane<'_, usize>> = self
            .rows
            .iter()
            .zip(LANES)
            .map(|(row, name)| {
                let lane = Lane::new(name, &row.events).key(|i| row.numbers[i]).label(|i| events[row.numbers[i]].text);
                let lane = if self.gaps { lane.gaps(&gaps) } else { lane };
                if self.changes.tooltips { lane.tooltip(|i| format!("What happened: {}", events[row.numbers[i]].text)) } else { lane }
            })
            .collect();
        let mut timeline = Timeline::new(&lanes);
        let mut code = Chain::new("Timeline::new(&lanes)");
        with!(timeline, code;
            true => axis(clock(self.ahead) => clock_code(self.ahead));
            self.ranges => range(&mut self.shown => "shown");
            self.selects => select(&mut self.chosen => "chosen");
            self.menu => menu(|ui, event| {
                if MenuItem::new("Copy").show(ui).clicked() {
                    ui.ctx().copy_text(events[*event].text.into());
                }
            } => MENU);
            self.links => links(&links => "&links");
            self.height.on => height(self.height.points);
            self.changes.sizes => sizes(|s| (s.row, s.bar) = (34.0, 24.0) => "|s| (s.row, s.bar) = (34.0, 24.0)");
            self.changes.controls => controls(|c| (c.drag, c.zoom) = (false, false) => "|c| (c.drag, c.zoom) = (false, false)");
        );
        own!(timeline, code, self.own);
        if let Some(event) = timeline.show(ui).opened {
            notify(ui.ctx(), Status::Info, format!("Opened: {}", events[event].text));
        }

        let mut body = if self.gaps { GAPS.to_string() } else { String::new() };
        body += LANES_CODE;
        body += if self.gaps { "                .gaps(&gaps)\n" } else { "" };
        if self.changes.tooltips {
            body += "                .tooltip(|i| format!(\"What happened: {}\", events[row.numbers[i]].text))\n";
        }
        body += "        })\n        .collect();\n";
        body += if self.links { LINKS } else { "" };
        if self.selects {
            body += &code.statement(4, "let timeline = ", ".show(ui)", ";");
            body += "    if let Some(event) = timeline.opened {\n        // Double-clicked, or Enter was pressed.\n";
            body += "        println!(\"{}\", events[event].text);\n    }\n";
        } else {
            body += &code.statement(4, "", ".show(ui)", ";");
        }
        let mut parameters = vec!["ui: &mut egui::Ui", "events: &[Event]", "rows: &[Row]"];
        if self.ranges {
            parameters.push("shown: &mut Option<Span>");
        }
        if self.selects {
            parameters.push("chosen: &mut Option<usize>");
        }
        function(&samples!("events"), "draw", &parameters, &body)
    }

    fn options(&mut self, ui: &mut Ui) {
        Switch::new(&mut self.links, "Links").show(ui);
        Switch::new(&mut self.gaps, "A gap in the data").show(ui);
        Switch::new(&mut self.selects, "Can choose an event").show(ui);
        Switch::new(&mut self.ranges, "The app keeps the range").show(ui);
        clock_option(ui, &mut self.ahead);
        Switch::new(&mut self.menu, "A menu on right-click").show(ui);
        self.changes.options(ui, ["Higher bars", "", TOOLTIPS, STILL]);
        self.height.option(ui, 100.0..=400.0);
        self.own.options(ui);
    }
}

/// How the lanes are made, up to what only some of them have.
const LANES_CODE: &str = "    let lanes: Vec<Lane<'_, usize>> = rows
        .iter()
        .zip(LANES)
        .map(|(row, name)| {
            Lane::new(name, &row.events)
                .key(|i| row.numbers[i])
                .label(|i| events[row.numbers[i]].text)\n";

#[cfg(test)]
impl TimelineDemo {
    pub fn all() -> Vec<Self> {
        super::each(8, |on| Self {
            links: on(0),
            gaps: on(1),
            selects: on(2),
            ranges: on(3),
            ahead: on(4),
            height: Height { on: on(5), points: 160.0 },
            changes: Changes::all(on(6)),
            own: Own::some(on(6)),
            menu: on(7),
            ..Self::default()
        })
    }
}
