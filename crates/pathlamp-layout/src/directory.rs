//! A `line` block of a `directory` document (`docs/architecture.md`,
//! "A directory entry says what it is"): the quiet tree.
//!
//! The block's own line is laid out like a paragraph of its spans, each
//! in the class of what it is: the indent stays `text`; the `link` span
//! is the entry's name, `dir.directory` for a directory, `dir.file` for
//! a file or a symlink, `dir.hidden` for a hidden entry whatever its
//! role, and `dir.error` for an entry that could not be read (an error
//! wins over hidden); the text after the name is the error message, in
//! `dir.hidden` (dim). The name keeps its link id: the theme draws a
//! run of a `dir` class as that class only, with no link look. The
//! entry's children (the expanded folder's) are laid out after its line.
//! The line wraps at the width less the layout's `entry_lead` and the
//! entry's own indent (two columns a level), its name hanging under its
//! first column; every row maps to the entry's own source line. It
//! wraps, unless the layout's `wrap_lines` is off:
//! then it is one line however wide.

use crate::builder::{Builder, Prefix};
use crate::{inline, lay_out_block, paragraph};
use pathlamp_model::{Block, EntryRole, SpanKind};

pub(crate) fn lay_out(b: &mut Builder<'_>, text: &str, block: &Block) {
    let entry = block.entry.as_ref().expect("a block with an entry");
    let name = if entry.error.is_some() {
        "dir.error"
    } else if entry.hidden {
        "dir.hidden"
    } else if entry.role == EntryRole::Directory {
        "dir.directory"
    } else {
        "dir.file"
    };
    let mut own = Block {
        children: Vec::new(),
        ..block.clone()
    };
    let mut after_name = false;
    for span in &mut own.spans {
        if span.kind == SpanKind::Link {
            span.class = Some(name.to_owned());
            after_name = true;
        } else if after_name {
            span.class = Some("dir.hidden".to_owned());
        }
    }
    if b.wraps_lines() {
        let width = b.width();
        // The indent is a prefix of every row, not leading whitespace
        // of the line, which wrapping drops when the name does not fit
        // after it: the name wraps at the width less the client's lead
        // and the indent, and hangs under its first column.
        let named = own.spans.iter().position(|s| s.kind == SpanKind::Link);
        let indent: String = own
            .spans
            .drain(..named.unwrap_or(0))
            .map(|span| span.text)
            .collect();
        let prefix = |text: String| Prefix {
            text,
            class: "text".to_owned(),
        };
        let hang = [prefix(" ".repeat(indent.chars().count()))];
        let first = [prefix(indent)];
        b.set_width(width.saturating_sub(b.entry_lead()).max(1));
        paragraph::lay_out_prefixed(b, text, &own, &first, &hang);
        b.set_width(width);
    } else {
        // Cut, not wrapped: one line to an entry, as the layout's
        // `wrap_lines` says for any `line` block.
        b.begin(&own.id, own.source.start.offset);
        inline::spans(b, text, &own.spans);
        b.end(own.source.end.offset);
    }
    for child in &block.children {
        lay_out_block(b, text, child);
    }
}
