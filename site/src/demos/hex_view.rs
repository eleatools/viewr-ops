use super::{ACCENT, Changes, Demo, Height, Own, TOOLTIPS, WALKS, WALKS_CODE, field, walks};
use crate::{
    code::{Chain, function, with},
    samples::{memory::read, packet::packet},
};
use viewr::{Dropdown, MenuItem, Switch, egui::Ui};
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
    menu: bool,
    changes: Changes,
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
            menu: true,
            changes: Changes::default(),
            own: Own::default(),
        }
    }
}

const MENU: &str = "|ui, bytes| {
            if MenuItem::new(\"Copy the addresses\").show(ui).clicked() {
                ui.ctx().copy_text(format!(\"{:x}..{:x}\", bytes.start(), bytes.end()));
            }
        }";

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
            self.menu => menu(|ui, bytes| {
                if MenuItem::new("Copy the addresses").show(ui).clicked() {
                    ui.ctx().copy_text(format!("{:x}..{:x}", bytes.start(), bytes.end()));
                }
            } => MENU);
            self.changes.sizes => sizes(|s| (s.row_gap, s.group_gap) = (12.0, 3.0) => "|s| (s.row_gap, s.group_gap) = (12.0, 3.0)");
            self.changes.colors => byte_color(|i| (i % 2 == 1).then_some(ACCENT) => "|i| (i % 2 == 1).then_some(Color32::from_rgb(214, 112, 48))");
            self.changes.tooltips => tooltip(|i| format!("Byte {i}") => "|i| format!(\"Byte {i}\")");
            self.changes.controls => controls(walks => WALKS_CODE);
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
        Switch::new(&mut self.menu, "A menu on right-click").show(ui);
        self.changes.options(ui, ["More space", "Every other byte in orange", TOOLTIPS, WALKS]);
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
            menu: on(5),
            changes: Changes::all(on(5)),
            own: Own::some(on(5)),
            ..Self::default()
        })
    }
}
