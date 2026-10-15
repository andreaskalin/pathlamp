//! A layout as plain text: the one call behind `codeless render`, which
//! a client without a screen (the virtual client) makes too.

use codeless_model::Document;

use crate::oracle::{Glyphs, Layout, LayoutOptions, layout};

/// The text of each line of `layout`: its runs concatenated, with
/// trailing whitespace removed. The runs are sanitised, so so is this.
pub fn plain_lines(layout: &Layout) -> Vec<String> {
    layout
        .lines
        .iter()
        .map(|line| {
            let text: String = line.runs.iter().map(|run| run.text.as_str()).collect();
            text.trim_end().to_owned()
        })
        .collect()
}

/// Lays `document` out at `width` columns and returns its plain lines:
/// [`layout`] followed by [`plain_lines`].
pub fn render_plain(
    document: &Document,
    width: usize,
    options: &LayoutOptions,
    glyphs: Glyphs,
) -> Vec<String> {
    plain_lines(&layout(document, width, options, glyphs))
}
