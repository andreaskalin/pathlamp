//! The help pane: what is bound and what it does, generated.
//!
//! The content is read when the pane opens: `keys.effective` for the
//! bindings of each context and `rpc.discover` for the descriptions,
//! joined by command name by [`codeless_core::help`], so it is the
//! cheat sheet of `keys.effective format=markdown` with a summary per
//! row. A command bound but missing from `rpc.discover` is listed with
//! a visible marker, never left out.
//!
//! The pane has a cursor of its own (`docs/decisions.md`, P29), moved
//! with `pane.move`; `pane.filter` narrows the entries to those whose
//! text contains the filter, keeping the heading of each context that
//! has one left, and `pane.find` moves the cursor. None of them touches
//! the document, its search state included.

use codeless_core::command::Context;
use codeless_core::help::{Binding, Section, sections};
use ratatui::buffer::Buffer;
use serde_json::{Value, json};

use crate::style::{cell_style, overlaid};
use crate::view::ViewState;

/// The pane's name.
pub(crate) const NAME: &str = "help";

/// The contexts, in the order of the cheat sheet.
const CONTEXTS: [&str; 7] = [
    "document", "toc", "dir", "results", "prompt", "hints", "select",
];

/// One line of the pane: a context's heading or one of its rows.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Line {
    heading: bool,
    text: String,
}

/// What the pane lists and where its cursor is.
#[derive(Debug, Default)]
pub(crate) struct Help {
    lines: Vec<Line>,
    cursor: usize,
    /// The text `pane.filter` narrows the rows to; empty for none.
    filter: String,
    /// Where the cursor was when the filter began.
    before: Option<usize>,
}

impl Help {
    /// Takes the sections to list; the cursor goes to the first line.
    pub(crate) fn load(&mut self, sections: Vec<Section>) {
        self.filter.clear();
        self.before = None;
        self.cursor = 0;
        self.lines = sections
            .into_iter()
            .flat_map(|section| {
                let heading = Line {
                    heading: true,
                    text: section.context,
                };
                let rows = section.entries.into_iter().map(|entry| Line {
                    heading: false,
                    text: entry.text(),
                });
                std::iter::once(heading).chain(rows)
            })
            .collect();
    }

    /// The indices of the lines the pane lists: the rows matching the
    /// filter, and the heading of each context with such a row.
    pub(crate) fn visible(&self) -> Vec<usize> {
        let mut shown: Vec<usize> = Vec::new();
        for (index, line) in self.lines.iter().enumerate() {
            if line.heading {
                if self.filter.is_empty() {
                    shown.push(index);
                }
            } else if codeless_nav::matches(&line.text, &self.filter) {
                if !self.filter.is_empty() {
                    let heading = self.lines[..index].iter().rposition(|l| l.heading);
                    if let Some(h) =
                        heading.filter(|h| shown.last() != Some(h) && !shown.contains(h))
                    {
                        shown.push(h);
                    }
                }
                shown.push(index);
            }
        }
        shown
    }

    /// Narrows the rows to those containing `text`, ignoring case, and
    /// moves the cursor to the nearest line left. The empty text lists
    /// everything and puts the cursor back where it was when the filter
    /// began.
    pub(crate) fn set_filter(&mut self, text: &str) {
        if text.is_empty() {
            self.filter.clear();
            if let Some(before) = self.before.take() {
                self.cursor = before.min(self.lines.len().saturating_sub(1));
            }
            return;
        }
        if self.filter.is_empty() {
            self.before = Some(self.cursor);
        }
        self.filter = text.to_owned();
        let visible = self.visible();
        if let Some(&at) = visible
            .iter()
            .find(|&&i| i >= self.cursor)
            .or(visible.last())
        {
            self.cursor = at;
        }
    }

    /// Moves the cursor to the listed line containing `text` after
    /// (before) it, wrapping around; `None` when no listed line matches.
    pub(crate) fn find(&mut self, text: &str, direction: codeless_nav::Direction) -> Option<usize> {
        let visible = self.visible();
        let texts: Vec<&str> = visible
            .iter()
            .map(|&i| self.lines[i].text.as_str())
            .collect();
        let from = visible.iter().position(|&i| i == self.cursor).unwrap_or(0);
        let hit = codeless_nav::find(&texts, from, text, direction)?;
        self.cursor = visible[hit];
        Some(self.cursor)
    }

    pub(crate) fn cursor(&self) -> usize {
        self.cursor
    }

    /// Puts the cursor on line `index`, or the nearest one that exists;
    /// returns where it is.
    pub(crate) fn set_cursor(&mut self, index: usize) -> usize {
        self.cursor = index.min(self.lines.len().saturating_sub(1));
        self.cursor
    }
}

/// Reads the bindings and descriptions and loads them into the pane.
pub(crate) fn open(context: &mut Context<'_, ViewState>) {
    let contexts: Vec<(String, Vec<Binding>)> = CONTEXTS
        .iter()
        .map(|name| {
            let listed = context
                .dispatch("keys.effective", json!({ "context": name }))
                .ok();
            let bindings = listed
                .as_ref()
                .and_then(|l| l["bindings"].as_array())
                .map(|all| {
                    all.iter()
                        .filter(|b| b["context"] == *name)
                        .map(|b| Binding {
                            keys: text(&b["keys"]),
                            command: text(&b["command"]),
                            origin: text(&b["origin"]),
                        })
                        .collect()
                })
                .unwrap_or_default();
            ((*name).to_owned(), bindings)
        })
        .collect();
    let descriptions: Vec<(String, String)> = context
        .dispatch("rpc.discover", json!({}))
        .ok()
        .and_then(|d| {
            d["methods"].as_array().map(|methods| {
                methods
                    .iter()
                    .map(|m| (text(&m["name"]), text(&m["description"])))
                    .collect()
            })
        })
        .unwrap_or_default();
    context
        .state_mut()
        .help
        .load(sections(&contexts, &descriptions));
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

/// Draws the lines into the body of a pane `width` columns wide (the
/// last is the divider) starting at column `x`, on the rows `1..rows`:
/// a marker column (`>` on the cursor's line), the heading or the row
/// indented by one; the cursor's line in the `cursor.line` overlay.
pub(crate) fn draw(view: &ViewState, buffer: &mut Buffer, x: u16, width: u16, rows: u16) {
    let room = usize::from(width.saturating_sub(1));
    let body = usize::from(rows.saturating_sub(1));
    if room == 0 || body == 0 {
        return;
    }
    let help = &view.help;
    let visible = help.visible();
    let at = visible.iter().position(|&i| i == help.cursor).unwrap_or(0);
    let first = at
        .saturating_sub(body / 2)
        .min(visible.len().saturating_sub(body));
    let plain = view.theme.resolve("text");
    let overlay = view.theme.resolve("cursor.line");
    for (y, (index, line)) in
        (1..rows).zip(visible.iter().map(|&i| (i, &help.lines[i])).skip(first))
    {
        let style = if index == help.cursor {
            overlaid(plain, &overlay)
        } else {
            plain
        };
        let style = cell_style(&style);
        let text: String = line
            .text
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect();
        let mark = if index == help.cursor { '>' } else { ' ' };
        let indent = if line.heading { "" } else { " " };
        buffer.set_string(x, y, " ".repeat(room), style);
        buffer.set_stringn(x, y, format!("{mark}{indent}{text}"), room, style);
    }
}
