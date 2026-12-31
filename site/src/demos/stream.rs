use super::{Demo, Height, Own, clock, clock_code, clock_option};
use crate::{
    code::{Chain, function, with},
    samples::logs::{Message, message},
};
use std::time::Duration;
use viewr::{Switch, egui::Ui};
use viewr_ops::Stream;

const RECORDED: usize = 5000;
/// How long there is between two new lines, in seconds.
const PAUSE: f64 = 0.7;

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
    height: Height,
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
            height: Height { on: true, points: 300.0 },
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
        let messages = &self.messages;
        let mut stream = Stream::new(messages.len(), |i| &messages[i].text);
        let mut code = Chain::new("Stream::new(messages.len(), |i| &messages[i].text)");
        with!(stream, code;
            self.times => at(clock(self.ahead) => clock_code(self.ahead), |i| messages[i].at => "|i| messages[i].at");
            self.sources => source(|i| messages[i].service => "|i| messages[i].service");
            self.statuses => status(|i| messages[i].status => "|i| messages[i].status");
            self.selects => select(&mut self.chosen => "chosen");
            self.height.on => height(self.height.points);
        );
        own!(stream, code, self.own);
        stream.show(ui);

        let mut parameters = vec!["ui: &mut egui::Ui", "messages: &[Message]"];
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
        self.height.option(ui, 120.0..=500.0);
        self.own.options(ui);
    }
}

#[cfg(test)]
impl StreamDemo {
    pub fn all() -> Vec<Self> {
        super::each(7, |on| Self {
            messages: (0..20).map(message).collect(),
            times: on(0),
            ahead: on(1),
            sources: on(2),
            statuses: on(3),
            selects: on(4),
            height: Height { on: on(5), points: 300.0 },
            own: Own::some(on(6)),
            ..Self::default()
        })
    }
}
