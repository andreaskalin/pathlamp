//! Token classes on a laid-out code block: the highlighter's spans,
//! byte ranges of the document text with a `token.*` class, put on the
//! runs that show that text.

use std::ops::Range;

use codeless_text::WidthOptions;

use crate::Layout;

/// A byte range of the document text and the token class of the code
/// it covers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenSpan {
    pub range: Range<usize>,
    pub class: String,
}

/// Gives the text of `layout`'s code that `tokens` cover their classes.
pub fn apply_tokens(_layout: &mut Layout, _tokens: &[TokenSpan], _width: WidthOptions) {}
