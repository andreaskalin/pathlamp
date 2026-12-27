//! Lists: markers, hanging indents, tight and loose spacing.
//!
//! An item is laid out under a context prefix of spaces as wide, in
//! cells, as its marker (see the builder's *context*), and the marker is the item's
//! *lead*: it takes the place of the indent on the item's first line,
//! whatever block that line belongs to. Paragraphs, code, quotes and
//! nested lists inside an item are therefore laid out by the ordinary
//! dispatch, and a nested list stacks its own marker on the parent's
//! indent.
//!
//! # Markers
//!
//! * Bullets go by the number of enclosing lists (ordered ones count):
//!   `•` `◦` `▪` under `Unicode`, `*` `-` `+` under `Basic` and `Ascii`,
//!   repeating after three levels.
//! * Ordered items are numbered from the list's `start` (1 without one)
//!   and followed by `.` (the model does not record the source's
//!   delimiter). Numbers are right-aligned to the width of the last one,
//!   so `9.` and `10.` occupy the same columns (` 9.` and `10.`) and
//!   every item's text starts in the same column.
//! * A marker is one unit of class `list.marker`, its trailing space
//!   included. A task item adds a checkbox after it, of class
//!   `list.task.done` or `list.task.todo`: `☑`/`☐` under `Unicode`,
//!   `[x]`/`[ ]` otherwise. A wrapped first paragraph lines up under its
//!   text, after the checkbox; other blocks of the item line up under
//!   the marker's end. A code block, table, quote or alert that is the
//!   item's first block starts past the checkbox on all its rows.
//! * Indentation is a `prefix` unit. Markers and indentation map to no
//!   source offset.
//!
//! # Spacing
//!
//! A tight list has no blank line between its items or between the
//! blocks of an item; a loose list has one. `blank` in this module is the
//! one place that decides, to be swapped for the shared spacing rules.

use crate::builder::{Builder, Prefix};
use crate::{Glyphs, lay_out_block, paragraph, spacing};
use pathlamp_model::{Block, BlockKind};
use pathlamp_text::width_of;

pub(crate) fn lay_out(b: &mut Builder<'_>, text: &str, list: &Block) {
    let BlockKind::List {
        ordered,
        start,
        tight,
    } = list.kind
    else {
        return;
    };
    let first_number = start.unwrap_or(1);
    let digits = number_width(first_number.saturating_add(list.children.len() as u64));
    b.list_depth += 1;
    for (i, item) in list.children.iter().enumerate() {
        if i > 0 {
            blank(b, tight, &list.id, &list.children[i - 1], item);
        }
        let marker = if ordered {
            format!(
                "{:>digits$}. ",
                first_number.saturating_add(i as u64),
                digits = digits
            )
        } else {
            format!("{} ", bullet(b.glyphs(), b.list_depth - 1))
        };
        lay_out_item(b, text, item, marker, tight);
    }
    b.list_depth -= 1;
}

fn lay_out_item(b: &mut Builder<'_>, text: &str, item: &Block, marker: String, tight: bool) {
    let BlockKind::Item { task } = item.kind else {
        // Not an item: nothing to put a marker on.
        lay_out_block(b, text, item);
        return;
    };
    let checkbox = task.map(|done| checkbox(b.glyphs(), done));
    let options = b.width_options();
    b.push_context(Prefix {
        text: " ".repeat(width_of(&marker, options)),
        class: "prefix".to_string(),
    });
    let marker = Prefix {
        text: marker,
        class: "list.marker".to_string(),
    };
    let text_first = item.children.first().is_some_and(|c| {
        matches!(
            c.kind,
            BlockKind::Paragraph | BlockKind::Math { fence: None, .. }
        )
    });
    // A frame, a table or a quote is as wide on every row: all of it is
    // indented past the checkbox, not only the first.
    let boxed_first = item.children.first().is_some_and(|c| {
        matches!(
            c.kind,
            BlockKind::Code { .. }
                | BlockKind::Math { fence: Some(_), .. }
                | BlockKind::Table { .. }
                | BlockKind::Quote
                | BlockKind::Alert { .. }
        )
    });
    // Else the checkbox goes in the lead with the marker.
    match &checkbox {
        Some(c) if !text_first && !boxed_first => b.set_lead(vec![marker, c.clone()]),
        _ => b.set_lead(vec![marker]),
    }
    for (j, child) in item.children.iter().enumerate() {
        if j > 0 {
            blank(b, tight, &item.id, &item.children[j - 1], child);
        }
        match (&checkbox, j) {
            (Some(c), 0) if text_first => {
                let indent = Prefix {
                    text: " ".repeat(width_of(&c.text, options)),
                    class: "prefix".to_string(),
                };
                paragraph::lay_out_prefixed(b, text, child, std::slice::from_ref(c), &[indent]);
            }
            (Some(c), 0) if boxed_first => {
                b.push_context(Prefix {
                    text: " ".repeat(width_of(&c.text, options)),
                    class: "prefix".to_string(),
                });
                b.set_lead(vec![c.clone()]);
                lay_out_block(b, text, child);
                b.flush_lead(&item.id, item.source.start.offset);
                b.pop_context();
            }
            _ => lay_out_block(b, text, child),
        }
    }
    b.flush_lead(&item.id, item.source.start.offset);
    b.pop_context();
}

/// A blank line between blocks of a loose list.
fn blank(b: &mut Builder<'_>, tight: bool, owner: &str, previous: &Block, next: &Block) {
    if !tight {
        spacing::blank_lines(
            b,
            owner,
            Some(previous),
            next,
            spacing::nested_blank_lines(),
        );
    }
}

fn bullet(glyphs: Glyphs, depth: usize) -> char {
    let set = match glyphs {
        Glyphs::Unicode => ['•', '◦', '▪'],
        Glyphs::Basic | Glyphs::Ascii => ['*', '-', '+'],
    };
    set[depth % set.len()]
}

fn checkbox(glyphs: Glyphs, done: bool) -> Prefix {
    let (text, class) = match (glyphs, done) {
        (Glyphs::Unicode, true) => ("☑ ", "list.task.done"),
        (Glyphs::Unicode, false) => ("☐ ", "list.task.todo"),
        (_, true) => ("[x] ", "list.task.done"),
        (_, false) => ("[ ] ", "list.task.todo"),
    };
    Prefix {
        text: text.to_string(),
        class: class.to_string(),
    }
}

/// Digits of `n - 1`, the last number of a list that ends before `n`.
fn number_width(n: u64) -> usize {
    (n - 1).max(1).to_string().len()
}
