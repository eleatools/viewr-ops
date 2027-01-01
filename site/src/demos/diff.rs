use super::{Changes, Demo, Height, Own, TOOLTIPS, WALKS, WALKS_CODE, walks};
use crate::{
    code::{Chain, function, with},
    samples::config::{Changed, changed, parts},
};
use viewr::{MenuItem, Status, Switch, egui::Ui, notify};
use viewr_ops::Diff;

const PARTS: &str = "|i| match rows[i] {
            (Some(a), Some(b)) => parts(old[a], new[b]),
            _ => Default::default(),
        }";
const MENU: &str = "|ui, row| {
            let (before, after) = rows[*row];
            for (name, line) in [(\"before\", before.map(|line| old[line])), (\"after\", after.map(|line| new[line]))] {
                let item = MenuItem::new(format!(\"Copy the line {name}\"));
                if ui.add_enabled_ui(line.is_some(), |ui| item.show(ui)).inner.clicked() {
                    ui.ctx().copy_text(line.unwrap_or_default().into());
                }
            }
        }";

pub struct DiffDemo {
    changed: Changed,
    all: bool,
    names: bool,
    marks: bool,
    selects: bool,
    chosen: Option<usize>,
    menu: bool,
    height: Height,
    changes: Changes,
    own: Own,
}

impl Default for DiffDemo {
    fn default() -> Self {
        Self {
            changed: changed(false),
            all: false,
            names: true,
            marks: true,
            selects: true,
            chosen: None,
            menu: true,
            height: Height { on: true, points: 460.0 },
            changes: Changes::default(),
            own: Own::default(),
        }
    }
}

impl Demo for DiffDemo {
    fn show(&mut self, ui: &mut Ui) -> String {
        let Changed { old, new, rows } = &self.changed;
        let mut diff = Diff::new(rows.len(), |i| rows[i]);
        let mut code = Chain::new("Diff::new(rows.len(), |i| rows[i])");
        with!(diff, code;
            true => texts(|line| old[line] => "|line| old[line]", |line| new[line] => "|line| new[line]");
            self.names => names("before", "after");
            self.marks => highlight(|i| match rows[i] {
                (Some(a), Some(b)) => parts(old[a], new[b]),
                _ => Default::default(),
            } => PARTS);
            self.selects => select(&mut self.chosen => "chosen");
            self.menu => menu(|ui, row| {
                let (before, after) = rows[*row];
                for (name, line) in [("before", before.map(|line| old[line])), ("after", after.map(|line| new[line]))] {
                    let item = MenuItem::new(format!("Copy the line {name}"));
                    if ui.add_enabled_ui(line.is_some(), |ui| item.show(ui)).inner.clicked() {
                        ui.ctx().copy_text(line.unwrap_or_default().into());
                    }
                }
            } => MENU);
            self.height.on => height(self.height.points);
            self.changes.sizes => sizes(|s| (s.line_gap, s.between) = (12.0, 20.0) => "|s| (s.line_gap, s.between) = (12.0, 20.0)");
            self.changes.tooltips => tooltip(|i| format!("Row {i}") => "|i| format!(\"Row {i}\")");
            self.changes.controls => controls(walks => WALKS_CODE);
        );
        own!(diff, code, self.own);
        let opened = diff.show(ui).opened;
        if let Some(row) = opened.filter(|row| rows[*row] == (None, None)) {
            self.changed.open(row);
        } else if let Some(row) = opened {
            notify(ui.ctx(), Status::Info, format!("Opened row {row}"));
        }

        let mut parameters = vec!["ui: &mut egui::Ui", "changed: &mut Changed"];
        let mut body = "    let Changed { old, new, rows } = &*changed;\n".to_string();
        if self.selects {
            parameters.push("chosen: &mut Option<usize>");
        }
        body += &code.statement(4, "let diff = ", ".show(ui)", ";");
        body += "    if let Some(row) = diff.opened.filter(|row| rows[*row] == (None, None)) {\n        changed.open(row);\n    }\n";
        function(&samples!("config"), "draw", &parameters, &body)
    }

    fn options(&mut self, ui: &mut Ui) {
        if Switch::new(&mut self.all, "All lines").show(ui).changed() {
            (self.changed, self.chosen) = (changed(self.all), None);
        }
        Switch::new(&mut self.names, "Names above").show(ui);
        Switch::new(&mut self.marks, "What changed in a line").show(ui);
        Switch::new(&mut self.selects, "Can choose a row").show(ui);
        Switch::new(&mut self.menu, "A menu on right-click").show(ui);
        self.changes.options(ui, ["More space", "", TOOLTIPS, WALKS]);
        self.height.option(ui, 120.0..=600.0);
        self.own.options(ui);
    }
}

#[cfg(test)]
impl DiffDemo {
    pub fn all() -> Vec<Self> {
        super::each(6, |on| Self {
            names: on(0),
            marks: on(1),
            selects: on(2),
            menu: on(3),
            height: Height { on: on(4), points: 460.0 },
            changes: Changes::all(on(5)),
            own: Own::some(on(5)),
            ..Self::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opening_what_is_left_out_shows_every_line() {
        let mut some = changed(false);
        let mut opened = 0;
        while let Some(row) = some.rows.iter().position(|row| *row == (None, None)) {
            some.open(row);
            opened += 1;
        }
        assert!(opened > 1 && some.rows == changed(true).rows, "{opened}");
    }
}
