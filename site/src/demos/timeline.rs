use super::{Changes, Demo, Height, Own, STILL, TOOLTIPS, clock, clock_code, clock_option};
use crate::{
    code::{Chain, function, with},
    samples::{
        events::{self, MINUTE, START},
        requests,
    },
};
use viewr::{MenuItem, Status, Switch, egui::Ui, notify};
use viewr_ops::{Events, Lane, Link, Span, Timeline};

const MENU: &str = "|ui, event| {
            if MenuItem::new(\"Copy\").show(ui).clicked() {
                ui.ctx().copy_text(events[*event].text.into());
            }
        }";

/// The events of a sample: what each was, and the name of each lane with the numbers of its events and when they were.
struct Sample {
    texts: Vec<&'static str>,
    lanes: Vec<(&'static str, Vec<usize>, Events)>,
}

impl Sample {
    fn new(nested: bool) -> Self {
        // The two have the same names, so that the code that draws them is the same.
        macro_rules! sample {
            ($from:ident) => {{
                let all = $from::events();
                let rows = $from::rows(&all).into_iter().zip($from::LANES);
                Self { texts: all.iter().map(|e| e.text).collect(), lanes: rows.map(|(r, name)| (name, r.numbers, r.events)).collect() }
            }};
        }
        if nested { sample!(requests) } else { sample!(events) }
    }
}

pub struct TimelineDemo {
    nested: bool,
    sample: Sample,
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
        Self {
            nested: false,
            sample: Sample::new(false),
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
        let (texts, gaps) = (&self.sample.texts, [Span::new(START + 135 * MINUTE, START + 165 * MINUTE)]);
        let links = [((0, 37), (1, 0)), ((1, 0), (2, 1)), ((2, 1), (2, 2)), ((2, 2), (3, 2))].map(|(from, to)| Link::new(from, to));
        // These are about the other events.
        let (has_gaps, has_links) = (self.gaps && !self.nested, self.links && !self.nested);
        let lanes: Vec<Lane<'_, usize>> = self
            .sample
            .lanes
            .iter()
            .map(|(name, numbers, events)| {
                let lane = Lane::new(*name, events).key(|i| numbers[i]).label(|i| texts[numbers[i]]);
                let lane = if has_gaps { lane.gaps(&gaps) } else { lane };
                if self.changes.tooltips { lane.tooltip(|i| format!("What happened: {}", texts[numbers[i]])) } else { lane }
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
                    ui.ctx().copy_text(texts[*event].into());
                }
            } => MENU);
            has_links => links(&links => "&links");
            self.height.on => height(self.height.points);
            self.changes.sizes => sizes(|s| (s.row, s.bar) = (34.0, 24.0) => "|s| (s.row, s.bar) = (34.0, 24.0)");
            self.changes.controls => controls(|c| (c.drag, c.zoom) = (false, false) => "|c| (c.drag, c.zoom) = (false, false)");
        );
        own!(timeline, code, self.own);
        if let Some(event) = timeline.show(ui).opened {
            notify(ui.ctx(), Status::Info, format!("Opened: {}", texts[event]));
        }

        let mut body = if has_gaps { GAPS.to_string() } else { String::new() };
        body += LANES_CODE;
        body += if has_gaps { "                .gaps(&gaps)\n" } else { "" };
        if self.changes.tooltips {
            body += "                .tooltip(|i| format!(\"What happened: {}\", events[row.numbers[i]].text))\n";
        }
        body += "        })\n        .collect();\n";
        body += if has_links { LINKS } else { "" };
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
        let sample = if self.nested { samples!("requests") } else { samples!("events") };
        function(&sample, "draw", &parameters, &body)
    }

    fn options(&mut self, ui: &mut Ui) {
        if Switch::new(&mut self.nested, "Nested").show(ui).changed() {
            (self.sample, self.chosen, self.shown) = (Sample::new(self.nested), None, None);
        }
        if !self.nested {
            Switch::new(&mut self.links, "Links").show(ui);
            Switch::new(&mut self.gaps, "A gap in the data").show(ui);
        }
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
        super::each(9, |on| Self {
            nested: on(8),
            sample: Sample::new(on(8)),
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
