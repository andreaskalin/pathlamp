//! A rule in a quote or a list item stops at the layout width: the
//! containers' prefix counts. Every width from 4 to 100 is laid out, with
//! both ambiguous widths and the Unicode and Ascii glyphs, and measured by
//! `line_width` with the options the layout got.

mod common;

use common::{doc, text};
use pathlamp_layout::{Glyphs, LayoutOptions, Line, layout, line_width};
use pathlamp_text::{AmbiguousWidth, width_of};

/// The cells of a rule where there is room for them all.
const RULE_CELLS: usize = 5;

/// One layout of a document's rule in a container.
struct Drawn {
    /// What was laid out, for a failure's message.
    case: String,
    width: usize,
    /// The cells of the containers' prefix before the rule.
    prefix: usize,
    /// The rule itself, without the prefix.
    rule: String,
    /// Its cells.
    cells: usize,
    /// The cells of one glyph of the rule.
    glyph: usize,
    /// The dash of the glyph set.
    dash: char,
}

fn options(ambiguous: AmbiguousWidth) -> LayoutOptions {
    let mut o = LayoutOptions::default();
    o.width.ambiguous = ambiguous;
    o
}

/// The one rule of `md` at every width, ambiguous width and glyph set.
fn every_layout(md: &str) -> Vec<Drawn> {
    let mut out = Vec::new();
    for ambiguous in [AmbiguousWidth::Narrow, AmbiguousWidth::Wide] {
        let o = options(ambiguous);
        for (glyphs, dash) in [(Glyphs::Unicode, '─'), (Glyphs::Ascii, '-')] {
            for width in 4..=100 {
                let l = layout(&doc(md), width, &o, glyphs);
                let case = format!("{md:?} at width {width}, {ambiguous:?}, {glyphs:?}");
                let is_rule = |line: &&Line| line.runs.iter().any(|r| r.class == "rule");
                let rules: Vec<&Line> = l.lines.iter().filter(is_rule).collect();
                assert_eq!(rules.len(), 1, "{case}: not one rule line");
                let mut before = rules[0].clone();
                let at = before.runs.iter().position(|r| r.class == "rule");
                let after = before.runs.split_off(at.expect("a rule run"));
                assert!(!before.runs.is_empty(), "{case}: no prefix");
                assert!(
                    after.iter().all(|r| r.class == "rule"),
                    "{case}: something after the rule: {:?}",
                    text(rules[0])
                );
                let rule: String = after.iter().map(|r| r.text.as_str()).collect();
                out.push(Drawn {
                    case,
                    width,
                    prefix: line_width(&before, &o),
                    cells: width_of(&rule, o.width),
                    glyph: width_of(&dash.to_string(), o.width),
                    rule,
                    dash,
                });
            }
        }
    }
    out
}

/// Where the containers leave room, the rule is `RULE_CELLS` cells or
/// the room if that is less, as at the top level with the width.
fn fits_the_room(md: &str) {
    let mut wrong = Vec::new();
    for d in every_layout(md) {
        let room = d.width.saturating_sub(d.prefix);
        if room == 0 {
            continue;
        }
        let dashes = d.rule.chars().filter(|&c| c == d.dash).count();
        let ok = d.cells == RULE_CELLS.min(room)
            && dashes == d.cells / d.glyph
            && d.rule.chars().all(|c| c == d.dash || c == ' ');
        if !ok {
            wrong.push(format!(
                "{}: prefix {}, rule {:?} is {} wide",
                d.case, d.prefix, d.rule, d.cells
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong, the first:\n{}",
        wrong.len(),
        wrong[..wrong.len().min(6)].join("\n")
    );
}

#[test]
fn a_rule_in_a_quote_stops_at_the_width() {
    fits_the_room("> ---\n");
    fits_the_room("> [!NOTE]\n> ---\n");
}

#[test]
fn a_rule_in_a_bullet_item_stops_at_the_width() {
    // On the marker's line, and on a later line of the item.
    fits_the_room("- ***\n");
    fits_the_room("- a\n\n  ---\n");
}

#[test]
fn a_rule_in_a_numbered_item_stops_at_the_width() {
    fits_the_room("1. ***\n");
    fits_the_room("10. a\n\n    ---\n");
}

#[test]
fn a_rule_in_a_quote_in_a_list_stops_at_the_width() {
    fits_the_room("- > ---\n");
    fits_the_room("1. a\n\n   > ---\n");
}

#[test]
fn a_rule_in_nested_quotes_stops_at_the_width() {
    fits_the_room("> > ---\n");
    fits_the_room("> > > ---\n");
}

/// Where the containers leave no cell, one glyph of the rule is drawn
/// past the edge, as a paragraph or a code block there draws one
/// character a line.
#[test]
fn a_rule_with_no_room_left_is_one_glyph() {
    let mut wrong = Vec::new();
    let mut seen = 0;
    for md in ["> > ---\n", "> > > ---\n", "- > ---\n"] {
        for d in every_layout(md) {
            if d.width > d.prefix {
                continue;
            }
            seen += 1;
            if d.rule != d.dash.to_string() {
                wrong.push(format!(
                    "{}: prefix {}, rule {:?}",
                    d.case, d.prefix, d.rule
                ));
            }
        }
    }
    assert!(seen > 0, "no case without room");
    assert!(
        wrong.is_empty(),
        "{} of {seen} wrong, the first:\n{}",
        wrong.len(),
        wrong[..wrong.len().min(6)].join("\n")
    );
}

/// A rule in no container: five cells or the width if less, as many
/// glyphs as fit and a space for a cell left over, and nothing before it.
#[test]
fn a_rule_at_the_top_level_is_unchanged() {
    for ambiguous in [AmbiguousWidth::Narrow, AmbiguousWidth::Wide] {
        let o = options(ambiguous);
        for (glyphs, dash) in [(Glyphs::Unicode, "─"), (Glyphs::Ascii, "-")] {
            let glyph = width_of(dash, o.width);
            for width in 1..=100 {
                let l = layout(&doc("---\n"), width, &o, glyphs);
                let cells = RULE_CELLS.min(width);
                let want = dash.repeat(cells / glyph) + &" ".repeat(cells % glyph);
                let got: Vec<String> = l.lines.iter().map(text).collect();
                assert_eq!(got, [want], "width {width}, {ambiguous:?}, {glyphs:?}");
            }
        }
    }
}
