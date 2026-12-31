use super::{Demo, Height, Own, clock, clock_code, field};
use crate::{
    code::{Chain, function, with},
    samples::traffic::traffic,
};
use viewr::{Dropdown, Switch, egui::Ui};
use viewr_ops::{ActivityBar, Axis, Span};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Utc,
    Ahead,
    Elapsed,
    Positions,
    Addresses,
}

impl Kind {
    const ALL: [Self; 5] = [Self::Utc, Self::Ahead, Self::Elapsed, Self::Positions, Self::Addresses];

    fn name(&self) -> String {
        match self {
            Self::Utc => "A clock, in UTC",
            Self::Ahead => "A clock, two hours ahead",
            Self::Elapsed => "Elapsed time",
            Self::Positions => "Positions in a file",
            Self::Addresses => "Addresses in memory",
        }
        .into()
    }
    fn axis(self) -> (Axis<'static>, &'static str) {
        match self {
            Self::Utc | Self::Ahead => (clock(self == Self::Ahead), clock_code(self == Self::Ahead)),
            Self::Elapsed => (Axis::elapsed(), "Axis::elapsed()"),
            Self::Positions => (Axis::positions(), "Axis::positions()"),
            Self::Addresses => (Axis::addresses(), "Axis::addresses()"),
        }
    }
    /// All there is, and how that is written.
    fn whole(self) -> (Span, &'static str) {
        const DAY: i128 = 86_400 * 1_000_000_000;
        match self {
            Self::Utc | Self::Ahead => (
                Span::new(20_748 * DAY, 20_749 * DAY),
                "    // 2026-10-22, in nanoseconds since 1970.\n    let day = 86_400 * 1_000_000_000;\n    let whole = Span::new(20_748 * day, 20_749 * day);\n",
            ),
            Self::Elapsed => (
                Span::new(0, 600 * 1_000_000_000),
                "    // Ten minutes, in nanoseconds.\n    let whole = Span::new(0, 600 * 1_000_000_000);\n",
            ),
            Self::Positions => (Span::new(0, 4_000_000), "    let whole = Span::new(0, 4_000_000);\n"),
            Self::Addresses => {
                (Span::new(0x7f00_0000_0000, 0x7f00_1000_0000), "    let whole = Span::new(0x7f00_0000_0000, 0x7f00_1000_0000);\n")
            }
        }
    }
}

#[derive(Clone)]
pub struct ActivityBarDemo {
    traffic: Vec<u32>,
    kind: Kind,
    ranges: bool,
    shown: Option<Span>,
    texts: bool,
    height: Height,
    own: Own,
}

impl Default for ActivityBarDemo {
    fn default() -> Self {
        Self {
            traffic: traffic(),
            kind: Kind::Utc,
            ranges: true,
            shown: None,
            texts: true,
            height: Height { on: false, points: 60.0 },
            own: Own::default(),
        }
    }
}

impl Demo for ActivityBarDemo {
    fn show(&mut self, ui: &mut Ui) -> String {
        let ((axis, axis_code), (whole, whole_code)) = (self.kind.axis(), self.kind.whole());
        let traffic = &self.traffic;
        let mut bar = ActivityBar::new(whole, traffic.len(), |i| traffic[i]);
        let mut code = Chain::new("ActivityBar::new(whole, traffic.len(), |i| traffic[i])");
        with!(bar, code;
            true => axis(axis => axis_code);
            self.ranges => range(&mut self.shown => "shown");
            self.texts => text(|i| format!("{} events", traffic[i]) => "|i| format!(\"{} events\", traffic[i])");
            self.height.on => height(self.height.points);
        );
        own!(bar, code, self.own);
        bar.show(ui);

        let body = whole_code.to_string() + &code.statement(4, "", ".show(ui)", ";");
        let mut parameters = vec!["ui: &mut egui::Ui", "traffic: &[u32]"];
        if self.ranges {
            parameters.push("shown: &mut Option<Span>");
        }
        function(&samples!("traffic"), "draw", &parameters, &body)
    }

    fn options(&mut self, ui: &mut Ui) {
        let before = self.kind;
        field(ui, "Along", |ui| Dropdown::new(&mut self.kind, &Kind::ALL, Kind::name).show(ui));
        if self.kind != before {
            self.shown = None;
        }
        Switch::new(&mut self.ranges, "Can choose a range").show(ui);
        Switch::new(&mut self.texts, "Its own text for a bar").show(ui);
        self.height.option(ui, 30.0..=150.0);
        self.own.options(ui);
    }
}

#[cfg(test)]
impl ActivityBarDemo {
    pub fn all() -> Vec<Self> {
        let of = |kind| {
            super::each(4, move |on| Self {
                kind,
                ranges: on(0),
                texts: on(1),
                height: Height { on: on(2), points: 60.0 },
                own: Own::some(on(3)),
                ..Self::default()
            })
        };
        Kind::ALL.into_iter().flat_map(of).collect()
    }
}
