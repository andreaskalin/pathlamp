//! The help's key sheet at the client's width (`docs/decisions.md`,
//! P43).
//!
//! The core generates the help and knows nothing of columns:
//! `help.open` takes how many groups stand side by side, `columns`, and
//! which key context comes first, `context`. Both are the client's to
//! say, and a key bound to a bare `help.open` says neither. So whenever
//! the session's current document is a help this client did not ask
//! for, it asks again, with:
//!
//! * `columns`: one per [`COLUMN_WIDTH`] columns of the document area,
//!   at least 1 and at most [`MAX_COLUMNS`];
//! * `context`: the focused pane's, so that help opened from the `toc`
//!   lists the toc's keys first; `cursor` when it was opened from the
//!   cursor mode; else, with focus on the document, the one the help
//!   was opened with (its first section). For `document` that is `link`
//!   when there was something to follow and `link` has keys of its own,
//!   which it has not in the vi and emacs profiles.
//!
//! `help.open` in the help replaces it in place, so this adds nothing to
//! the history. It asks again, too, when the document area's width
//! changed and gives another count: after a resize, or a pane opening
//! or closing.
//!
//! **From the directory pane.** While it has focus the directory is
//! current and the document area keeps its file (P29). Help opened from
//! there would take the file's place in the area for good, so focus
//! first returns to the document as `esc` does: back to the directory,
//! `pane.focus name=document`, and then the help. Going back from the
//! help then returns to the file, and once more to the directory.

use pathlamp_core::Session;
use serde_json::json;

use crate::selection::LINK;
use crate::view::ViewState;

/// The columns of the document area one group of the sheet needs.
pub(crate) const COLUMN_WIDTH: u16 = 26;

/// The most groups the sheet has side by side (`help.open`).
pub(crate) const MAX_COLUMNS: u16 = 4;

/// How many groups a document area `width` columns wide holds side by
/// side.
pub(crate) fn columns(width: u16) -> u16 {
    (width / COLUMN_WIDTH).clamp(1, MAX_COLUMNS)
}

/// The help this client asked for last.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Asked {
    /// The revision `help.open` gave it.
    revision: u64,
    context: String,
    columns: u16,
}

/// The revision of the session's current document when it is the help.
fn current_help(session: &Session) -> Option<u64> {
    let document = session.current_plain()?;
    serde_json::to_value(document.kind)
        .is_ok_and(|kind| kind == "help")
        .then_some(document.revision)
}

/// The context the current help was opened with: the one its first
/// section is for.
fn context_of_help(session: &mut Session) -> Option<String> {
    let outline = session.dispatch("doc.outline", json!({})).ok()?;
    outline["headings"]
        .as_array()?
        .iter()
        .find(|heading| heading["level"] == 2)?["text"]
        .as_str()
        .map(str::to_owned)
}

/// Whether a key is bound in the context `link` itself.
fn link_has_keys(session: &mut Session) -> bool {
    let listed = session.dispatch("keys.effective", json!({ "context": LINK }));
    listed.is_ok_and(|listed| {
        let bindings = listed["bindings"].as_array();
        bindings.is_some_and(|all| all.iter().any(|bound| bound["context"] == LINK))
    })
}

fn view_of(session: &mut Session) -> &mut ViewState {
    session
        .state_mut::<ViewState>()
        .expect("the session has the view extension (pathlamp_tui::register)")
}

/// Opens the help again when the current document is a help that is not
/// the one this client asked for, or not at the columns its width gives
/// now; see the module documentation. Returns whether it did.
pub(crate) fn fit(session: &mut Session) -> bool {
    let Some(revision) = current_help(session) else {
        return false;
    };
    let view = view_of(session);
    if view.size().is_none() {
        return false;
    }
    let columns = columns(view.document_width());
    let asked = view.help_asked.take().filter(|a| a.revision == revision);
    let from_dir = view.dir_shown();
    // The cursor mode is still on here: the jump to the help ends it
    // when the view follows. So is `link`.
    let follows = view.link_applied;
    let focused = view
        .panes
        .focused_context()
        .or(view.cursor_applied.then_some("cursor"));
    let context = match asked {
        Some(asked) if asked.columns == columns => {
            view_of(session).help_asked = Some(asked);
            return false;
        }
        Some(asked) => asked.context,
        None => {
            if from_dir && session.dispatch("nav.back", json!({})).is_ok() {
                // With no file to go back to, the help replaces the
                // directory in the area as any document would.
                let _ = session.dispatch("pane.focus", json!({ "name": "document" }));
            }
            let opened_with = || {
                let context = context_of_help(session).unwrap_or_else(|| "document".to_owned());
                if context == "document" && follows && link_has_keys(session) {
                    return LINK.to_owned();
                }
                context
            };
            focused.map_or_else(opened_with, str::to_owned)
        }
    };
    let opened = session.dispatch(
        "help.open",
        json!({ "context": context, "columns": columns }),
    );
    let Some(revision) = opened.ok().and_then(|info| info["revision"].as_u64()) else {
        return false;
    };
    view_of(session).help_asked = Some(Asked {
        revision,
        context,
        columns,
    });
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_group_takes_26_columns_and_there_are_one_to_four() {
        for (width, expected) in [
            (0, 1),
            (25, 1),
            (26, 1),
            (51, 1),
            (52, 2),
            (77, 2),
            (78, 3),
            (80, 3),
            (103, 3),
            (104, 4),
            (500, 4),
        ] {
            assert_eq!(columns(width), expected, "{width}");
        }
    }
}
