//! Link hints: `hints.show`, `hints.type` and `hints.cancel`.
//!
//! `hints.show` gives every link with a run on a visible layout line a
//! label from the hint alphabet (default [`DEFAULT_ALPHABET`], the home
//! row), computed here from the visible range: the core never learns
//! about the screen. Labels are prefix-free and all of one length, the
//! shortest that fits the number of labels: one key up to the size of
//! the alphabet, then two. Links to the same target share a label.
//!
//! While hints are active the core's key context stack has `hints` on
//! top (see [`release`] and [`apply`], called by the front end around
//! the pane layer's own sync, so that the pane layer only ever pops its
//! own entry, decision P26). `hints.type` takes one key per call and
//! narrows the candidates; a label typed in full follows its link at
//! once through `view.follow`; a key that no label continues with ends
//! the hints, as does `hints.cancel`. An upper-case key is the lower-case
//! one for now: "open in the other pane" waits for a contract that
//! defines it. The hints end too when the document is laid out again.
//!
//! A row's labels are drawn once its text is ([`draw`]), so that each is
//! whole whatever follows its link. While a label is typed, what is left of
//! those that still match is placed anew: shorter labels are nearer to
//! their links, and there is room for more of them.

use std::collections::HashMap;
use std::ops::Range;

use pathlamp_core::Session;
use pathlamp_core::command::{
    CommandSpec, Context, Error, Layer, NoParams, RegisterError, Registry, Stability,
};
use ratatui::buffer::{Buffer, CellWidth};
use ratatui::layout::Rect;
use ratatui::style::Style;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::link::visible_links;
use crate::view::ViewState;

/// The hint alphabet unless the client says otherwise: the home row,
/// letters only, the same on a Nordic keyboard as on a US one.
pub const DEFAULT_ALPHABET: &str = "asdfghjkl";

/// The hints in effect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Hints {
    /// The label of each hinted link's id.
    labels: HashMap<String, String>,
    /// The keys typed so far.
    typed: String,
}

impl Hints {
    /// The part of the label of link `id` still to type, if the link is
    /// still a candidate.
    pub(crate) fn remaining(&self, id: &str) -> Option<&str> {
        self.labels.get(id)?.strip_prefix(self.typed.as_str())
    }
}

/// `count` prefix-free labels of one length over `alphabet`: the
/// shortest length that holds them (at least 1), in alphabet order.
/// An alphabet of fewer than two distinct keys cannot hold more than
/// one label per length and is used as the default instead.
pub(crate) fn assign(count: usize, alphabet: &[char]) -> Vec<String> {
    let base = alphabet.len().max(1);
    let mut length = 1;
    let mut capacity = base;
    while capacity < count && base > 1 {
        length += 1;
        capacity = capacity.saturating_mul(base);
    }
    (0..count)
        .map(|mut n| {
            let mut label = vec![alphabet[0]; length];
            for slot in label.iter_mut().rev() {
                *slot = alphabet[n % base];
                n /= base;
            }
            label.into_iter().collect()
        })
        .collect()
}

/// Where the labels of a row of `width` columns start: `labels` are, in the
/// order of their links, the first column of each link that is seen and the
/// label's width. A label starts there, or right after the one before it if
/// that is further right; those that would pass the right edge move left
/// together, only as far as needed. With more labels than the row has room
/// for, the first that fit whole have a start, from column 0 on.
fn starts(labels: &[(u16, u16)], width: u16) -> Vec<u16> {
    let ends = labels.iter().scan(0u16, |end, &(_, wide)| {
        *end = end.saturating_add(wide);
        Some(*end)
    });
    let fit = ends.take_while(|&end| end <= width).count();
    let crowded = fit < labels.len();
    let mut end = 0;
    let mut starts = Vec::with_capacity(fit);
    for &(first, wide) in &labels[..fit] {
        let start = if crowded { end } else { first.max(end) };
        starts.push(start);
        end = start.saturating_add(wide);
    }
    let mut right = width;
    for (start, &(_, wide)) in starts.iter_mut().zip(labels).rev() {
        // What is left of it has room for the labels before.
        *start = (*start).min(right - wide);
        right = *start;
    }
    starts
}

/// Draws the labels of one row over its text, which has the cells `row`:
/// `labels` are the cell of the screen each link is first seen at and what
/// is left to type, in the order of the links ([`starts`]).
pub(crate) fn draw(buffer: &mut Buffer, row: Rect, labels: &[(u16, &str)], style: Style) {
    let sizes: Vec<(u16, u16)> = labels
        .iter()
        .map(|(x, label)| (x.saturating_sub(row.x), label.cell_width()))
        .collect();
    for (start, (_, label)) in starts(&sizes, row.width).into_iter().zip(labels) {
        let x = row.x + start;
        blank_cut(buffer, row, x..x + label.cell_width());
        buffer.set_string(x, row.y, label, style);
    }
}

/// Makes the characters of `row` that are partly in the columns `over`
/// blanks: half a wide character is never drawn.
fn blank_cut(buffer: &mut Buffer, row: Rect, over: Range<u16>) {
    let mut x = row.x;
    while x < over.end {
        let cell = &buffer[(x, row.y)];
        let (end, style) = (x + cell.cell_width().max(1), cell.style());
        if end > over.start && (x < over.start || end > over.end) {
            for x in x..end.min(row.right()) {
                buffer[(x, row.y)].set_symbol(" ").set_style(style);
            }
        }
        x = end;
    }
}

impl ViewState {
    /// Sets the hint alphabet (the client option, default
    /// [`DEFAULT_ALPHABET`]). Duplicates are dropped; fewer than two
    /// distinct keys leave the alphabet as it is.
    pub fn set_hint_alphabet(&mut self, alphabet: &str) {
        let mut keys: Vec<char> = Vec::new();
        for key in alphabet.chars() {
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
        if keys.len() >= 2 {
            self.hint_alphabet = keys;
        }
    }
}

/// Takes the `hints` context off the key stack, if the front end put
/// it there: before the pane layer syncs.
pub(crate) fn release(session: &mut Session) {
    let view = view_of(session);
    if std::mem::take(&mut view.hints_applied) {
        session.key_contexts_mut().pop();
    }
}

/// Puts the `hints` context on top of the key stack while hints are
/// active: after the pane layer synced.
pub(crate) fn apply(session: &mut Session) {
    let view = view_of(session);
    if view.active().hints.is_some() {
        view.hints_applied = true;
        session
            .key_contexts_mut()
            .push("hints".parse().expect("`hints` is a key context"));
    }
}

fn view_of(session: &mut Session) -> &mut ViewState {
    session
        .state_mut::<ViewState>()
        .expect("the session has the view extension (pathlamp_tui::register)")
}

#[derive(Deserialize, JsonSchema)]
struct TypeParams {
    /// One key: a character of the hint alphabet, in either case.
    key: String,
}

#[derive(Serialize, JsonSchema)]
struct Label {
    /// What to type.
    label: String,
    /// The ids of the links it leads to; several when they share a
    /// target.
    links: Vec<String>,
    /// The target they share, as the link gives it.
    target: String,
}

#[derive(Serialize, JsonSchema)]
struct ShowResult {
    /// The labels, in the order of the links on screen.
    labels: Vec<Label>,
}

#[derive(Serialize, JsonSchema)]
struct Pending {
    /// Always `pending`: the hints go on.
    kind: &'static str,
    /// The keys typed so far.
    typed: String,
    /// How many labels the keys typed still lead to.
    candidates: usize,
}

#[derive(Serialize, JsonSchema)]
struct Cancelled {}

fn inactive() -> Error {
    Error::nothing_to_do(
        "hints.inactive",
        "no hints are shown: start with `hints.show`",
    )
}

/// Registers the `hints.*` commands.
pub(crate) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register_with_context(
        CommandSpec::new(
            "hints.show",
            Layer::View,
            Stability::Unstable,
            "Labels every link on screen with a key sequence from the hint \
             alphabet (default `asdfghjkl`): one key up to the alphabet's \
             size, two beyond that, none a prefix of another, and links to \
             the same target share a label. The labels are drawn over the \
             links and the key context is `hints`. Returns `labels`, each \
             with its `label`, `links` and `target`. Error 1002 \
             (hints.no_links) when no link is on screen, error 1006 \
             (view.no_client) when no client is attached.",
        ),
        |context: &mut Context<'_, ViewState>, _: NoParams| {
            let view = context.state_mut();
            let rows = view.active_rows()?;
            let ids: Vec<String> = visible_links(view.active(), rows)
                .into_iter()
                .map(|(id, _)| id.to_owned())
                .collect();
            if ids.is_empty() {
                return Err(Error::nothing_to_do(
                    "hints.no_links",
                    "no link is on screen",
                ));
            }
            let alphabet = view.hint_alphabet.clone();
            let listed = context.dispatch("doc.links", json!({}))?;
            let target_of = |id: &str| {
                listed["links"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|link| link["id"] == id)
                    .and_then(|link| link["target"].as_str())
                    .unwrap_or_default()
                    .to_owned()
            };
            let mut groups: Vec<(String, Vec<String>)> = Vec::new();
            for id in ids {
                let target = target_of(&id);
                match groups.iter_mut().find(|(t, _)| *t == target) {
                    Some((_, links)) => links.push(id),
                    None => groups.push((target, vec![id])),
                }
            }
            let names = assign(groups.len(), &alphabet);
            let mut labels = HashMap::new();
            let mut shown = Vec::new();
            for ((target, links), label) in groups.into_iter().zip(names) {
                for id in &links {
                    labels.insert(id.clone(), label.clone());
                }
                shown.push(Label {
                    label,
                    links,
                    target,
                });
            }
            context.state_mut().active_mut().hints = Some(Hints {
                labels,
                typed: String::new(),
            });
            Ok::<_, Error>(ShowResult { labels: shown })
        },
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "hints.type",
            Layer::View,
            Stability::Unstable,
            "Types one key (`key`, one call per key) of a hint label. A \
             label typed in full follows its link at once, as `view.follow` \
             does, and returns its result; otherwise returns `kind` \
             `pending` with the keys `typed` and the `candidates` left. An \
             upper-case key is the lower-case one. A key no label continues \
             with ends the hints: error 1002 (hints.no_match). Error 1002 \
             (hints.inactive) when no hints are shown, error 1002 \
             (hints.bad_key) for more than one key.",
        ),
        |context: &mut Context<'_, ViewState>, params: TypeParams| {
            let view = context.state_mut();
            let mut chars = params.key.chars();
            let (Some(typed), None) = (chars.next(), chars.next()) else {
                return Err(Error::invalid_params(
                    "hints.bad_key",
                    "`key` is one key per call",
                ));
            };
            let Some(mut hints) = view.active_mut().hints.take() else {
                return Err(inactive());
            };
            let key = if view.hint_alphabet.contains(&typed) {
                typed
            } else {
                typed.to_lowercase().next().unwrap_or(typed)
            };
            hints.typed.push(key);
            let candidates = hints
                .labels
                .values()
                .filter(|label| label.starts_with(&hints.typed))
                .collect::<std::collections::HashSet<_>>()
                .len();
            if candidates == 0 {
                return Err(Error::nothing_to_do(
                    "hints.no_match",
                    format!("no hint starts with `{}`", hints.typed),
                ));
            }
            let chosen = hints
                .labels
                .iter()
                .filter(|(_, label)| **label == hints.typed)
                .map(|(id, _)| id.clone())
                .min();
            let Some(link) = chosen else {
                let typed = hints.typed.clone();
                context.state_mut().active_mut().hints = Some(hints);
                return Ok::<Value, Error>(json!(Pending {
                    kind: "pending",
                    typed,
                    candidates,
                }));
            };
            let focus = &mut context.state_mut().active_mut().focus;
            let before = focus.replace(link.clone());
            let result = crate::link::follow_from_here(context, &link);
            // A link that opened something is left behind with its layout;
            // one that opened nothing moved the reader nowhere.
            context.state_mut().active_mut().focus = before;
            result
        },
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "hints.cancel",
            Layer::View,
            Stability::Unstable,
            "Ends the hints without following a link; the view is as it \
             was before `hints.show`. Error 1002 (hints.inactive) when no \
             hints are shown.",
        ),
        |view: &mut ViewState, _: NoParams| {
            view.active_mut().hints.take().ok_or_else(inactive)?;
            Ok::<_, Error>(Cancelled {})
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use ratatui::style::Modifier;

    fn alphabet() -> Vec<char> {
        DEFAULT_ALPHABET.chars().collect()
    }

    proptest! {
        #[test]
        fn labels_are_unique_prefix_free_and_of_one_length(count in 0usize..400) {
            let labels = assign(count, &alphabet());
            prop_assert_eq!(labels.len(), count);
            for (i, a) in labels.iter().enumerate() {
                prop_assert_eq!(a.chars().count(), labels[0].chars().count());
                for b in &labels[i + 1..] {
                    prop_assert!(!a.starts_with(b.as_str()) && !b.starts_with(a.as_str()));
                }
            }
        }
    }

    #[test]
    fn a_label_starts_at_its_link_or_after_the_label_before_it() {
        assert!(starts(&[], 10).is_empty());
        assert_eq!(starts(&[(3, 2), (7, 2)], 10), [3, 7]);
        assert_eq!(starts(&[(3, 2), (4, 2), (5, 2)], 10), [3, 5, 7]);
    }

    #[test]
    fn labels_that_would_pass_the_edge_move_left_as_far_as_needed() {
        assert_eq!(starts(&[(9, 2)], 10), [8]);
        assert_eq!(starts(&[(1, 2), (5, 2), (8, 2), (9, 2)], 10), [1, 4, 6, 8]);
        assert_eq!(starts(&[(8, 2), (9, 2)], 4), [0, 2]);
    }

    #[test]
    fn a_crowded_row_has_the_first_labels_that_fit_from_its_edge_on() {
        assert_eq!(starts(&[(2, 2), (3, 2), (4, 2)], 5), [0, 2]);
        assert!(starts(&[(0, 2)], 1).is_empty());
        assert!(starts(&[(0, 1)], 0).is_empty());
    }

    proptest! {
        #[test]
        fn labels_are_whole_and_in_order(
            mut firsts in proptest::collection::vec(0u16..40, 0..20),
            wide in 1u16..4,
            width in 0u16..40,
        ) {
            firsts.sort_unstable();
            let labels: Vec<(u16, u16)> = firsts.into_iter().map(|first| (first, wide)).collect();
            let starts = starts(&labels, width);
            prop_assert_eq!(starts.len(), labels.len().min((width / wide).into()));
            prop_assert!(starts.windows(2).all(|two| two[0] + wide <= two[1]));
            prop_assert!(starts.last().is_none_or(|last| last + wide <= width));
        }
    }

    /// The symbols of `text` with `labels` drawn over it; its first column
    /// is not of the row the labels have.
    fn drawn(text: &str, labels: &[(u16, &str)]) -> Vec<String> {
        let mut buffer = Buffer::with_lines([text]);
        let area = buffer.area;
        let row = Rect::new(1, 0, area.width - 1, 1);
        draw(&mut buffer, row, labels, Style::new().bold());
        let symbols = buffer.content.iter().map(|cell| cell.symbol().to_owned());
        symbols.collect()
    }

    #[test]
    fn of_a_wide_character_that_a_label_covers_half_nothing_is_left() {
        assert_eq!(
            drawn("|漢b漢c", &[(2, "as")]),
            ["|", " ", "a", "s", "漢", " ", "c"]
        );
        assert_eq!(
            drawn("|ab漢c", &[(2, "as")]),
            ["|", "a", "a", "s", " ", "c"]
        );
        assert_eq!(
            drawn("|漢漢c", &[(2, "as")]),
            ["|", " ", "a", "s", " ", "c"]
        );
    }

    /// The cell a covered character leaves is as the rest of its row.
    #[test]
    fn the_blank_beside_a_label_has_the_style_of_the_character() {
        let mut buffer = Buffer::empty(Rect::new(0, 0, 4, 1));
        buffer.set_string(0, 0, "a漢b", Style::new().reversed());
        draw(
            &mut buffer,
            Rect::new(0, 0, 4, 1),
            &[(0, "as")],
            Style::new().bold(),
        );
        assert_eq!(buffer[(2, 0)].symbol(), " ");
        assert!(buffer[(2, 0)].modifier.contains(Modifier::REVERSED));
    }

    #[test]
    fn labels_never_leave_the_cells_of_the_text() {
        assert_eq!(drawn("|abc", &[(3, "as"), (3, "ad")]), ["|", "a", "s", "c"]);
    }

    #[test]
    fn one_key_up_to_the_alphabet_size_then_two() {
        assert!(assign(9, &alphabet()).iter().all(|l| l.len() == 1));
        assert!(assign(10, &alphabet()).iter().all(|l| l.len() == 2));
        assert!(assign(81, &alphabet()).iter().all(|l| l.len() == 2));
        assert!(assign(82, &alphabet()).iter().all(|l| l.len() == 3));
    }
}
