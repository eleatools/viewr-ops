use super::{ACCENT, Changes, Demo, Height, Own, STILL, clock, clock_code, clock_option};
use crate::{
    code::{Chain, function, with},
    samples::metrics::{SECOND, Sample, sample},
};
use std::time::Duration;
use viewr::{MenuItem, Status, Switch, egui::Ui};
use viewr_ops::{Extremes, Line, LineChart, Span, Threshold};

/// What there is from the start, in seconds, and how much of it is in view while the chart follows.
const RECORDED: i128 = 3600;
const FOLLOWED: i128 = 300;

pub struct LineChartDemo {
    samples: Vec<Sample>,
    cpu: Extremes,
    /// When the page was first shown, in seconds.
    since: Option<f64>,
    live: bool,
    ahead: bool,
    shown: Option<Span>,
    threshold: bool,
    fixed: bool,
    selects: bool,
    chosen: Option<i128>,
    extremes: bool,
    height: Height,
    menu: bool,
    changes: Changes,
    own: Own,
}

const MENU: &str = "|ui, moment| {
            if MenuItem::new(\"Copy the moment\").show(ui).clicked() {
                ui.ctx().copy_text(moment.to_string());
            }
        }";

impl Default for LineChartDemo {
    fn default() -> Self {
        let samples: Vec<Sample> = (0..RECORDED).map(sample).collect();
        Self {
            cpu: Extremes::new(samples.len(), |i| samples[i].cpu),
            samples,
            since: None,
            live: true,
            ahead: false,
            shown: None,
            threshold: true,
            fixed: true,
            selects: true,
            chosen: None,
            extremes: false,
            height: Height { on: false, points: 220.0 },
            menu: true,
            changes: Changes::default(),
            own: Own::default(),
        }
    }
}

impl LineChartDemo {
    /// Adds a sample for each second that has passed, also while it is not followed.
    fn measure(&mut self, ui: &Ui) {
        let now = ui.input(|i| i.time);
        let passed = now - *self.since.get_or_insert(now);
        for second in self.samples.len() as i128..RECORDED + passed as i128 {
            let sample = sample(second);
            self.cpu.push(sample.cpu);
            self.samples.push(sample);
        }
        ui.ctx().request_repaint_after(Duration::from_millis(250));
    }
}

const LIVE: &str = "    // The newest five minutes, until the user looks at something else.
    if *live {
        let now = samples.last().map_or(0, |s| s.at);
        *shown = Some(Span::new(now - 300 * SECOND, now));
    }\n";

impl Demo for LineChartDemo {
    fn show(&mut self, ui: &mut Ui) -> String {
        self.measure(ui);
        let samples = &self.samples;
        if self.live {
            let now = samples.last().map_or(0, |s| s.at);
            self.shown = Some(Span::new(now - FOLLOWED * SECOND, now));
        }
        let mut cpu = Line::new("CPU", samples.len(), |i| (samples[i].at, samples[i].cpu));
        let mut cpu_code = Chain::new("Line::new(\"CPU\", samples.len(), |i| (samples[i].at, samples[i].cpu))");
        with!(cpu, cpu_code; self.extremes => extremes(&self.cpu => "extremes"););
        let lines = [cpu, Line::new("Memory", samples.len(), |i| (samples[i].at, samples[i].memory))];
        let busy = Threshold::new(85.0, "busy");
        let (busy, busy_code) = if self.changes.colors {
            (busy.color(ACCENT), "color(Color32::from_rgb(214, 112, 48))")
        } else {
            (busy.status(Status::Warn), "status(Status::Warn)")
        };
        let thresholds = [busy];

        let mut chart = LineChart::new(&lines);
        let mut code = Chain::new("LineChart::new(&lines)");
        with!(chart, code;
            true => axis(clock(self.ahead) => clock_code(self.ahead));
            true => range(&mut self.shown => "shown");
            true => values(|v| format!("{v:.0} %") => "|v| format!(\"{v:.0} %\")");
            self.fixed => between(0.0, 100.0);
            self.threshold => thresholds(&thresholds => "&thresholds");
            self.selects => select(&mut self.chosen => "chosen");
            self.height.on => height(self.height.points);
            self.menu => menu(|ui, moment| {
                if MenuItem::new("Copy the moment").show(ui).clicked() {
                    ui.ctx().copy_text(moment.to_string());
                }
            } => MENU);
            self.changes.sizes => sizes(|s| (s.line, s.point) = (3.0, 6.0) => "|s| (s.line, s.point) = (3.0, 6.0)");
            self.changes.controls => controls(|c| (c.drag, c.zoom) = (false, false) => "|c| (c.drag, c.zoom) = (false, false)");
        );
        own!(chart, code, self.own);
        let moved = chart.show(ui).moved;

        let mut body = if self.live { LIVE.to_string() } else { String::new() };
        if self.extremes {
            body += "    // `extremes` is kept beside the samples: Extremes::new(samples.len(), |i| samples[i].cpu)\n";
        }
        body += &cpu_code.statement(4, "let cpu = ", "", ";");
        body += "    let memory = Line::new(\"Memory\", samples.len(), |i| (samples[i].at, samples[i].memory));\n";
        body += "    let lines = [cpu, memory];\n";
        if self.threshold {
            body += &format!("    let thresholds = [Threshold::new(85.0, \"busy\").{busy_code}];\n");
        }
        if self.live {
            body += &code.statement(4, "let chart = ", ".show(ui)", ";");
            body += "    if chart.moved {\n        *live = false;\n    }\n";
        } else {
            body += &code.statement(4, "", ".show(ui)", ";");
        }
        let mut parameters = vec!["ui: &mut egui::Ui", "samples: &[Sample]"];
        if self.extremes {
            parameters.push("extremes: &Extremes");
        }
        if self.live {
            parameters.push("live: &mut bool");
        }
        parameters.push("shown: &mut Option<Span>");
        if self.selects {
            parameters.push("chosen: &mut Option<i128>");
        }
        self.live &= !moved;
        function(&samples!("metrics"), "draw", &parameters, &body)
    }

    fn options(&mut self, ui: &mut Ui) {
        Switch::new(&mut self.live, "Follows the newest values").show(ui);
        Switch::new(&mut self.threshold, "A threshold").show(ui);
        Switch::new(&mut self.fixed, "Always from 0 to 100").show(ui);
        Switch::new(&mut self.selects, "Can choose a moment").show(ui);
        Switch::new(&mut self.extremes, "Prepared for very long lines").show(ui);
        clock_option(ui, &mut self.ahead);
        Switch::new(&mut self.menu, "A menu on right-click").show(ui);
        self.changes.options(ui, ["Thicker lines", "The threshold in orange", "", STILL]);
        self.height.option(ui, 100.0..=400.0);
        self.own.options(ui);
    }
}

#[cfg(test)]
impl LineChartDemo {
    pub fn all() -> Vec<Self> {
        super::each(8, |on| Self {
            live: on(0),
            threshold: on(1),
            fixed: on(2),
            selects: on(3),
            extremes: on(4),
            ahead: on(5),
            height: Height { on: on(6), points: 220.0 },
            menu: on(7),
            changes: Changes::all(on(7)),
            own: Own::some(on(7)),
            ..Self::default()
        })
    }
}
