use super::{Changes, Demo, Height, Own};
use crate::{
    code::{Chain, function, with},
    samples::{
        processes::{Process, processes},
        sort::sort_tree,
    },
};
use std::collections::BTreeSet;
use viewr::{Column, Sort, Status, Switch, egui::Ui, notify};
use viewr_ops::TreeTable;

#[derive(Clone)]
pub struct TreeTableDemo {
    processes: Vec<Process>,
    selects: bool,
    chosen: Option<u32>,
    several: bool,
    many: BTreeSet<u32>,
    closes: bool,
    closed: BTreeSet<u32>,
    sorts: bool,
    sort: Option<Sort>,
    height: Height,
    changes: Changes,
    own: Own,
}

impl Default for TreeTableDemo {
    fn default() -> Self {
        Self {
            processes: processes(),
            selects: true,
            chosen: Some(431),
            several: false,
            many: [431].into(),
            closes: true,
            closed: BTreeSet::new(),
            sorts: true,
            sort: None,
            height: Height { on: false, points: 260.0 },
            changes: Changes::default(),
            own: Own::default(),
        }
    }
}

const COLUMNS: &str = "    let columns = [
        Column::new(\"Process\"),
        Column::new(\"CPU\").width(90.0).right(),
        Column::new(\"Memory\").width(110.0).right(),
    ];\n";
const ROWS: &str = "        let process = &processes[row.index()];
        row.text(process.name);
        row.text(format!(\"{:.1} %\", process.cpu));
        row.text(format!(\"{} MB\", process.megabytes));
    });\n";

impl Demo for TreeTableDemo {
    fn show(&mut self, ui: &mut Ui) -> String {
        let columns = [Column::new("Process"), Column::new("CPU").width(90.0).right(), Column::new("Memory").width(110.0).right()];
        let processes = &self.processes;
        let mut table = TreeTable::new(&columns, processes.len(), |i| processes[i].depth).key(|i| processes[i].id);
        let mut code = Chain::new("TreeTable::new(&columns, processes.len(), |i| processes[i].depth)");
        code.call("key", &["|i| processes[i].id".into()]);
        with!(table, code;
            self.selects && !self.several => select(&mut self.chosen => "chosen");
            self.selects && self.several => select_many(&mut self.many => "chosen");
            self.closes => closed(&mut self.closed => "closed");
            self.sorts => sort(&mut self.sort => "sort");
            self.height.on => height(self.height.points);
            self.changes.sizes => sizes(|s| (s.indent, s.arrow) = (32.0, 6.0) => "|s| (s.indent, s.arrow) = (32.0, 6.0)");
        );
        own!(table, code, self.own);
        let table = table.show(ui, |row| {
            let process = &processes[row.index()];
            row.text(process.name);
            row.text(format!("{:.1} %", process.cpu));
            row.text(format!("{} MB", process.megabytes));
        });
        if let Some(process) = table.opened.and_then(|id| processes.iter().find(|p| p.id == id)) {
            notify(ui.ctx(), Status::Info, format!("{} was opened", process.name));
        }
        if let (true, Some(sort)) = (table.sorted, self.sort) {
            sort_tree(&mut self.processes, sort);
        }
        self.code(&code)
    }

    fn options(&mut self, ui: &mut Ui) {
        Switch::new(&mut self.closes, "Can close rows").show(ui);
        Switch::new(&mut self.selects, "Can choose a row").show(ui);
        if self.selects {
            Switch::new(&mut self.several, "Or several").show(ui);
        }
        Switch::new(&mut self.sorts, "Sorts by its headings").show(ui);
        self.changes.options(ui, ["Further in, with larger arrows", "", "", ""]);
        self.height.option(ui, 120.0..=500.0);
        self.own.options(ui);
    }
}

impl TreeTableDemo {
    /// The function around the table: what its rows hold, and what is done with the response.
    fn code(&self, table: &Chain) -> String {
        let mut body = COLUMNS.to_string() + &table.statement(4, "let table = ", "", ";");
        body += if self.sorts || self.selects { "    let response = table.show(ui, |row| {\n" } else { "    table.show(ui, |row| {\n" };
        body += ROWS;
        if self.selects {
            body += "    if let Some(id) = response.opened {\n        // Double-clicked, or Enter was pressed.\n";
            body += "        println!(\"process {id}\");\n    }\n";
        }
        if self.sorts {
            body += "    if response.sorted\n        && let Some(sort) = *sort\n    {\n        sort_tree(processes, sort);\n    }\n";
        }
        let mut parameters = vec!["ui: &mut egui::Ui", if self.sorts { "processes: &mut Vec<Process>" } else { "processes: &[Process]" }];
        if self.selects {
            parameters.push(if self.several { "chosen: &mut BTreeSet<u32>" } else { "chosen: &mut Option<u32>" });
        }
        if self.closes {
            parameters.push("closed: &mut BTreeSet<u32>");
        }
        if self.sorts {
            parameters.push("sort: &mut Option<Sort>");
        }
        let items = if self.sorts { samples!("processes", "sort") } else { samples!("processes") };
        let code = function(&items, "draw", &parameters, &body);
        if self.closes || (self.selects && self.several) { format!("use std::collections::BTreeSet;\n{code}") } else { code }
    }

    #[cfg(test)]
    pub fn all() -> Vec<Self> {
        super::each(6, |on| Self {
            closes: on(0),
            selects: on(1),
            sorts: on(2),
            height: Height { on: on(3), points: 260.0 },
            changes: Changes::all(on(4)),
            own: Own::some(on(4)),
            several: on(5),
            ..Self::default()
        })
    }
}
