//! Headings and rules.
//!
//! # Headings
//!
//! A heading keeps its literal marker: `## Title` is laid out as
//! `## Title`, ATX or setext alike (a setext heading has no `#` in its
//! source, and gets the same prefix). The prefix, `#` repeated `level`
//! times and a space, is a run of class `heading.N.prefix` at the start
//! of the first line; it is not from the source, so its cells map to no
//! source offset, and the text after it maps as in a paragraph. A
//! heading that wraps hangs under its text: the other lines start with
//! spaces of class `prefix`, as wide as the prefix.
//!
//! The text is laid out like a paragraph, with every class moved under
//! the heading: plain text is `heading.N`, and inline markup is
//! `heading.N.<inline class>` (`heading.2.strong`,
//! `heading.2.code.inline`). A theme resolves a class by dropping its
//! last segments until one is known, so `heading.N` alone styles the
//! whole heading. The level is clamped to 1 to 6.
//!
//! # Rules
//!
//! A rule is a short line of `─` under the `unicode` and `basic` glyph
//! sets and of `-` under `ascii`: [`RULE_WIDTH`] characters, or the room
//! that the containers' prefix leaves of the layout width if that is
//! smaller, and one glyph where it leaves none. The length is in cells:
//! where ambiguous characters are drawn wide, the rule is as many `─` as
//! fit, and a space for a cell left over. The run has class `rule`. Every cell
//! maps to the start of the rule's source, so a position in the source
//! shows at the start of the rule.
//!
//! Ported in behaviour, not code, from markless (heading `#` prefix, the
//! short rule); markless is MIT licensed.

use crate::builder::{Builder, Prefix, fill};
use crate::{Glyphs, paragraph};
use pathlamp_model::{Block, BlockKind};

/// The length of a rule, in characters, at a width that allows it.
pub const RULE_WIDTH: usize = 5;

pub(crate) fn lay_out(b: &mut Builder<'_>, text: &str, block: &Block) {
    let BlockKind::Heading { level } = block.kind else {
        return;
    };
    let level = level.clamp(1, 6);
    let marker = format!("{} ", "#".repeat(level as usize));
    let first = Prefix {
        class: format!("heading.{level}.prefix"),
        text: marker.clone(),
    };
    let next = Prefix {
        text: " ".repeat(marker.len()),
        class: "prefix".to_string(),
    };
    let start = b.lines.len();
    paragraph::lay_out_prefixed(b, text, block, &[first], &[next]);
    let base = format!("heading.{level}");
    for line in &mut b.lines[start..] {
        // The leading runs that are prefixes (container prefixes, then the
        // heading's own) are not the heading's text. Their class tells them:
        // having no source does not, as what is added round an image has
        // none either.
        let prefixes = line.runs.iter().take_while(|r| is_prefix(&r.class));
        let prefixes = prefixes.count();
        for run in line.runs.own_mut().iter_mut().skip(prefixes) {
            run.class = match run.class.as_str() {
                "text" => base.clone(),
                other => format!("{base}.{other}"),
            };
        }
    }
}

/// Whether `class` is that of a prefix: an indent, a hanging indent or a
/// heading's marker, a quote's or an alert's bar, a list's marker.
fn is_prefix(class: &str) -> bool {
    matches!(class, "prefix" | "quote.bar")
        || class.ends_with(".prefix")
        || class.starts_with("list.")
        || class.starts_with("alert.")
}

pub(crate) fn lay_out_rule(b: &mut Builder<'_>, block: &Block) {
    let (start, end) = (block.source.start.offset, block.source.end.offset);
    let dash = match b.glyphs() {
        Glyphs::Ascii => "-",
        Glyphs::Unicode | Glyphs::Basic => "─",
    };
    b.begin(&block.id, start);
    let prefix = b.context_width();
    let room = b.width().saturating_sub(prefix);
    let rule = if room == 0 && prefix > 0 {
        dash.to_string()
    } else {
        fill(dash, RULE_WIDTH.min(room), b.width_options())
    };
    for g in pathlamp_text::graphemes(&rule) {
        b.push(g, start..end, "rule", None);
    }
    b.end(end);
}
