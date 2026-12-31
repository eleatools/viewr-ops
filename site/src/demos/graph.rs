use super::{ACCENT, Changes, Demo, Height, Own, STILL, TOOLTIPS};
use crate::{
    code::{Chain, function, with},
    samples::network::{KINDS, LINKS, NODES},
};
use viewr::{MenuItem, Status, Switch, egui::Ui, notify};
use viewr_ops::Graph;

const MENU: &str = "|ui, node| {
            if MenuItem::new(\"Copy\").show(ui).clicked() {
                ui.ctx().copy_text(NODES[*node].0.into());
            }
        }";

#[derive(Clone)]
pub struct GraphDemo {
    kinds: bool,
    texts: bool,
    statuses: bool,
    arrows: bool,
    selects: bool,
    chosen: Option<usize>,
    menu: bool,
    height: Height,
    changes: Changes,
    own: Own,
}

impl Default for GraphDemo {
    fn default() -> Self {
        Self {
            kinds: true,
            texts: true,
            statuses: true,
            arrows: true,
            selects: true,
            chosen: None,
            menu: true,
            height: Height { on: true, points: 380.0 },
            changes: Changes::default(),
            own: Own::default(),
        }
    }
}

impl Demo for GraphDemo {
    fn show(&mut self, ui: &mut Ui) -> String {
        let mut graph = Graph::new(NODES.len(), |i| NODES[i].0).links(LINKS.len(), |i| (LINKS[i].0, LINKS[i].1));
        let mut code = Chain::new("Graph::new(NODES.len(), |i| NODES[i].0)");
        code.call("links", &["LINKS.len()".into(), "|i| (LINKS[i].0, LINKS[i].1)".into()]);
        with!(graph, code;
            self.kinds => kinds(&KINDS => "&KINDS", |i| NODES[i].1 => "|i| NODES[i].1");
            self.texts => link_text(|i| LINKS[i].2 => "|i| LINKS[i].2");
            self.statuses => link_status(|i| LINKS[i].3 => "|i| LINKS[i].3");
            !self.arrows => arrows(false);
            self.selects => select(&mut self.chosen => "chosen");
            self.menu => menu(|ui, node| {
                if MenuItem::new("Copy").show(ui).clicked() {
                    ui.ctx().copy_text(NODES[*node].0.into());
                }
            } => MENU);
            self.height.on => height(self.height.points);
            self.changes.sizes => sizes(|s| (s.node, s.arrow) = (14.0, 10.0) => "|s| (s.node, s.arrow) = (14.0, 10.0)");
            self.changes.colors => color(|i| (NODES[i].1 == 3).then_some(ACCENT) => "|i| (NODES[i].1 == 3).then_some(Color32::from_rgb(214, 112, 48))");
            self.changes.colors => link_color(|i| (LINKS[i].0 == 8).then_some(ACCENT) => "|i| (LINKS[i].0 == 8).then_some(Color32::from_rgb(214, 112, 48))");
            self.changes.tooltips => tooltip(|i| format!("{} ({})", NODES[i].0, KINDS[NODES[i].1]) => "|i| format!(\"{} ({})\", NODES[i].0, KINDS[NODES[i].1])");
            self.changes.tooltips => link_tooltip(|i| LINKS[i].2 => "|i| LINKS[i].2");
            self.changes.controls => controls(|c| (c.drag, c.zoom) = (false, false) => "|c| (c.drag, c.zoom) = (false, false)");
        );
        own!(graph, code, self.own);
        if let Some(node) = graph.show(ui).opened {
            notify(ui.ctx(), Status::Info, format!("{} was opened", NODES[node].0));
        }

        let mut parameters = vec!["ui: &mut egui::Ui"];
        let body = if self.selects {
            parameters.push("chosen: &mut Option<usize>");
            code.statement(4, "let graph = ", ".show(ui)", ";")
                + "    if let Some(node) = graph.opened {\n        // Double-clicked, or Enter was pressed.\n"
                + "        println!(\"{}\", NODES[node].0);\n    }\n"
        } else {
            code.statement(4, "", ".show(ui)", ";")
        };
        function(&samples!("network"), "draw", &parameters, &body)
    }

    fn options(&mut self, ui: &mut Ui) {
        Switch::new(&mut self.kinds, "Kinds of nodes").show(ui);
        Switch::new(&mut self.texts, "Texts of links").show(ui);
        Switch::new(&mut self.statuses, "Statuses of links").show(ui);
        Switch::new(&mut self.arrows, "Arrows").show(ui);
        Switch::new(&mut self.selects, "Can choose a node").show(ui);
        Switch::new(&mut self.menu, "A menu on right-click").show(ui);
        self.changes.options(ui, ["Larger nodes and arrows", "What is outside in orange", TOOLTIPS, STILL]);
        self.height.option(ui, 200.0..=600.0);
        self.own.options(ui);
    }
}

#[cfg(test)]
impl GraphDemo {
    pub fn all() -> Vec<Self> {
        super::each(8, |on| Self {
            kinds: on(0),
            texts: on(1),
            statuses: on(2),
            arrows: on(3),
            selects: on(4),
            height: Height { on: on(5), points: 380.0 },
            changes: Changes::all(on(6)),
            own: Own::some(on(6)),
            menu: on(7),
            ..Self::default()
        })
    }
}
