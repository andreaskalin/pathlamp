//! Configuration files: applying TOML text to the options, and finding
//! the file. Pure: text and an environment lookup in, results out; the
//! reading belongs to the caller.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::Value;
use toml::Spanned;
use toml::de::{DeTable, DeValue, ValueDeserializer};

use crate::Options;

/// One problem found in a configuration file. It never stops the rest
/// of the file from applying.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    /// The 1-based line the problem is on.
    pub line: usize,
    pub message: String,
}

/// The 1-based line of byte offset `at` in `text`.
fn line_of(text: &str, at: usize) -> usize {
    let end = at.min(text.len());
    text.as_bytes()[..end]
        .iter()
        .filter(|b| **b == b'\n')
        .count()
        + 1
}

impl Options {
    /// Applies the TOML `text` to the options. A table is a dotted
    /// prefix: `[tui]` with `breadcrumbs = false` sets `tui.breadcrumbs`.
    /// Text that is not TOML changes nothing; otherwise a value that
    /// does not fit its option, and a key that is no option, are
    /// reported and skipped while every other value applies.
    pub fn apply_toml(&mut self, text: &str) -> Vec<Issue> {
        let table = match DeTable::parse(text) {
            Ok(table) => table,
            Err(error) => {
                let at = error.span().map_or(0, |span| span.start);
                return vec![Issue {
                    line: line_of(text, at),
                    message: error.message().to_owned(),
                }];
            }
        };
        let mut issues = Vec::new();
        self.apply_table(text, "", table.get_ref(), &mut issues);
        issues
    }

    fn apply_table(&mut self, text: &str, prefix: &str, table: &DeTable<'_>, out: &mut Vec<Issue>) {
        for (key, value) in table {
            let name = if prefix.is_empty() {
                key.get_ref().to_string()
            } else {
                format!("{prefix}.{}", key.get_ref())
            };
            self.apply_entry(text, &name, value, out);
        }
    }

    fn apply_entry(
        &mut self,
        text: &str,
        name: &str,
        value: &Spanned<DeValue<'_>>,
        out: &mut Vec<Issue>,
    ) {
        let line = line_of(text, value.span().start);
        if self.get(name).is_err() {
            match value.get_ref() {
                DeValue::Table(table) => self.apply_table(text, name, table, out),
                _ => out.push(Issue {
                    line,
                    message: format!("no option `{name}`"),
                }),
            }
            return;
        }
        let parsed = ValueDeserializer::parse(&text[value.span()])
            .map_err(|e| e.to_string())
            .and_then(|d| Value::deserialize(d).map_err(|e| e.to_string()));
        let result = parsed.and_then(|v| self.set(name, v).map_err(|e| e.message().to_owned()));
        if let Err(message) = result {
            out.push(Issue {
                line,
                message: format!("option `{name}`: {message}"),
            });
        }
    }
}

/// The configuration file to read: `flag` (`--config`), else
/// `$CODELESS_CONFIG`, else `$XDG_CONFIG_HOME/codeless/config.toml`
/// (an absolute `XDG_CONFIG_HOME` only), else
/// `~/.config/codeless/config.toml`. `env` looks a variable up; empty
/// values count as unset. `None` when there is nowhere to look.
pub fn config_file(flag: Option<&Path>, env: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let var = |name: &str| env(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    if let Some(flag) = flag {
        return Some(flag.to_path_buf());
    }
    if let Some(path) = var("CODELESS_CONFIG") {
        return Some(path);
    }
    let base = match var("XDG_CONFIG_HOME").filter(|p| p.is_absolute()) {
        Some(xdg) => xdg,
        None => var("HOME")?.join(".config"),
    };
    Some(base.join("codeless").join("config.toml"))
}
