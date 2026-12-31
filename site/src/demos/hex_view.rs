use super::{Demo, Height, Own, field};
use crate::{
    code::{Chain, function, with},
    samples::{memory::read, packet::packet},
};
use viewr::{Dropdown, Switch, egui::Ui};
use viewr_ops::{HexView, Region, Span};

/// Where the memory starts, and how much there is: a terabyte.
const START: u64 = 0x7f00_0000_0000;
const LEN: u64 = 1 << 40;

#[derive(Clone)]
pub struct HexViewDemo {
    packet: Vec<u8>,
    /// Memory, in place of a packet.
    memory: bool,
    regions: bool,
    selects: bool,
    chosen: Option<Span>,
    per_row: Option<u64>,
    height: Height,
    own: Own,
}

impl Default for HexViewDemo {
    fn default() -> Self {
        Self {
            packet: packet(),
            memory: false,
            regions: true,
            selects: true,
            chosen: None,
            per_row: None,
            height: Height { on: false, points: 260.0 },
            own: Own::default(),
        }
    }
}

const REGIONS: &str = "    let regions = [
        Region::new(0..14, \"Ethernet\"),
        Region::new(14..34, \"IPv4\"),
        Region::new(34..54, \"TCP\"),
        Region::new(54..packet.len() as u64, \"HTTP\"),
    ];\n";

impl Demo for HexViewDemo {
    fn show(&mut self, ui: &mut Ui) -> String {
        let packet = &self.packet;
        let regions = [
            Region::new(0..14, "Ethernet"),
            Region::new(14..34, "IPv4"),
            Region::new(34..54, "TCP"),
            Region::new(54..packet.len() as u64, "HTTP"),
        ];
        let named = self.regions && !self.memory;
        let (mut view, mut code) = if self.memory {
            (HexView::new(LEN, read), Chain::new("HexView::new(1 << 40, read)"))
        } else {
            let len = packet.len() as u64;
            (HexView::new(len, |i| packet[i as usize]), Chain::new("HexView::new(packet.len() as u64, |i| packet[i as usize])"))
        };
        with!(view, code;
            self.memory => start(START => "0x7f00_0000_0000");
            named => regions(&regions => "&regions");
            self.selects => select(&mut self.chosen => "chosen");
            self.per_row.is_some() => per_row(self.per_row.unwrap_or(16));
            self.height.on => height(self.height.points);
        );
        own!(view, code, self.own);
        view.show(ui);

        let mut body = if self.memory { "    // A terabyte, of which only what is on the screen is read.\n".into() } else { String::new() };
        body += if named { REGIONS } else { "" };
        body += &code.statement(4, "", ".show(ui)", ";");
        let mut parameters = vec!["ui: &mut egui::Ui"];
        if !self.memory {
            parameters.push("packet: &[u8]");
        }
        if self.selects {
            parameters.push("chosen: &mut Option<Span>");
        }
        let items = if self.memory { samples!("memory") } else { samples!("packet") };
        function(&items, "draw", &parameters, &body)
    }

    fn options(&mut self, ui: &mut Ui) {
        let before = self.memory;
        let name = |memory: &bool| if *memory { "A terabyte of memory".into() } else { "A packet".into() };
        field(ui, "Bytes", |ui| Dropdown::new(&mut self.memory, &[false, true], name).show(ui));
        if self.memory != before {
            self.chosen = None;
        }
        if !self.memory {
            Switch::new(&mut self.regions, "Named regions").show(ui);
        }
        Switch::new(&mut self.selects, "Can choose bytes").show(ui);
        let name = |bytes: &Option<u64>| bytes.map_or("What fits".into(), |bytes| bytes.to_string());
        field(ui, "Bytes per row", |ui| Dropdown::new(&mut self.per_row, &[None, Some(8), Some(16), Some(32)], name).show(ui));
        self.height.option(ui, 120.0..=500.0);
        self.own.options(ui);
    }
}

#[cfg(test)]
impl HexViewDemo {
    pub fn all() -> Vec<Self> {
        super::each(6, |on| Self {
            memory: on(0),
            regions: on(1),
            selects: on(2),
            per_row: on(3).then_some(8),
            height: Height { on: on(4), points: 260.0 },
            own: Own::some(on(5)),
            ..Self::default()
        })
    }
}
