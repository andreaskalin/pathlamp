//! A layout as plain text: the one call behind `pathlamp render`, which
//! a client without a screen (the virtual client) makes too.

use pathlamp_model::Document;

use crate::{Glyphs, Layout, LayoutOptions, layout_in_parts};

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
/// those of its [`layout`](crate::layout), which is made and dropped in
/// parts.
pub fn render_plain(
    document: &Document,
    width: usize,
    options: &LayoutOptions,
    glyphs: Glyphs,
) -> Vec<String> {
    let mut lines = Vec::new();
    layout_in_parts(document, width, options, glyphs, |part, _| {
        lines.extend(plain_lines(&part));
    });
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use pathlamp_text::TextStore;

    #[test]
    fn lines_are_the_runs_concatenated_without_trailing_whitespace() {
        let doc = Document::from_text("a.txt", TextStore::from_bytes(b"one  \ntwo\n"));
        let lines = render_plain(&doc, 20, &LayoutOptions::default(), Glyphs::Unicode);
        let shown: Vec<_> = lines.iter().filter(|l| !l.is_empty()).collect();
        assert_eq!(shown, ["one", "two"]);
    }
}
