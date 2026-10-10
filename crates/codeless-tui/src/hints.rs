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
//! The same context and the same two commands take the answer to the
//! question of `nav.external_open = ask` ([`crate::external`]): while it
//! is open, `hints.type key=y` is yes, any other key no, and
//! `hints.cancel` no.

use std::collections::HashMap;

use codeless_core::Session;
use codeless_core::command::{
    CommandSpec, Context, Error, Layer, RegisterError, Registry, Stability,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::link::visible_links;
use crate::view::{NoParams, ViewState};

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
/// active, or the question of `nav.external_open = ask` is open (its
/// answer is one key too): after the pane layer synced.
pub(crate) fn apply(session: &mut Session) {
    let view = view_of(session);
    if view.active().hints.is_some() || view.question.is_some() {
        view.hints_applied = true;
        session
            .key_contexts_mut()
            .push("hints".parse().expect("`hints` is a key context"));
    }
}

fn view_of(session: &mut Session) -> &mut ViewState {
    session
        .state_mut::<ViewState>()
        .expect("the session has the view extension (codeless_tui::register)")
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
             (hints.bad_key) for more than one key. While the client asks \
             whether to copy an external URL (`nav.external_open` is \
             `ask`) the key is the answer instead: `y` copies it and \
             returns `kind` `external` with the `url`, any other key \
             closes the question and returns `kind` `dismissed`.",
        ),
        |context: &mut Context<'_, ViewState>, params: TypeParams| {
            let yes = params.key == "y";
            if let Some(url) = crate::external::answer(context, yes) {
                return Ok(crate::external::answered(&url, yes));
            }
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
            let before = context.state_mut().active_mut().focus.replace(link);
            let result = context.dispatch("view.follow", json!({}));
            if result.is_err() {
                context.state_mut().active_mut().focus = before;
            }
            result
        },
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "hints.cancel",
            Layer::View,
            Stability::Unstable,
            "Ends the hints without following a link; the view is as it \
             was before `hints.show`. An open question about an external \
             URL (`nav.external_open` is `ask`) is closed instead, \
             answered no. Error 1002 (hints.inactive) when neither is \
             shown.",
        ),
        |view: &mut ViewState, _: NoParams| {
            if view.question.take().is_some() {
                view.set_message(None);
                return Ok(Cancelled {});
            }
            view.active_mut().hints.take().ok_or_else(inactive)?;
            Ok::<_, Error>(Cancelled {})
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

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
    fn one_key_up_to_the_alphabet_size_then_two() {
        assert!(assign(9, &alphabet()).iter().all(|l| l.len() == 1));
        assert!(assign(10, &alphabet()).iter().all(|l| l.len() == 2));
        assert!(assign(81, &alphabet()).iter().all(|l| l.len() == 2));
        assert!(assign(82, &alphabet()).iter().all(|l| l.len() == 3));
    }
}
