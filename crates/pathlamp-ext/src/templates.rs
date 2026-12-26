//! Instruction templates: named texts with the selection, path, line
//! and language filled in.
//!
//! Pure: values come in as [`Fill`], text comes out. Nothing here makes
//! text safe for a terminal; that is the sending adapter's job.

use std::collections::BTreeMap;

use toml::de::{DeTable, DeValue};

use crate::Issue;
use crate::declare::{in_file_order, line_of};

/// The reserved top-level table of the sending configuration.
const SEND_TABLE: &str = "send";

/// The table under it that holds the templates.
const TEMPLATES_TABLE: &str = "templates";

const SHIPPED: [(&str, &str); 3] = [
    (
        "refactor",
        "Refactor this code:\n\n{selection}\n\n{path}:{line}",
    ),
    (
        "explain",
        "Explain what this code does:\n\n{selection}\n\n{path}:{line}",
    ),
    (
        "fix",
        "Find and fix the bug in this code:\n\n{selection}\n\n{path}:{line}",
    ),
];

/// What a template is filled with. Taken as values: the caller reads
/// them from the selection and the document.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Fill {
    pub selection: String,
    pub path: String,
    /// The selection's first line.
    pub line: usize,
    /// The document's language; none renders as empty text.
    pub language: Option<String>,
}

/// A rendered template.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Rendered {
    pub text: String,
    /// The names of placeholders that are not known, without braces, in
    /// order of first appearance. They stay in `text` as written.
    pub unknown: Vec<String>,
}

/// The named templates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Templates {
    by_name: BTreeMap<String, String>,
}

impl Templates {
    /// The templates pathlamp ships: `refactor`, `explain` and `fix`.
    pub fn shipped() -> Self {
        Self {
            by_name: SHIPPED
                .iter()
                .map(|(name, text)| ((*name).to_owned(), (*text).to_owned()))
                .collect(),
        }
    }

    /// Sets the template `name`, replacing one of that name.
    pub fn replace(&mut self, name: &str, text: &str) {
        self.by_name.insert(name.to_owned(), text.to_owned());
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.by_name.get(name).map(String::as_str)
    }

    /// The names, in alphabetical order.
    pub fn names(&self) -> Vec<&str> {
        self.by_name.keys().map(String::as_str).collect()
    }

    /// Applies the `[send.templates.<name>]` tables in the TOML `file`.
    /// A table without a string `text` is an issue with its line and
    /// leaves the template as it was. Text that is not TOML is not
    /// reported here: the options loader reports it for the whole file.
    pub fn apply(&mut self, file: &str) -> Vec<Issue> {
        let mut issues = Vec::new();
        let Ok(root) = DeTable::parse(file) else {
            return issues;
        };
        let Some(DeValue::Table(send)) =
            root.get_ref().get(SEND_TABLE).map(|value| value.get_ref())
        else {
            return issues;
        };
        let Some(DeValue::Table(templates)) =
            send.get(TEMPLATES_TABLE).map(|value| value.get_ref())
        else {
            return issues;
        };
        for (key, value) in in_file_order(templates) {
            let name = key.get_ref().to_string();
            let line = line_of(file, key.span().start);
            let text = match value.get_ref() {
                DeValue::Table(fields) => match fields.get("text").map(|v| v.get_ref()) {
                    Some(DeValue::String(text)) => Some(text.to_string()),
                    Some(_) => {
                        issues.push(Issue {
                            line,
                            message: format!(
                                "`send.templates.{name}.text` must be a string; the template is left as it was"
                            ),
                        });
                        None
                    }
                    None => {
                        issues.push(Issue {
                            line,
                            message: format!(
                                "`send.templates.{name}` needs a `text`; the template is left as it was"
                            ),
                        });
                        None
                    }
                },
                _ => {
                    issues.push(Issue {
                        line,
                        message: format!(
                            "`send.templates.{name}` must be a table with a `text`; the template is left as it was"
                        ),
                    });
                    None
                }
            };
            if let Some(text) = text {
                self.replace(&name, &text);
            }
        }
        issues
    }
}

/// Fills the placeholders `{selection}`, `{path}`, `{line}` and
/// `{language}` of `text`. The template is scanned once: what is put in
/// is never scanned again. Values go in as they are, but that a line feed
/// (or CR LF) at the end of the selection is left out where `text` goes on
/// with one:
/// whole lines selected do not add a blank line. A name in braces that is
/// not a placeholder stays and is listed in `unknown`; braces around
/// anything else are literal text.
pub fn render(text: &str, fill: &Fill) -> Rendered {
    let mut out = String::with_capacity(text.len());
    let mut unknown: Vec<String> = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let name_len = after
            .bytes()
            .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
            .count();
        if name_len > 0 && after[name_len..].starts_with('}') {
            let name = &after[..name_len];
            match name {
                "selection" => {
                    let goes_on = &after[name_len + 1..];
                    let ends_there = goes_on.starts_with('\n') || goes_on.starts_with("\r\n");
                    let selection = &fill.selection;
                    let lines = selection
                        .strip_suffix("\r\n")
                        .or_else(|| selection.strip_suffix('\n'));
                    out.push_str(lines.filter(|_| ends_there).unwrap_or(selection));
                }
                "path" => out.push_str(&fill.path),
                "line" => out.push_str(&fill.line.to_string()),
                "language" => out.push_str(fill.language.as_deref().unwrap_or("")),
                _ => {
                    out.push('{');
                    out.push_str(name);
                    out.push('}');
                    if !unknown.iter().any(|seen| seen == name) {
                        unknown.push(name.to_owned());
                    }
                }
            }
            rest = &after[name_len + 1..];
        } else {
            out.push('{');
            rest = after;
        }
    }
    out.push_str(rest);
    Rendered { text: out, unknown }
}
