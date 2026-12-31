use super::{Demo, clock, clock_code, clock_option};
use crate::{
    code::function,
    samples::{
        counts::counts,
        events::{Event, LANES, MINUTE, Row, START, events, rows},
    },
};
use viewr::{Button, egui::Ui, theme};
use viewr_ops::{ActivityBar, Lane, Span, Stream, Timeline};

/// Views that share a range and a selection.
pub struct Together {
    events: Vec<Event>,
    rows: Vec<Row>,
    counts: Vec<u32>,
    shown: Option<Span>,
    chosen: Option<usize>,
    ahead: bool,
}

impl Default for Together {
    fn default() -> Self {
        let events = events();
        let shown = Some(Span::new(START + 65 * MINUTE, START + 135 * MINUTE));
        Self { rows: rows(&events), counts: counts(&events), events, shown, chosen: Some(TRUE_LOGIN), ahead: false }
    }
}

/// The login that worked, by its place in the list of all events.
const TRUE_LOGIN: usize = 40;

const BODY: &str = "    let whole = Span::new(START, START + 180 * MINUTE);
    let lanes: Vec<Lane<'_, usize>> = rows
        .iter()
        .zip(LANES)
        .map(|(row, name)| {
            Lane::new(name, &row.events)
                .key(|i| row.numbers[i])
                .label(|i| events[row.numbers[i]].text)
        })
        .collect();

    // All three are given `shown`, and the last two `chosen`.
    ActivityBar::new(whole, counts.len(), |i| counts[i])
        .axis(AXIS)
        .range(shown)
        .show(ui);
    Timeline::new(&lanes)
        .axis(AXIS)
        .whole(whole)
        .range(shown)
        .select(chosen)
        .show(ui);
    Stream::new(events.len(), |i| events[i].text)
        .at(AXIS, |i| events[i].span.start())
        .source(|i| LANES[events[i].lane])
        .status(|i| events[i].status)
        .range(*shown)
        .select(chosen)
        .height(260.0)
        .show(ui);
";

impl Demo for Together {
    fn show(&mut self, ui: &mut Ui) -> String {
        let (events, counts, gap) = (&self.events, &self.counts, theme(ui).gap());
        let whole = Span::new(START, START + 180 * MINUTE);
        let lanes: Vec<Lane<'_, usize>> = self
            .rows
            .iter()
            .zip(LANES)
            .map(|(row, name)| Lane::new(name, &row.events).key(|i| row.numbers[i]).label(|i| events[row.numbers[i]].text))
            .collect();
        ActivityBar::new(whole, counts.len(), |i| counts[i]).axis(clock(self.ahead)).range(&mut self.shown).show(ui);
        ui.add_space(gap);
        Timeline::new(&lanes).axis(clock(self.ahead)).whole(whole).range(&mut self.shown).select(&mut self.chosen).show(ui);
        ui.add_space(gap);
        Stream::new(events.len(), |i| events[i].text)
            .at(clock(self.ahead), |i| events[i].span.start())
            .source(|i| LANES[events[i].lane])
            .status(|i| events[i].status)
            .range(self.shown)
            .select(&mut self.chosen)
            .height(260.0)
            .show(ui);

        let parameters = [
            "ui: &mut egui::Ui",
            "events: &[Event]",
            "rows: &[Row]",
            "counts: &[u32]",
            "shown: &mut Option<Span>",
            "chosen: &mut Option<usize>",
        ];
        function(&samples!("events", "counts"), "draw", &parameters, &BODY.replace("AXIS", clock_code(self.ahead)))
    }

    fn options(&mut self, ui: &mut Ui) {
        ui.label("Your app keeps the range and the choice, and can set them too:");
        if Button::new("Show everything").show(ui).clicked() {
            self.shown = None;
        }
        if Button::new("Choose the login that worked").show(ui).clicked() {
            self.chosen = Some(TRUE_LOGIN);
        }
        clock_option(ui, &mut self.ahead);
    }
}

#[cfg(test)]
impl Together {
    pub fn all() -> Vec<Self> {
        super::each(1, |on| Self { ahead: on(0), ..Self::default() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_login_that_worked_is_found() {
        assert!(events()[TRUE_LOGIN].text.starts_with("maria logged in"));
        assert_eq!(rows(&events())[0].numbers[37], TRUE_LOGIN, "the links of the timeline start there");
    }
}
