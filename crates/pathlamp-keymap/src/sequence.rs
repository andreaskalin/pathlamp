//! Key sequences and counts: a binding trie and a resolver state machine.

use std::collections::HashMap;
use std::time::Duration;

use crate::{Key, KeyCode, Modifiers};

/// Highest count the resolver reports.
pub const MAX_COUNT: u32 = 99_999;
/// Default wait before a direct binding that is also a prefix resolves.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_millis(50);

/// Why a binding was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BindError {
    EmptySequence,
}

/// A trie of key sequences to command strings. Commands are opaque
/// strings in command-string form; they are never parsed here.
#[derive(Debug, Clone, Default)]
pub struct Bindings {
    root: Node,
    /// Whether a bound `esc` that begins sequences waits for them, as any
    /// other key does.
    pub(crate) esc_waits: bool,
}

#[derive(Debug, Clone, Default)]
struct Node {
    command: Option<String>,
    children: HashMap<Key, Node>,
}

/// What a key sequence is in a [`Bindings`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lookup<'a> {
    Unbound,
    Prefix,
    Command(&'a str),
    Both(&'a str),
}

/// Something a key sequence can be looked up in: a single [`Bindings`]
/// trie, or a [`ContextView`] that resolves through a fall-through chain.
pub trait KeyLookup {
    /// Classifies `keys`.
    fn lookup(&self, keys: &[Key]) -> Lookup<'_>;

    /// Whether a bound `esc` that begins sequences waits for them, as any
    /// other key does ([`Resolver::feed`]).
    fn esc_waits(&self) -> bool {
        false
    }
}

impl KeyLookup for Bindings {
    fn lookup(&self, keys: &[Key]) -> Lookup<'_> {
        Bindings::lookup(self, keys)
    }

    fn esc_waits(&self) -> bool {
        self.esc_waits
    }
}

impl Bindings {
    pub fn new() -> Self {
        Self::default()
    }

    /// Binds `command` to `keys`, replacing an earlier binding of the
    /// same sequence. A sequence may be both a binding and a prefix.
    pub fn insert(&mut self, keys: &[Key], command: impl Into<String>) -> Result<(), BindError> {
        if keys.is_empty() {
            return Err(BindError::EmptySequence);
        }
        let node = keys
            .iter()
            .fold(&mut self.root, |n, key| n.children.entry(*key).or_default());
        node.command = Some(command.into());
        Ok(())
    }

    /// Classifies `keys` against the trie. At each position a binding
    /// of the exact key wins; failing that, a `<char>` binding matches
    /// any printable character typed without ctrl or alt.
    pub fn lookup(&self, keys: &[Key]) -> Lookup<'_> {
        let mut node = &self.root;
        for key in keys {
            let child = node.children.get(key).or_else(|| {
                matches_any_char(key)
                    .then(|| node.children.get(&ANY_CHAR))
                    .flatten()
            });
            match child {
                Some(n) => node = n,
                None => return Lookup::Unbound,
            }
        }
        match (node.command.as_deref(), node.children.is_empty()) {
            (Some(c), true) => Lookup::Command(c),
            (Some(c), false) => Lookup::Both(c),
            (None, false) => Lookup::Prefix,
            (None, true) => Lookup::Unbound,
        }
    }
}

const ANY_CHAR: Key = Key {
    code: KeyCode::AnyChar,
    mods: Modifiers {
        ctrl: false,
        alt: false,
        shift: false,
    },
};

/// `esc` without a modifier.
pub(crate) const ESC: Key = Key {
    code: KeyCode::Esc,
    mods: Modifiers {
        ctrl: false,
        alt: false,
        shift: false,
    },
};

/// The text `{char}` stands for in a command bound to a sequence that
/// ends in `<char>`.
const CHAR_PLACEHOLDER: &str = "{char}";

fn matches_any_char(key: &Key) -> bool {
    matches!(key.code, KeyCode::Char(c) if !c.is_whitespace() && !c.is_control())
        && !key.mods.ctrl
        && !key.mods.alt
}

/// `command` with `{char}` replaced by the character `key` types, as a
/// command-string token that always reads back as that one-character
/// string (never as a number or boolean).
fn substitute_char(command: String, key: Option<&Key>) -> String {
    let Some(KeyCode::Char(c)) = key.map(|k| k.code) else {
        return command;
    };
    if !command.contains(CHAR_PLACEHOLDER) {
        return command;
    }
    let json = match c {
        '"' | '\\' => format!("\"\\{c}\""),
        c => format!("\"{c}\""),
    };
    // Double quotes for the command-string syntax, where `\"` and `\\`
    // are the only escapes.
    let token = format!("\"{}\"", json.replace('\\', "\\\\").replace('"', "\\\""));
    command.replace(CHAR_PLACEHOLDER, &token)
}

/// A completed sequence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolution {
    pub command: String,
    pub count: Option<u32>,
    pub keys: Vec<Key>,
}

/// The result of feeding one key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Resolved(Resolution),
    Pending { timeout: Option<Duration> },
    Reset,
    Cancelled,
}

/// The sequence and count state machine.
///
/// The resolver holds only pending state and the timeout setting; the
/// [`Bindings`] are passed to every [`feed`](Resolver::feed), so the
/// caller (contexts, layers) chooses which trie applies to each key.
/// It never reads a clock: when [`Outcome::Pending`] carries a timeout,
/// the event loop arms a timer and calls [`timeout`](Resolver::timeout)
/// if no further key arrives in time.
///
/// Rules: digits `1`-`9` typed with nothing pending start a count and
/// `0`-`9` continue it (`0` alone is an ordinary key); the count
/// saturates at [`MAX_COUNT`]. A digit that the bindings passed to this
/// `feed` bind as a key, directly or through `<char>`, is that key and
/// starts no count; a count already pending goes on whatever the
/// bindings say, since it was started where digits are counts. Digits
/// after a sequence key are ordinary keys. `esc` with anything pending
/// cancels it; otherwise it is looked
/// up like any key. A key that neither completes nor continues a
/// sequence resets everything, count included, and is not re-fed,
/// except after a `Both` pending (see [`feed`](Resolver::feed)).
#[derive(Debug, Clone)]
pub struct Resolver {
    timeout: Duration,
    count: Option<u32>,
    keys: Vec<Key>,
    fallback: Option<String>,
}

impl Default for Resolver {
    fn default() -> Self {
        Self::new()
    }
}

impl Resolver {
    /// A resolver with [`DEFAULT_TIMEOUT`].
    pub fn new() -> Self {
        Self::with_timeout(DEFAULT_TIMEOUT)
    }

    pub fn with_timeout(timeout: Duration) -> Self {
        Self {
            timeout,
            count: None,
            keys: Vec::new(),
            fallback: None,
        }
    }

    /// Drops any pending count and keys. The caller does this whenever
    /// the active context changes, so a half-typed sequence from one
    /// pane cannot complete in another.
    pub fn reset(&mut self) {
        self.clear();
    }

    /// How long the event loop waits when [`Outcome::Pending`] asks for it.
    pub fn timeout_duration(&self) -> Duration {
        self.timeout
    }

    /// Feeds one key, resolving it against `bindings`.
    ///
    /// Returns the outcomes in order; there is always at least one and
    /// the last describes the state after the key. There are two only
    /// when the pending sequence was both a binding and a prefix and
    /// `key` does not continue it: the first outcome is then
    /// [`Outcome::Resolved`] for the direct binding (with its count), and
    /// the second is the result of processing `key` from the empty state
    /// (vi behaviour), so no keystroke is lost inside the timeout window.
    /// `esc` after such a pending sequence cancels without resolving.
    ///
    /// A plain `esc` that is both, typed with nothing pending, does not
    /// wait, unless the bindings say so ([`KeyLookup::esc_waits`]): the outcomes are [`Outcome::Resolved`] for its own binding and
    /// [`Outcome::Pending`] without a timeout, and `esc` stays the start of
    /// the sequences.
    pub fn feed(&mut self, bindings: &impl KeyLookup, key: Key) -> Vec<Outcome> {
        let esc = key == ESC;
        if let Some(command) = self.fallback.take()
            && !esc
        {
            self.keys.push(key);
            let continues = bindings.lookup(&self.keys) != Lookup::Unbound;
            self.keys.pop();
            if !continues {
                let mut out = vec![Outcome::Resolved(self.take(command))];
                out.extend(self.feed(bindings, key));
                return out;
            }
        }
        // A bound `esc` that also begins sequences does not wait for
        // them: it runs at once and stays their start.
        if esc
            && self.is_empty()
            && !bindings.esc_waits()
            && let Lookup::Both(command) = bindings.lookup(&[key])
        {
            let command = command.to_string();
            self.keys.push(key);
            let resolved = Resolution {
                command,
                count: None,
                keys: vec![key],
            };
            return vec![
                Outcome::Resolved(resolved),
                Outcome::Pending { timeout: None },
            ];
        }
        vec![self.feed_one(bindings, key, esc)]
    }

    fn feed_one(&mut self, bindings: &impl KeyLookup, key: Key, esc: bool) -> Outcome {
        if !self.is_empty() && esc {
            self.clear();
            return Outcome::Cancelled;
        }
        if self.keys.is_empty()
            && let Some(digit) = count_digit(&key, self.count.is_some())
            && (self.count.is_some() || bindings.lookup(&[key]) == Lookup::Unbound)
        {
            let next = self
                .count
                .unwrap_or(0)
                .saturating_mul(10)
                .saturating_add(digit);
            self.count = Some(next.min(MAX_COUNT));
            return Outcome::Pending { timeout: None };
        }
        self.keys.push(key);
        match bindings.lookup(&self.keys) {
            Lookup::Unbound => {
                self.clear();
                Outcome::Reset
            }
            Lookup::Prefix => Outcome::Pending { timeout: None },
            Lookup::Command(command) => {
                let command = command.to_string();
                Outcome::Resolved(self.take(command))
            }
            Lookup::Both(command) => {
                self.fallback = Some(command.to_string());
                Outcome::Pending {
                    timeout: Some(self.timeout),
                }
            }
        }
    }

    /// Called when the timeout elapsed without another key: resolves the
    /// pending direct binding, if any, and clears the state either way.
    pub fn timeout(&mut self) -> Option<Resolution> {
        match self.fallback.take() {
            Some(command) => Some(self.take(command)),
            None => {
                self.clear();
                None
            }
        }
    }

    /// The count and keys typed so far, for display: `2g`, `12 ctrl-x`,
    /// `gg`. Tokens (the count, each formatted key) are joined without a
    /// separator when both are one character, otherwise with a space.
    pub fn pending(&self) -> String {
        let tokens = self
            .count
            .map(|c| c.to_string())
            .into_iter()
            .chain(self.keys.iter().map(crate::format));
        let mut out = String::new();
        let mut prev_plain = true;
        for (i, token) in tokens.enumerate() {
            let plain = token.chars().all(|c| c.is_ascii_digit()) || token.chars().count() == 1;
            if i > 0 && !(prev_plain && plain) {
                out.push(' ');
            }
            out.push_str(&token);
            prev_plain = plain;
        }
        out
    }

    /// The sequence keys typed so far, without the count.
    pub fn pending_keys(&self) -> &[Key] {
        &self.keys
    }

    /// Whether `key` leaves a lone pending `esc` behind.
    ///
    /// True when a lone `esc` is all that is pending and `key` is not
    /// `esc` and begins no sequence with it. The caller then
    /// [`reset`](Resolver::reset)s and reads the bindings anew before it
    /// feeds `key`, which so acts as itself.
    pub fn esc_lets_go(&self, bindings: &impl KeyLookup, key: Key) -> bool {
        self.count.is_none()
            && self.fallback.is_none()
            && self.keys == [ESC]
            && key != ESC
            && bindings.lookup(&[ESC, key]) == Lookup::Unbound
    }

    /// True when no count or key is pending.
    pub fn is_empty(&self) -> bool {
        self.count.is_none() && self.keys.is_empty()
    }

    fn clear(&mut self) {
        self.count = None;
        self.keys.clear();
        self.fallback = None;
    }

    fn take(&mut self, command: String) -> Resolution {
        let resolution = Resolution {
            command: substitute_char(command, self.keys.last()),
            count: self.count,
            keys: std::mem::take(&mut self.keys),
        };
        self.clear();
        resolution
    }
}

fn count_digit(key: &Key, counting: bool) -> Option<u32> {
    match key.code {
        KeyCode::Char(c) if key.mods == Modifiers::default() => {
            let d = c.to_digit(10).filter(|_| c.is_ascii_digit())?;
            (d != 0 || counting).then_some(d)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;
    use proptest::prelude::*;

    fn k(s: &str) -> Key {
        parse(s).unwrap()
    }
    fn ks(s: &str) -> Vec<Key> {
        s.split_whitespace().map(k).collect()
    }
    fn bindings(list: &[(&str, &str)]) -> Bindings {
        let mut b = Bindings::new();
        for (keys, cmd) in list {
            b.insert(&ks(keys), *cmd).unwrap();
        }
        b
    }
    fn resolved(cmd: &str, count: Option<u32>, keys: &str) -> Outcome {
        Outcome::Resolved(Resolution {
            command: cmd.into(),
            count,
            keys: ks(keys),
        })
    }
    fn feed_all(r: &mut Resolver, b: &Bindings, keys: &str) -> Outcome {
        let mut last = Outcome::Reset;
        for key in ks(keys) {
            last = feed1(r, b, key);
        }
        last
    }
    fn feed1(r: &mut Resolver, b: &Bindings, key: Key) -> Outcome {
        let mut out = r.feed(b, key);
        assert_eq!(out.len(), 1, "expected one outcome: {out:?}");
        out.remove(0)
    }

    #[test]
    fn sequence_without_bare_prefix_resolves_immediately() {
        let b = bindings(&[("g g", "view.top")]);
        let mut r = Resolver::new();
        assert_eq!(
            feed1(&mut r, &b, k("g")),
            Outcome::Pending { timeout: None }
        );
        assert_eq!(feed1(&mut r, &b, k("g")), resolved("view.top", None, "g g"));
        assert!(r.is_empty());
    }

    #[test]
    fn count_is_reported_with_the_resolution() {
        let b = bindings(&[("j", "view.scroll unit=line")]);
        let mut r = Resolver::new();
        assert_eq!(
            feed1(&mut r, &b, k("5")),
            Outcome::Pending { timeout: None }
        );
        assert_eq!(
            feed1(&mut r, &b, k("j")),
            resolved("view.scroll unit=line", Some(5), "j")
        );
        assert!(r.is_empty());
    }

    #[test]
    fn multi_digit_count_and_zero_continues_a_count() {
        let b = bindings(&[("j", "down")]);
        let mut r = Resolver::new();
        assert_eq!(
            feed_all(&mut r, &b, "1 0 j"),
            resolved("down", Some(10), "j")
        );
    }

    #[test]
    fn zero_without_count_is_an_ordinary_key() {
        let b = bindings(&[("0", "view.home")]);
        let mut r = Resolver::new();
        assert_eq!(feed1(&mut r, &b, k("0")), resolved("view.home", None, "0"));
    }

    #[test]
    fn count_is_capped() {
        let b = bindings(&[("j", "down")]);
        let mut r = Resolver::new();
        assert_eq!(
            feed_all(&mut r, &b, "9 9 9 9 9 9 9 9 9 9 9 9 j"),
            resolved("down", Some(MAX_COUNT), "j")
        );
    }

    #[test]
    fn digits_after_a_prefix_are_ordinary_keys() {
        let b = bindings(&[("g 1", "goto.one")]);
        let mut r = Resolver::new();
        assert_eq!(
            feed_all(&mut r, &b, "g 1"),
            resolved("goto.one", None, "g 1")
        );
    }

    #[test]
    fn direct_and_prefix_binding_waits_for_the_timeout() {
        let b = bindings(&[("g", "view.top"), ("g g", "view.bottom")]);
        let mut r = Resolver::new();
        assert_eq!(
            feed1(&mut r, &b, k("g")),
            Outcome::Pending {
                timeout: Some(DEFAULT_TIMEOUT)
            }
        );
        assert_eq!(
            r.timeout(),
            Some(Resolution {
                command: "view.top".into(),
                count: None,
                keys: ks("g"),
            })
        );
        assert!(r.is_empty());
    }

    #[test]
    fn direct_and_prefix_binding_continues_to_the_longer_sequence() {
        let b = bindings(&[("g", "view.top"), ("g g", "view.bottom")]);
        let mut r = Resolver::new();
        assert_eq!(
            feed_all(&mut r, &b, "g g"),
            resolved("view.bottom", None, "g g")
        );
        assert_eq!(r.timeout(), None);
    }

    #[test]
    fn both_binding_then_unrelated_key_resolves_and_replays() {
        let b = bindings(&[("g", "view.top"), ("g g", "view.bottom"), ("j", "down")]);
        let mut r = Resolver::new();
        assert!(matches!(feed1(&mut r, &b, k("g")), Outcome::Pending { .. }));
        assert_eq!(
            r.feed(&b, k("j")),
            vec![resolved("view.top", None, "g"), resolved("down", None, "j")]
        );
        assert!(r.is_empty());
    }

    #[test]
    fn replay_keeps_the_count_on_the_first_resolution_only() {
        let b = bindings(&[("g", "view.top"), ("g g", "view.bottom"), ("j", "down")]);
        let mut r = Resolver::new();
        feed_all(&mut r, &b, "3 g");
        assert_eq!(
            r.feed(&b, k("j")),
            vec![
                resolved("view.top", Some(3), "g"),
                resolved("down", None, "j")
            ]
        );
    }

    #[test]
    fn replayed_key_can_start_a_count_or_be_unbound() {
        let b = bindings(&[("g", "view.top"), ("g g", "view.bottom"), ("j", "down")]);
        let mut r = Resolver::new();
        r.feed(&b, k("g"));
        assert_eq!(
            r.feed(&b, k("4")),
            vec![
                resolved("view.top", None, "g"),
                Outcome::Pending { timeout: None }
            ]
        );
        assert_eq!(r.pending(), "4");
        let mut r = Resolver::new();
        r.feed(&b, k("g"));
        assert_eq!(
            r.feed(&b, k("x")),
            vec![resolved("view.top", None, "g"), Outcome::Reset]
        );
    }

    #[test]
    fn esc_after_both_pending_cancels_without_resolving() {
        let b = bindings(&[("g", "view.top"), ("g g", "view.bottom")]);
        let mut r = Resolver::new();
        r.feed(&b, k("g"));
        assert_eq!(r.feed(&b, k("esc")), vec![Outcome::Cancelled]);
        assert!(r.is_empty());
    }

    #[test]
    fn timeout_keeps_the_count() {
        let b = bindings(&[("g", "view.top"), ("g g", "view.bottom")]);
        let mut r = Resolver::with_timeout(Duration::from_millis(120));
        assert_eq!(r.timeout_duration(), Duration::from_millis(120));
        assert_eq!(
            feed_all(&mut r, &b, "3 g"),
            Outcome::Pending {
                timeout: Some(Duration::from_millis(120))
            }
        );
        assert_eq!(r.timeout().unwrap().count, Some(3));
    }

    #[test]
    fn timeout_on_a_plain_prefix_clears_without_resolving() {
        let b = bindings(&[("g g", "view.top")]);
        let mut r = Resolver::new();
        feed1(&mut r, &b, k("g"));
        assert_eq!(r.timeout(), None);
        assert!(r.is_empty());
    }

    #[test]
    fn pending_shows_count_and_keys() {
        let b = bindings(&[("g g", "view.top")]);
        let mut r = Resolver::new();
        assert_eq!(r.pending(), "");
        feed_all(&mut r, &b, "2 g");
        assert_eq!(r.pending(), "2g");
    }

    #[test]
    fn pending_separates_named_and_modified_keys() {
        let b = bindings(&[("ctrl-x s", "save"), ("g g", "top")]);
        let mut r = Resolver::new();
        feed_all(&mut r, &b, "1 2 ctrl-x");
        assert_eq!(r.pending(), "12 ctrl-x");
        feed1(&mut r, &b, k("esc"));
        feed1(&mut r, &b, k("g"));
        assert_eq!(r.pending(), "g");
        let b2 = bindings(&[("g g g", "x")]);
        let mut r = Resolver::new();
        feed_all(&mut r, &b2, "g g");
        assert_eq!(r.pending(), "gg");
        let b3 = bindings(&[("g ctrl-x s", "x")]);
        let mut r = Resolver::new();
        feed_all(&mut r, &b3, "g ctrl-x");
        assert_eq!(r.pending(), "g ctrl-x");
    }

    #[test]
    fn esc_cancels_pending_count_and_sequence() {
        let b = bindings(&[("g g", "view.top"), ("esc", "prompt.cancel")]);
        let mut r = Resolver::new();
        feed_all(&mut r, &b, "2 g");
        assert_eq!(feed1(&mut r, &b, k("esc")), Outcome::Cancelled);
        assert!(r.is_empty());
        assert_eq!(r.pending(), "");
    }

    #[test]
    fn esc_with_nothing_pending_is_an_ordinary_key() {
        let b = bindings(&[("esc", "prompt.cancel")]);
        let mut r = Resolver::new();
        assert_eq!(
            feed1(&mut r, &b, k("esc")),
            resolved("prompt.cancel", None, "esc")
        );
    }

    #[test]
    fn unbound_sequence_resets_without_resolving() {
        let b = bindings(&[("g g", "view.top")]);
        let mut r = Resolver::new();
        feed_all(&mut r, &b, "3 g");
        assert_eq!(feed1(&mut r, &b, k("x")), Outcome::Reset);
        assert!(r.is_empty());
        assert_eq!(r.pending(), "");
        assert_eq!(feed1(&mut r, &b, k("q")), Outcome::Reset);
    }

    #[test]
    fn count_then_unbound_key_resets() {
        let b = bindings(&[("j", "down")]);
        let mut r = Resolver::new();
        feed1(&mut r, &b, k("4"));
        assert_eq!(feed1(&mut r, &b, k("x")), Outcome::Reset);
        assert!(r.is_empty());
    }

    #[test]
    fn insert_rejects_empty_sequence() {
        assert_eq!(
            Bindings::new().insert(&[], "x"),
            Err(BindError::EmptySequence)
        );
    }

    #[test]
    fn lookup_distinguishes_all_four_cases() {
        let b = bindings(&[("a", "A"), ("g g", "G"), ("h", "H"), ("h h", "HH")]);
        assert_eq!(b.lookup(&ks("a")), Lookup::Command("A"));
        assert_eq!(b.lookup(&ks("g")), Lookup::Prefix);
        assert_eq!(b.lookup(&ks("h")), Lookup::Both("H"));
        assert_eq!(b.lookup(&ks("z")), Lookup::Unbound);
        assert_eq!(b.lookup(&ks("a a")), Lookup::Unbound);
    }

    #[test]
    fn an_esc_that_is_bound_and_a_prefix_runs_at_once_and_stays_pending() {
        let b = bindings(&[("esc", "view.clear_link"), ("esc u", "search.clear")]);
        let mut r = Resolver::new();
        assert_eq!(
            r.feed(&b, k("esc")),
            [
                resolved("view.clear_link", None, "esc"),
                Outcome::Pending { timeout: None }
            ]
        );
        assert_eq!(r.pending(), "esc");
        assert_eq!(
            feed1(&mut r, &b, k("u")),
            resolved("search.clear", None, "esc u")
        );
        assert!(r.is_empty());
    }

    #[test]
    fn a_lone_esc_lets_go_of_a_key_that_begins_no_sequence_with_it() {
        let b = bindings(&[("esc", "view.clear_link"), ("esc u", "search.clear")]);
        let mut r = Resolver::new();
        r.feed(&b, k("esc"));
        for key in ["tab", "5", "j"] {
            assert!(r.esc_lets_go(&b, k(key)), "{key}");
        }
        for key in ["u", "esc"] {
            assert!(!r.esc_lets_go(&b, k(key)), "{key}");
        }
    }

    #[test]
    fn nothing_but_a_lone_esc_lets_a_key_go() {
        let b = bindings(&[("g g", "view.top"), ("esc u", "search.clear")]);
        let mut r = Resolver::new();
        assert!(!r.esc_lets_go(&b, k("j")), "nothing pending");
        r.feed(&b, k("g"));
        assert!(!r.esc_lets_go(&b, k("j")), "g pending");
        r.reset();
        r.feed(&b, k("5"));
        assert!(!r.esc_lets_go(&b, k("j")), "a count pending");
        r.feed(&b, k("esc"));
        assert!(!r.esc_lets_go(&b, k("j")), "esc took the count back");
    }

    fn arb_key() -> impl Strategy<Value = Key> {
        prop::sample::select(vec!["a", "b", "g", "0", "1", "5", "esc", "ctrl-x"]).prop_map(k)
    }

    proptest! {
        #[test]
        fn never_panics_and_ends_empty_or_resolved(
            binds in prop::collection::vec(
                (prop::collection::vec(arb_key(), 1..4), "[a-z]{1,6}"), 0..12),
            input in prop::collection::vec(arb_key(), 0..40),
        ) {
            let mut b = Bindings::new();
            let mut bound = std::collections::HashSet::new();
            for (keys, cmd) in &binds {
                b.insert(keys, cmd.clone()).unwrap();
            }
            for (keys, _) in &binds {
                if let Lookup::Command(c) | Lookup::Both(c) = b.lookup(keys) {
                    bound.insert(c.to_string());
                }
            }
            let mut r = Resolver::new();
            let mut both_keys: Option<Vec<Key>> = None;
            for key in input {
                let expect_replay = both_keys.as_ref().is_some_and(|p| {
                    let mut seq = p.clone();
                    seq.push(key);
                    key != k("esc") && b.lookup(&seq) == Lookup::Unbound
                });
                let runs_at_once = key == k("esc")
                    && r.is_empty()
                    && matches!(b.lookup(&[key]), Lookup::Both(_));
                let out = r.feed(&b, key);
                if expect_replay || runs_at_once {
                    prop_assert!(out.len() == 2);
                    prop_assert!(matches!(out[0], Outcome::Resolved(_)));
                } else {
                    prop_assert!(out.len() == 1);
                }
                for o in &out {
                    if let Outcome::Resolved(res) = o {
                        prop_assert!(bound.contains(&res.command));
                    }
                }
                both_keys = match out.last() {
                    Some(Outcome::Pending { timeout: Some(_) }) => {
                        Some(r.pending_keys().to_vec())
                    }
                    _ => None,
                };
            }
            if let Some(res) = r.timeout() {
                prop_assert!(bound.contains(&res.command));
            }
            prop_assert!(r.is_empty());
            prop_assert_eq!(r.pending(), "");
        }
    }
}
