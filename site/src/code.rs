//! The code that is shown beside a component, written by the same lines that draw it.

use viewr::{
    Theme,
    egui::{Color32, TextFormat, text::LayoutJob},
};

/// The longest a line and a chain of calls on one line get, as rustfmt has them.
const LINE: usize = 100;
const CHAIN: usize = 60;

/// Calls methods on a component when their condition holds, and writes the same calls in its code. An argument is written as its
/// value, or as the text after `=>`.
macro_rules! with {
    ($component:ident, $code:ident; $($when:expr => $method:ident($($value:expr $(=> $text:expr)?),*);)*) => {$(
        if $when {
            #[allow(unused_mut)]
            let mut arguments: Vec<String> = vec![];
            $(arguments.push(with!(@text $value $(, $text)?));)*
            $code.call(stringify!($method), &arguments);
            $component = $component.$method($($value),*);
        }
    )*};
    (@text $value:expr, $text:expr) => { String::from($text) };
    (@text $value:expr) => { format!("{:?}", $value) };
}
pub(crate) use with;

/// A component and the methods called on it.
#[derive(Clone)]
pub struct Chain {
    start: String,
    calls: Vec<String>,
}

impl Chain {
    pub fn new(start: impl Into<String>) -> Self {
        Self { start: start.into(), calls: vec![] }
    }
    pub fn call(&mut self, method: &str, arguments: &[String]) {
        self.calls.push(format!(".{method}({})", arguments.join(", ")));
    }
    fn whole(&self) -> String {
        self.start.clone() + &self.calls.concat()
    }

    /// As a statement: `before`, the chain with a last call, and `after`, on several lines when it is too long for one.
    pub fn statement(&self, indent: usize, before: &str, last: &str, after: &str) -> String {
        let mut chain = self.clone();
        if !last.is_empty() {
            chain.calls.push(last.into());
        }
        let (whole, space) = (chain.whole(), " ".repeat(indent));
        let line = format!("{space}{before}{whole}{after}\n");
        if chain.calls.len() < 2 || (whole.chars().count() <= CHAIN && line.chars().count() <= LINE) {
            return line;
        }
        let calls: String = chain.calls.iter().map(|call| format!("\n{space}    {call}")).collect();
        format!("{space}{before}{}{calls}{after}\n", chain.start)
    }
}

/// What the code takes from viewr and from viewr-ops by its name.
const VIEWR: [&str; 9] = ["Column", "Density", "Fonts", "MenuItem", "Palette", "Sort", "Status", "Style", "Theme"];
const OPS: [&str; 20] = [
    "ActivityBar",
    "Axis",
    "AxisPart",
    "Diff",
    "Events",
    "Extremes",
    "Graph",
    "HexView",
    "Lane",
    "Line",
    "LineChart",
    "Link",
    "Matrix",
    "Region",
    "Sequence",
    "Span",
    "Stream",
    "Threshold",
    "Timeline",
    "TreeTable",
];

/// The file of a sample as it stands in code: without its imports, and with nothing public.
pub fn sample(file: &str) -> String {
    let lines = file.lines().skip_while(|line| line.starts_with("use ") || line.is_empty());
    lines.map(|line| line.replace("pub ", "") + "\n").collect()
}

/// Whether the code has this name, not as the end of a longer one or of a path.
fn has(code: &str, name: &str) -> bool {
    code.match_indices(name).any(|(at, _)| {
        let (before, after) = (&code[..at], &code[at + name.len()..]);
        let word = |c: char| c.is_alphanumeric() || c == '_' || c == ':';
        !before.ends_with(word) && ["::", ">", "|", ",", ";", ")", "<"].iter().any(|next| after.starts_with(next))
    })
}

/// A whole function, with the names it uses.
pub fn function(items: &str, name: &str, parameters: &[&str], body: &str) -> String {
    let body = body.replace("Color32::", "egui::Color32::").replace("Key::", "egui::Key::");
    let words = [items, &body, &parameters.join(" ")].join("\n");
    let used = |names: &[&'static str]| -> Vec<&str> { names.iter().copied().filter(|name| has(&words, name)).collect() };
    let mut viewr = used(&VIEWR);
    viewr.push("egui");
    let uses = import("viewr", &viewr) + &import("viewr_ops", &used(&OPS));
    let line = format!("fn {name}({}) {{", parameters.join(", "));
    let head = if line.chars().count() <= LINE { line } else { format!("fn {name}(\n    {},\n) {{", parameters.join(",\n    ")) };
    // The view comes first, and its made-up data after it.
    let items = if items.is_empty() { String::new() } else { format!("\n{items}") };
    format!("{uses}\n{head}\n{body}}}\n{items}")
}

fn import(from: &str, names: &[&str]) -> String {
    let one = format!("use {from}::{{{}}};\n", names.join(", "));
    match names {
        [] => String::new(),
        [name] => format!("use {from}::{name};\n"),
        _ if one.chars().count() <= LINE => one,
        _ => format!("use {from}::{{\n{}\n}};\n", wrapped(names)),
    }
}

/// Names on as few lines as they fit on.
fn wrapped(names: &[&str]) -> String {
    let mut lines = vec![String::from("   ")];
    for name in names {
        let line = lines.last_mut().expect("there is one from the start");
        if line.len() + name.len() + 2 > LINE { lines.push(format!("    {name},")) } else { *line += &format!(" {name},") }
    }
    lines.join("\n")
}

const KEYWORDS: [&str; 15] =
    ["const", "else", "false", "fn", "for", "if", "impl", "in", "let", "match", "mut", "return", "struct", "true", "use"];

/// Rust with its words in the colours of the theme.
pub fn colored(code: &str, t: &Theme) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = f32::INFINITY;
    let font = viewr::egui::FontId::new(t.text_size, t.fonts.mono.clone());
    for (text, kind) in pieces(code) {
        let color: Color32 = match kind {
            Kind::Plain => t.palette.text,
            Kind::Keyword => t.palette.accent,
            Kind::Text => t.palette.ok,
            Kind::Number => t.palette.warn,
            Kind::Comment => t.palette.muted,
        };
        job.append(text, 0.0, TextFormat::simple(font.clone(), color));
    }
    job
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Plain,
    Keyword,
    Text,
    Number,
    Comment,
}

/// The parts of the code, as far as telling their colours takes. Together they are the code.
fn pieces(code: &str) -> Vec<(&str, Kind)> {
    let (mut pieces, mut rest) = (vec![], code);
    while let Some(first) = rest.chars().next() {
        let until = |end: &dyn Fn(char) -> bool| rest.find(end).unwrap_or(rest.len());
        let word = |c: char| c.is_alphanumeric() || c == '_';
        let (end, kind) = if rest.starts_with("//") {
            (until(&|c| c == '\n'), Kind::Comment)
        } else if rest.starts_with("/*") {
            (rest.find("*/").map_or(rest.len(), |at| at + 2), Kind::Comment)
        } else if first == '"' {
            let mut escaped = false;
            let close = rest.char_indices().skip(1).find(|(_, c)| {
                let ends = *c == '"' && !escaped;
                escaped = *c == '\\' && !escaped;
                ends
            });
            (close.map_or(rest.len(), |(at, _)| at + 1), Kind::Text)
        } else if first.is_ascii_digit() {
            // A point is a part of a number, but two are a range.
            let whole = until(&|c| !word(c));
            let part = rest[whole..].strip_prefix('.').filter(|r| r.starts_with(|c: char| c.is_ascii_digit()));
            (part.map_or(whole, |p| whole + 1 + p.find(|c| !word(c)).unwrap_or(p.len())), Kind::Number)
        } else if word(first) {
            let end = until(&|c| !word(c));
            (end, if KEYWORDS.contains(&&rest[..end]) { Kind::Keyword } else { Kind::Plain })
        } else {
            (first.len_utf8(), Kind::Plain)
        };
        let (piece, after) = rest.split_at(end);
        pieces.push((piece, kind));
        rest = after;
    }
    pieces
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_leave_the_code_as_it_is() {
        let code = "let a = \"say \\\"hi\\\" // é\"; // done\nif x1 { 2.5 } else { 0..3 } \"open";
        let pieces = pieces(code);
        assert_eq!(pieces.iter().map(|p| p.0).collect::<String>(), code);
        for piece in [("\"say \\\"hi\\\" // é\"", Kind::Text), ("// done", Kind::Comment), ("2.5", Kind::Number), ("x1", Kind::Plain)] {
            assert!(pieces.contains(&piece), "{piece:?}");
        }
    }

    #[test]
    fn long_chains_take_several_lines() {
        let mut chain = Chain::new("Button::new(\"Save\")");
        assert_eq!(chain.statement(4, "", ".show(ui)", ";"), "    Button::new(\"Save\").show(ui);\n");
        chain.call("tooltip", &[format!("{:?}", "A text that takes the whole of a line")]);
        assert_eq!(chain.statement(0, "", ".show(ui)", ";").lines().count(), 3);
    }
}
