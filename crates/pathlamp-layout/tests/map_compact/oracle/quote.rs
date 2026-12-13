//! Quotes and alerts: a bar in front of every line.
//!
//! A quote's children are laid out by the ordinary dispatch under a
//! context prefix, the *bar* (see the builder's *context*): `│ ` under
//! `Unicode` and `Basic`, `| ` under `Ascii`. Every line of every child
//! therefore carries it: wrapped continuation lines, lines after a
//! `break`, the lines of nested lists, code and headings, and the blank
//! lines between children. A quote in a quote stacks one bar per level
//! (`│ │ `), and a quote in a list item sits after the item's marker and
//! indent (`• │ `).
//!
//! * The bar is a unit of class `quote.bar`; it is not from the source
//!   and maps to no offset.
//! * Children are separated by [`spacing::nested_blank_lines`] blank
//!   lines, which keep the bar. A quote with no children is one line, its
//!   bar.
//!
//! # Alerts
//!
//! An alert is a quote whose bar has class `alert.<kind>` and whose
//! first line is a label: `Note`, `Tip`, `Important`, `Warning` or
//! `Caution`, of class `alert.<kind>.title`. The label is followed by
//! the alert's children with no blank line between. The label maps to
//! the letters of the `[!KIND]` marker in the alert's first source line,
//! one character to one letter (`[!tip]` gives `Tip` over `tip`); when
//! the marker cannot be found, its cells map to the start of the alert.
//! A title written after the marker (`[!TIP] Lower case`) is shown in
//! place of the kind's name (`Lower case`), trimmed, in the same class,
//! each grapheme mapped to its own source. The label or title wraps like
//! text at narrow widths.

use crate::oracle::builder::{Builder, Prefix};
use crate::oracle::{Glyphs, lay_out_block, spacing};
use pathlamp_model::{AlertKind, Block, BlockKind};
use pathlamp_text::graphemes;

pub(crate) fn lay_out(b: &mut Builder<'_>, text: &str, block: &Block) {
    let alert = match block.kind {
        BlockKind::Alert { alert } => Some(alert),
        _ => None,
    };
    let class = alert.map_or("quote.bar".to_string(), |a| format!("alert.{}", kind(a)));
    b.push_context(Prefix {
        text: bar(b.glyphs()).to_string(),
        class,
    });
    let start = block.source.start.offset;
    if let Some(alert) = alert {
        label(b, text, block, alert);
    } else if block.children.is_empty() {
        b.begin(&block.id, start);
        b.end(block.source.end.offset);
    }
    for (i, child) in block.children.iter().enumerate() {
        if i > 0 {
            let previous = Some(&block.children[i - 1]);
            spacing::blank_lines(b, &child.id, previous, child, spacing::nested_blank_lines());
        }
        lay_out_block(b, text, child);
    }
    b.pop_context();
}

/// The label line of an alert: its title if it has one, else the kind's
/// name.
fn label(b: &mut Builder<'_>, text: &str, block: &Block, alert: AlertKind) {
    let name = kind(alert);
    let shown = format!("{}{}", name[..1].to_uppercase(), &name[1..]);
    let (start, end) = (block.source.start.offset, block.source.end.offset);
    let line_end = text[start..end].find('\n').map_or(end, |n| start + n);
    let line = &text[start..line_end];
    let class = format!("alert.{name}.title");
    // (grapheme, source range) pairs.
    let mut units: Vec<(&str, std::ops::Range<usize>)> = Vec::new();
    match marker(line) {
        Some((open, close)) => {
            let title = line[close + 1..].trim();
            if title.is_empty() {
                let exact = line[open..close].eq_ignore_ascii_case(&shown);
                units.extend(graphemes(&shown).enumerate().map(|(i, g)| {
                    let at = if exact { start + open + i } else { start };
                    (g, at..if exact { at + 1 } else { at })
                }));
            } else {
                let mut at = start
                    + close
                    + 1
                    + (line[close + 1..].len() - line[close + 1..].trim_start().len());
                for g in graphemes(title) {
                    units.push((g, at..at + g.len()));
                    at += g.len();
                }
            }
        }
        None => units.extend(graphemes(&shown).map(|g| (g, start..start))),
    }
    b.set_wrap(&[], &[]);
    b.begin(&block.id, start);
    for (g, source) in units {
        b.push(g, source, &class, None);
    }
    b.end(line_end);
    b.clear_wrap();
}

/// The offsets in `line` of the `[!` marker's letters and of its `]`.
fn marker(line: &str) -> Option<(usize, usize)> {
    let open = line.find("[!")? + 2;
    let close = open + line[open..].find(']')?;
    Some((open, close))
}

fn kind(alert: AlertKind) -> &'static str {
    match alert {
        AlertKind::Note => "note",
        AlertKind::Tip => "tip",
        AlertKind::Important => "important",
        AlertKind::Warning => "warning",
        AlertKind::Caution => "caution",
    }
}

fn bar(glyphs: Glyphs) -> &'static str {
    match glyphs {
        Glyphs::Unicode | Glyphs::Basic => "│ ",
        Glyphs::Ascii => "| ",
    }
}
