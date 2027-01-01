//! A packet inspector: a list of packets, the conversation that the chosen one is in, its parts, and its bytes. All data is made up.
//!
//!     cargo run --example packets

mod looks;

use eframe::egui;
use looks::{Looks, noise};
use std::collections::BTreeSet;
use viewr::{Card, Column, Page, Split, Table, Theme};
use viewr_ops::{ActivityBar, Axis, HexView, Region, Sequence, Span, TreeTable};

const MILLISECOND: i128 = 1_000_000;
const COUNT: usize = 5000;
const BARS: usize = 240;
/// The headers of Ethernet, IPv4, TCP and UDP, in bytes.
const ETHERNET: usize = 14;
const IPV4: usize = 20;
const TCP: usize = 20;
const UDP: usize = 8;

/// A named part of a packet.
struct Part {
    name: &'static str,
    value: String,
    depth: usize,
    /// Where its bytes are.
    from: usize,
    to: usize,
}

struct Packet {
    /// Since the first one, in nanoseconds.
    at: i128,
    from: String,
    to: String,
    protocol: &'static str,
    about: String,
    bytes: Vec<u8>,
    parts: Vec<Part>,
}

struct App {
    looks: Looks,
    packets: Vec<Packet>,
    counts: Vec<u32>,
    /// The part of the recording that is listed.
    shown: Option<Span>,
    packet: Option<usize>,
    /// One that was chosen outside the list, which has yet to scroll to it.
    found: Option<usize>,
    part: Option<usize>,
    closed: BTreeSet<usize>,
    bytes: Option<Span>,
}

impl App {
    fn new(theme: &Theme) -> Self {
        let mut at = 0;
        let packets: Vec<_> = (0..COUNT)
            .map(|i| {
                // They come in bursts.
                let pause = noise(i as u64 * 3);
                at += (pause * pause * if i % 120 == 0 { 900.0 } else { 9.0 } * MILLISECOND as f64) as i128;
                packet(i, at)
            })
            .collect();
        let mut counts = vec![0; BARS];
        for packet in &packets {
            counts[(packet.at * BARS as i128 / (at + 1)) as usize] += 1;
        }
        let mut app = Self {
            looks: Looks::new(theme),
            packets,
            counts,
            shown: None,
            packet: Some(3),
            found: None,
            part: None,
            closed: BTreeSet::new(),
            bytes: None,
        };
        app.choose_part(Some(9));
        app
    }

    fn whole(&self) -> Span {
        Span::new(0, self.packets.last().map_or(1, |p| p.at + 1))
    }

    /// Chooses a part of the packet, and its bytes with it.
    fn choose_part(&mut self, part: Option<usize>) {
        let parts = self.packet.map(|i| &self.packets[i].parts);
        self.part = part;
        self.bytes = parts.zip(part).and_then(|(parts, i)| parts.get(i)).map(|p| Span::new(p.from as i128, p.to as i128));
    }

    fn list(&mut self, ui: &mut egui::Ui) {
        let columns = [
            Column::new("No.").width(56.0).right(),
            Column::new("Time").width(92.0).right(),
            Column::new("From").width(118.0),
            Column::new("To").width(118.0),
            Column::new("Protocol").width(88.0),
            Column::new("Length").width(74.0).right(),
            Column::new("About"),
        ];
        // They are in order, so what is in the range is a part of the list.
        let shown = self.shown.unwrap_or(self.whole());
        let first = self.packets.partition_point(|p| p.at < shown.start());
        let packets = &self.packets[first..self.packets.partition_point(|p| p.at < shown.end())];
        let mut selected = self.packet.and_then(|i| i.checked_sub(first)).filter(|i| *i < packets.len());
        let found = self.found.take().and_then(|i| i.checked_sub(first));
        let table = Table::new(&columns).select(&mut selected).reveal(found).height(ui.available_height());
        let table = table.show(ui, packets.len(), |row| {
            let packet = &packets[row.index()];
            row.text((first + row.index() + 1).to_string());
            row.text(format!("{:.6}", packet.at as f64 / 1e9));
            row.text(&packet.from);
            row.text(&packet.to);
            row.text(packet.protocol);
            row.text(packet.bytes.len().to_string());
            row.text(&packet.about);
        });
        if table.selected {
            self.packet = selected.map(|i| i + first);
            self.choose_part(None);
        }
    }

    /// What the two hosts of the chosen packet said to each other.
    fn conversation(&mut self, ui: &mut egui::Ui) {
        let Some(packet) = self.packet.map(|i| &self.packets[i]) else { return };
        let ends = [&packet.from, &packet.to];
        let all = self.packets.iter().enumerate();
        let said: Vec<_> = all.filter(|(_, p)| ends.contains(&&p.from) && ends.contains(&&p.to)).collect();
        // The one that began is on the left.
        let hosts = [&said[0].1.from, &said[0].1.to];
        let mut chosen = self.packet;
        let view = Sequence::new(&hosts, said.len(), |i| if said[i].1.from == *hosts[0] { (0, 1) } else { (1, 0) })
            .label(|i| format!("{}, {} bytes", said[i].1.protocol, said[i].1.bytes.len()))
            .at(Axis::elapsed(), |i| said[i].1.at)
            .key(|i| said[i].0)
            .select(&mut chosen)
            .height(ui.available_height())
            .name("Conversation")
            .show(ui);
        // A click beside the messages keeps the packet, as there would be nothing left to show.
        if view.selected && chosen.is_some() {
            (self.packet, self.found) = (chosen, chosen);
            self.choose_part(None);
        }
    }

    fn parts(&mut self, ui: &mut egui::Ui) {
        let Some(packet) = self.packet.map(|i| &self.packets[i]) else { return };
        let columns = [Column::new("Part"), Column::new("Value")];
        let mut part = self.part;
        let tree = TreeTable::new(&columns, packet.parts.len(), |i| packet.parts[i].depth)
            .select(&mut part)
            .closed(&mut self.closed)
            .height(ui.available_height())
            .show(ui, |row| {
                let part = &packet.parts[row.index()];
                row.text(part.name);
                row.text(&part.value);
            });
        if tree.selected {
            self.choose_part(part);
        }
    }

    fn bytes(&mut self, ui: &mut egui::Ui) {
        let Some(packet) = self.packet.map(|i| &self.packets[i]) else { return };
        let headers = packet.parts.iter().filter(|p| p.depth == 0);
        let regions: Vec<_> = headers.map(|p| Region::new(Span::new(p.from as i128, p.to as i128), p.name)).collect();
        let view = HexView::new(packet.bytes.len() as u64, |i| packet.bytes[i as usize])
            .regions(&regions)
            .select(&mut self.bytes)
            .height(ui.available_height())
            .name("Bytes")
            .show(ui);
        // The smallest part that the chosen bytes are in.
        if view.changed() {
            let within = |p: &Part| self.bytes.is_some_and(|b| p.from as i128 <= b.start() && b.end() <= p.to as i128);
            let parts = packet.parts.iter().enumerate().filter(|(_, p)| within(p));
            self.part = parts.min_by_key(|(i, p)| (p.to - p.from, *i)).map(|(i, _)| i);
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        Page::new().show(ui, |ui| {
            let whole = self.whole();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                self.looks.show(ui);
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    let counts = &self.counts;
                    ActivityBar::new(whole, counts.len(), |i| counts[i])
                        .axis(Axis::elapsed())
                        .range(&mut self.shown)
                        .text(|i| format!("{} packets", counts[i]))
                        .name("Packets")
                        .show(ui);
                });
            });
            Split::rows("page").share(0.5).show(ui, |panes| {
                panes.pane(|ui| {
                    Split::columns("packets").share(0.66).show(ui, |panes| {
                        panes.pane(|ui| Card::new("Packets").show(ui, |ui| self.list(ui)));
                        panes.pane(|ui| Card::new("Conversation").show(ui, |ui| self.conversation(ui)));
                    });
                });
                panes.pane(|ui| {
                    Split::columns("packet").share(0.4).show(ui, |panes| {
                        panes.pane(|ui| Card::new("Parts").show(ui, |ui| self.parts(ui)));
                        panes.pane(|ui| Card::new("Bytes").show(ui, |ui| self.bytes(ui)));
                    });
                });
            });
        });
    }
}

/// Bytes that are added one part after another, each with its name.
#[derive(Default)]
struct Writer {
    bytes: Vec<u8>,
    parts: Vec<Part>,
}

impl Writer {
    /// Begins a header of this many bytes, whose parts come next.
    fn header(&mut self, name: &'static str, value: String, len: usize) {
        let from = self.bytes.len();
        self.parts.push(Part { name, value, depth: 0, from, to: from + len });
    }
    fn part(&mut self, name: &'static str, value: String, bytes: &[u8]) {
        let from = self.bytes.len();
        self.bytes.extend(bytes);
        self.parts.push(Part { name, value, depth: 1, from, to: self.bytes.len() });
    }
    fn number(&mut self, name: &'static str, value: u16) {
        self.part(name, value.to_string(), &value.to_be_bytes());
    }
}

/// A question to a name server, its answer, or a piece of an encrypted connection.
fn packet(i: usize, at: i128) -> Packet {
    let (host, out) = ([192, 168, 1, 20 + (i / 40 % 6) as u8], i.is_multiple_of(2));
    let asks = i % 40 < 2;
    let other = if asks { [192, 168, 1, 1] } else { [198, 51, 100, 7 + (i / 40 % 90) as u8] };
    let (from, to) = if out { (host, other) } else { (other, host) };
    let port = 49_152 + (i / 40) as u16;
    let (service, protocol) = if asks { (53, "DNS") } else { (443, "TLS") };
    let (from_port, to_port) = if out { (port, service) } else { (service, port) };
    let written = |a: [u8; 4]| a.map(|n| n.to_string()).join(".");

    let (data, about) = if asks {
        let mut data = vec![(i >> 8) as u8, i as u8, if out { 1 } else { 0x81 }, 0, 0, 1, 0, u8::from(!out), 0, 0, 0, 0];
        data.extend(b"\x07example\x03com\x00\x00\x01\x00\x01");
        (data, if out { "Where is example.com?" } else { "example.com is at 198.51.100.7" })
    } else {
        let len = 24 + (noise(i as u64) * if out { 200.0 } else { 1200.0 }) as usize;
        let mut data = vec![0x17, 3, 3, (len >> 8) as u8, len as u8];
        data.extend((0..len).map(|n| (noise((i * 4096 + n) as u64) * 256.0) as u8));
        (data, "Application data")
    };
    let transport = if asks { UDP } else { TCP };

    let mut w = Writer::default();
    w.header("Ethernet", "IPv4 inside".to_owned(), ETHERNET);
    w.part("To", "02:00:00:00:00:01".to_owned(), &[2, 0, 0, 0, 0, 1]);
    w.part("From", "02:00:00:00:00:14".to_owned(), &[2, 0, 0, 0, 0, 0x14]);
    w.part("Type", "IPv4".to_owned(), &[8, 0]);
    w.header("IPv4", format!("{} → {}", written(from), written(to)), IPV4);
    w.part("Version and length", "4, 20 bytes".to_owned(), &[0x45]);
    w.part("Service", "0".to_owned(), &[0]);
    w.number("Total length", (IPV4 + transport + data.len()) as u16);
    w.number("Identification", i as u16);
    w.part("Flags", "Do not split".to_owned(), &[0x40, 0]);
    w.part("Time to live", "64".to_owned(), &[64]);
    w.part("Protocol", if asks { "UDP" } else { "TCP" }.to_owned(), &[if asks { 17 } else { 6 }]);
    w.part("Checksum", "Not worked out".to_owned(), &[0, 0]);
    w.part("From", written(from), &from);
    w.part("To", written(to), &to);
    w.header(if asks { "UDP" } else { "TCP" }, format!("{from_port} → {to_port}"), transport);
    w.number("From port", from_port);
    w.number("To port", to_port);
    if asks {
        w.number("Length", (UDP + data.len()) as u16);
    } else {
        let sequence = (i as u32).wrapping_mul(1460);
        w.part("Sequence number", sequence.to_string(), &sequence.to_be_bytes());
        w.part("Acknowledged", (sequence / 2).to_string(), &(sequence / 2).to_be_bytes());
        w.part("Flags", "PSH, ACK".to_owned(), &[0x50, 0x18]);
        w.number("Window", 64_240);
    }
    w.part("Checksum", "Not worked out".to_owned(), &[0, 0]);
    if !asks {
        w.number("Urgent", 0);
    }
    w.header(protocol, about.to_owned(), data.len());
    w.bytes.extend(&data);
    Packet { at, from: written(from), to: written(to), protocol, about: about.to_owned(), bytes: w.bytes, parts: w.parts }
}

fn main() -> eframe::Result {
    looks::run("Packets", [1240.0, 860.0], App::new)
}
