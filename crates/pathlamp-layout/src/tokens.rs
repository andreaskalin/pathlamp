//! Token classes on laid-out code and formulas: the highlighter's spans,
//! byte ranges of the document text with a `token.*` class, put on the
//! runs that show that text.
//!
//! Only runs of class `code.block` and of formulas (`math.block`,
//! `math.inline` and the classes that end in `.math.inline`) change: a
//! code block's frame, its language label and everything else keep their
//! classes. Each grapheme of such a run takes the class of the token span
//! that holds the source offset its cell maps to (the position map's
//! [`to_source`](crate::PositionMap::to_source)), or keeps the run's
//! class; a zero-width grapheme goes with the one before it. Neighbouring
//! graphemes of one class stay one run; each keeps the link of the run it
//! is from. The text, the lines and the position map are unchanged. Spans
//! are not expected to overlap; where they do, the one that starts last
//! wins.

use std::ops::Range;

use pathlamp_text::{WidthOptions, grapheme_width, graphemes};

use crate::{Cell, Layout, Run};

/// Whether tokens apply to a run of `class`: code, or the TeX of a formula.
fn takes_tokens(class: &str) -> bool {
    matches!(class, "code.block" | "math.block" | "math.inline") || class.ends_with(".math.inline")
}

/// A byte range of the document text and the token class of the code
/// it covers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenSpan {
    pub range: Range<usize>,
    pub class: String,
}

/// Those of `tokens`, sorted by their start, that [`apply_tokens`] needs for
/// a layout of the text `bytes`: those that start in it, and the last one
/// that starts above, which may reach into it.
pub fn tokens_in(tokens: &[TokenSpan], bytes: Range<usize>) -> &[TokenSpan] {
    let above = tokens.partition_point(|t| t.range.start <= bytes.start);
    let end = tokens.partition_point(|t| t.range.start < bytes.end);
    &tokens[above.saturating_sub(1).min(end)..end]
}

/// Gives the text of `layout`'s code and formulas that `tokens` cover their classes;
/// see the module documentation. `width` must be the width options the
/// layout was made with.
pub fn apply_tokens(layout: &mut Layout, tokens: &[TokenSpan], width: WidthOptions) {
    let mut sorted: Vec<&TokenSpan> = tokens.iter().collect();
    sorted.sort_by_key(|t| t.range.start);
    let class_at = |offset: usize| {
        let i = sorted.partition_point(|t| t.range.start <= offset);
        i.checked_sub(1)
            .map(|i| sorted[i])
            .filter(|t| offset < t.range.end)
            .map(|t| t.class.as_str())
    };
    let cells = |text: &str| -> usize { graphemes(text).map(|g| grapheme_width(g, width)).sum() };
    for (index, line) in layout.lines.iter_mut().enumerate() {
        // What is drawn before the row takes none.
        let own = line.runs.own();
        if !own.iter().any(|run| takes_tokens(&run.class)) {
            continue;
        }
        let mut runs: Vec<Run> = Vec::with_capacity(own.len());
        let before = line.runs.before().iter();
        let mut col: usize = before.map(|run| cells(&run.text)).sum();
        for run in line.runs.take_own() {
            if !takes_tokens(&run.class) {
                col += cells(&run.text);
                runs.push(run);
                continue;
            }
            let mut pieces: Vec<Run> = Vec::new();
            for g in graphemes(&run.text) {
                let w = grapheme_width(g, width);
                let class = if w == 0 {
                    None
                } else {
                    Some(
                        layout
                            .map
                            .to_source(Cell { line: index, col })
                            .and_then(class_at)
                            .unwrap_or(&run.class),
                    )
                };
                match pieces.last_mut() {
                    Some(piece) if class.is_none_or(|class| piece.class == class) => {
                        piece.text.push_str(g);
                    }
                    _ => pieces.push(Run {
                        text: g.to_owned(),
                        class: class.unwrap_or(&run.class).to_owned(),
                        link: run.link.clone(),
                        style: run.style.clone(),
                    }),
                }
                col += w;
            }
            runs.extend(pieces);
        }
        line.runs.set_own(runs);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tokens_of_a_text_start_in_it_but_for_the_last_above() {
        let token = |range: Range<usize>| TokenSpan {
            range,
            class: "token.string".to_owned(),
        };
        let tokens = [token(0..4), token(4..8), token(10..12), token(12..20)];
        let of = |bytes| {
            let starts = tokens_in(&tokens, bytes).iter().map(|t| t.range.start);
            starts.collect::<Vec<_>>()
        };
        assert_eq!(of(0..20), [0, 4, 10, 12]);
        assert_eq!(of(4..10), [4]);
        assert_eq!(of(5..11), [4, 10]);
        assert_eq!(of(13..14), [12], "it starts above");
        assert_eq!(of(0..0), [0; 0]);
    }
}
