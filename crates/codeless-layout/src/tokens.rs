//! Token classes on a laid-out code block: the highlighter's spans,
//! byte ranges of the document text with a `token.*` class, put on the
//! runs that show that text.
//!
//! Only runs of class `code.block` change: a code block's frame, its
//! language label and everything outside code keep their classes. Each
//! grapheme of a code run takes the class of the token span that holds
//! the source offset its cell maps to (the position map's
//! [`to_source`](crate::PositionMap::to_source)), or keeps `code.block`;
//! a zero-width grapheme goes with the one before it. Neighbouring
//! graphemes of one class stay one run. The text, the lines and the
//! position map are unchanged. Spans are not expected to overlap; where
//! they do, the one that starts last wins.

use std::ops::Range;

use codeless_text::{WidthOptions, grapheme_width, graphemes};

use crate::{Cell, Layout, Run};

/// The class of the code runs tokens apply to.
const CODE: &str = "code.block";

/// A byte range of the document text and the token class of the code
/// it covers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenSpan {
    pub range: Range<usize>,
    pub class: String,
}

/// Gives the text of `layout`'s code that `tokens` cover their classes;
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
    for (index, line) in layout.lines.iter_mut().enumerate() {
        if !line.runs.iter().any(|run| run.class == CODE) {
            continue;
        }
        let mut col = 0;
        let mut runs: Vec<Run> = Vec::with_capacity(line.runs.len());
        for run in std::mem::take(&mut line.runs) {
            if run.class != CODE {
                col += graphemes(&run.text)
                    .map(|g| grapheme_width(g, width))
                    .sum::<usize>();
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
                            .unwrap_or(CODE),
                    )
                };
                match pieces.last_mut() {
                    Some(piece) if class.is_none_or(|class| piece.class == class) => {
                        piece.text.push_str(g);
                    }
                    _ => pieces.push(Run {
                        text: g.to_owned(),
                        class: class.unwrap_or(CODE).to_owned(),
                        link: run.link.clone(),
                        style: run.style.clone(),
                    }),
                }
                col += w;
            }
            runs.extend(pieces);
        }
        line.runs = runs;
    }
}
