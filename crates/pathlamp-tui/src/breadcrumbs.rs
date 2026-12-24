//! The breadcrumbs bar: the first row of the screen.
//!
//! It shows what `nav.breadcrumbs` returns for the session's current
//! document: the path segments from the project root, then the heading
//! trail at the cursor (`docs/decisions.md`, P30), for example
//! `pathlamp › docs › architecture.md  ·  Architecture › Process model`.
//! The bar is always shown in phase 2 (P12); it has no toggle and no key.
//!
//! The data is read by [`refresh`], which the loop calls after every
//! dispatch: `nav.breadcrumbs` is asked again only when the session's
//! generation or the cursor's source line (what `nav.update` was told)
//! differ from what the last answer was read for; when only the line does,
//! only the trail is read, as the segments are looked up in the file
//! system. [`draw`] is a function of that data and the view state.
//!
//! Separators come from the glyph set: `›` and `·` with the Unicode
//! glyphs, `>` and `|` otherwise. When the row is too narrow the
//! leading path segments give way first, to an ellipsis, so that the
//! current document and the innermost heading stay visible; if the last
//! segment and the trail still do not fit, the whole text loses its
//! beginning. Names come from the file system and from documents: they
//! are cleaned of control characters before they are drawn.

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use ratatui::buffer::Buffer;
use serde_json::{Value, json};

use crate::status::{clean, ellipsis, text_width, truncate_left};
use crate::style::cell_style;
use crate::view::ViewState;

/// What the bar shows, and what it was read for.
#[derive(Default)]
pub(crate) struct Crumbs {
    /// The generation and the cursor's source line the data is for;
    /// `None` before the first read.
    key: Option<(u64, Option<usize>)>,
    segments: Vec<String>,
    trail: Vec<String>,
}

/// Reads `nav.breadcrumbs` again when the generation or the cursor line
/// of the active view changed since the data was read.
pub(crate) fn refresh(session: &mut Session) {
    let generation = session.generation();
    let view = session
        .state_mut::<ViewState>()
        .expect("the session has the view extension (pathlamp_tui::register)");
    let key = (generation, view.active().cursor_source_line());
    if view.crumbs.key == Some(key) {
        return;
    }
    if matches!(view.crumbs.key, Some((read, _)) if read == generation) {
        let trail = session.heading_trail();
        let crumbs = &mut session
            .state_mut::<ViewState>()
            .expect("the session has the view extension (pathlamp_tui::register)")
            .crumbs;
        crumbs.key = Some(key);
        crumbs.trail = trail.iter().map(|text| clean(text)).collect();
        return;
    }
    let answer = session.dispatch("nav.breadcrumbs", json!({})).ok();
    let view = session
        .state_mut::<ViewState>()
        .expect("the session has the view extension (pathlamp_tui::register)");
    view.crumbs = Crumbs {
        key: Some(key),
        segments: names(answer.as_ref(), "segments", "name"),
        trail: names(answer.as_ref(), "heading_trail", "text"),
    };
}

fn names(answer: Option<&Value>, list: &str, field: &str) -> Vec<String> {
    answer
        .and_then(|a| a[list].as_array())
        .into_iter()
        .flatten()
        .filter_map(|item| item[field].as_str())
        .map(clean)
        .collect()
}

/// The glyph separators: between names, and between the path and the
/// trail.
fn separators(glyphs: Glyphs) -> (&'static str, &'static str) {
    match glyphs {
        Glyphs::Unicode => (" \u{203a} ", "  \u{b7}  "),
        Glyphs::Basic | Glyphs::Ascii => (" > ", "  |  "),
    }
}

/// The text of the bar fitted to `room` columns, as the path part and
/// the trail part (with the separator before it); see the module docs.
fn fit(crumbs: &Crumbs, glyphs: Glyphs, room: usize) -> (String, String) {
    let (name_sep, part_sep) = separators(glyphs);
    let dots = ellipsis(glyphs);
    let trail = if crumbs.trail.is_empty() {
        String::new()
    } else {
        format!("{part_sep}{}", crumbs.trail.join(name_sep))
    };
    let count = crumbs.segments.len();
    for first in 0..count.max(1) {
        let mut path = crumbs.segments[first.min(count)..].join(name_sep);
        if first > 0 {
            path = format!("{dots}{name_sep}{path}");
        }
        if text_width(&path) + text_width(&trail) <= room {
            return (path, trail);
        }
    }
    let all = format!("{}{trail}", crumbs.segments.join(name_sep));
    (truncate_left(&all, room, dots), String::new())
}

/// Draws the bar of `view` on row `y` of `buffer`.
pub(crate) fn draw(view: &ViewState, buffer: &mut Buffer, y: u16) {
    let width = usize::from(buffer.area.width);
    let style = |class: &str| cell_style(&view.theme.resolve(class));
    buffer.set_string(0, y, " ".repeat(width), style("status"));
    let (path, trail) = fit(&view.crumbs, view.glyphs, width.saturating_sub(2));
    let (x, _) = buffer.set_stringn(1, y, &path, width.saturating_sub(2), style("status"));
    let room = width.saturating_sub(usize::from(x) + 1);
    buffer.set_stringn(x, y, &trail, room, style("status.position"));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn crumbs(segments: &[&str], trail: &[&str]) -> Crumbs {
        Crumbs {
            key: None,
            segments: segments.iter().map(|s| (*s).to_owned()).collect(),
            trail: trail.iter().map(|s| (*s).to_owned()).collect(),
        }
    }

    #[test]
    fn everything_is_shown_when_it_fits() {
        let c = crumbs(&["pathlamp", "docs", "a.md"], &["Architecture", "Process"]);
        assert_eq!(
            fit(&c, Glyphs::Unicode, 80),
            (
                "pathlamp \u{203a} docs \u{203a} a.md".into(),
                "  \u{b7}  Architecture \u{203a} Process".into()
            )
        );
    }

    #[test]
    fn leading_segments_give_way_first() {
        let c = crumbs(&["pathlamp", "docs", "a.md"], &["Architecture"]);
        let (path, trail) = fit(&c, Glyphs::Ascii, 30);
        assert_eq!(path, "... > a.md");
        assert_eq!(trail, "  |  Architecture");
    }

    #[test]
    fn the_whole_text_loses_its_beginning_as_a_last_resort() {
        let c = crumbs(&["a", "document-with-a-long-name.md"], &["A heading"]);
        let (path, trail) = fit(&c, Glyphs::Unicode, 20);
        assert_eq!(trail, "");
        assert!(path.starts_with('\u{2026}') && path.ends_with("A heading"));
        assert!(text_width(&path) <= 20);
    }

    #[test]
    fn nothing_is_drawn_wider_than_its_room() {
        let c = crumbs(&["日本語", "ディレクトリ", "x.md"], &["見出し", "もっと"]);
        for room in 0..60 {
            let (path, trail) = fit(&c, Glyphs::Unicode, room);
            assert!(text_width(&path) + text_width(&trail) <= room, "{room}");
        }
    }
}
