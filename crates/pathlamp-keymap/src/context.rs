//! Key contexts: which pane the keys go to, and where a miss falls to.

use std::fmt;
use std::str::FromStr;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{BindError, Bindings, Key, KeyLookup, Lookup};

/// A place keys are interpreted in. Exactly the list in the
/// architecture's Keys section.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Context {
    Document,
    Toc,
    Dir,
    Results,
    Prompt,
    Pick,
    Hints,
    Ask,
    Select,
    Help,
    Cursor,
    Record,
    Link,
}

impl Context {
    /// Every context, in declaration order.
    pub const ALL: [Context; 13] = [
        Context::Document,
        Context::Toc,
        Context::Dir,
        Context::Results,
        Context::Prompt,
        Context::Pick,
        Context::Hints,
        Context::Ask,
        Context::Select,
        Context::Help,
        Context::Cursor,
        Context::Record,
        Context::Link,
    ];

    /// The lowercase name used in commands and configuration.
    pub fn name(self) -> &'static str {
        match self {
            Context::Document => "document",
            Context::Toc => "toc",
            Context::Dir => "dir",
            Context::Results => "results",
            Context::Prompt => "prompt",
            Context::Pick => "pick",
            Context::Hints => "hints",
            Context::Ask => "ask",
            Context::Select => "select",
            Context::Help => "help",
            Context::Cursor => "cursor",
            Context::Record => "record",
            Context::Link => "link",
        }
    }

    /// The context a miss falls through to: `toc`, `dir`, `results`,
    /// `select`, `help`, `cursor`, `record` and `link` fall through to
    /// `document` (a selection is extended with the document's motions,
    /// and the column cursor changes lines with them; the record view
    /// rebinds only its line steps, and `link` is the document with
    /// something to follow); the others (free-text
    /// `prompt`, `hints`, `ask`, where a yes/no question is open and
    /// every key is its answer, and `document` itself) fall through
    /// nowhere. `pick`, the finder's list on top of `prompt`, falls
    /// through to `prompt`.
    /// Siblings are never searched.
    pub fn fallback(self) -> Option<Context> {
        match self {
            Context::Toc
            | Context::Dir
            | Context::Results
            | Context::Select
            | Context::Help
            | Context::Cursor
            | Context::Record
            | Context::Link => Some(Context::Document),
            Context::Pick => Some(Context::Prompt),
            _ => None,
        }
    }

    fn index(self) -> usize {
        Context::ALL.iter().position(|c| *c == self).unwrap()
    }
}

impl fmt::Display for Context {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// A context name that is not one of the contexts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextParseError(pub String);

impl fmt::Display for ContextParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unknown context `{}`", self.0)
    }
}

impl std::error::Error for ContextParseError {}

impl FromStr for Context {
    type Err = ContextParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Context::ALL
            .into_iter()
            .find(|c| c.name() == s)
            .ok_or_else(|| ContextParseError(s.to_string()))
    }
}

/// One [`Bindings`] trie per context. Lookup goes through a context's
/// fall-through chain without copying tries.
#[derive(Debug, Clone, Default)]
pub struct Keymap {
    contexts: [Bindings; Context::ALL.len()],
}

impl Keymap {
    pub fn new() -> Self {
        Self::default()
    }

    /// Binds `command` to `keys` in `context`.
    pub fn insert(
        &mut self,
        context: Context,
        keys: &[Key],
        command: impl Into<String>,
    ) -> Result<(), BindError> {
        self.contexts[context.index()].insert(keys, command)
    }

    /// The bindings of one context alone, without fall-through.
    pub fn bindings(&self, context: Context) -> &Bindings {
        &self.contexts[context.index()]
    }

    /// Classifies `keys` for `context`; the innermost context wins. The
    /// answer is the nearest context's of the chain that binds or begins
    /// the keys typed so far, from that context alone: the fallback is
    /// asked only about keys the nearer context neither binds nor
    /// begins, and again at every further key.
    pub fn lookup(&self, context: Context, keys: &[Key]) -> Lookup<'_> {
        let mut current = Some(context);
        while let Some(c) = current {
            match self.bindings(c).lookup(keys) {
                Lookup::Unbound => current = c.fallback(),
                found => return found,
            }
        }
        Lookup::Unbound
    }

    /// A [`KeyLookup`] for the resolver, fixed on `context`.
    pub fn view(&self, context: Context) -> ContextView<'_> {
        ContextView {
            keymap: self,
            context,
        }
    }
}

/// A [`Keymap`] seen from one context; pass it to `Resolver::feed`.
#[derive(Debug, Clone, Copy)]
pub struct ContextView<'a> {
    keymap: &'a Keymap,
    context: Context,
}

impl KeyLookup for ContextView<'_> {
    fn lookup(&self, keys: &[Key]) -> Lookup<'_> {
        self.keymap.lookup(self.context, keys)
    }
}

/// The active contexts, innermost last. `document` is always at the
/// bottom and cannot be popped: [`pop`](ContextStack::pop) at the
/// bottom is a no-op returning `None`.
///
/// When the active context changes (push or pop), the caller must call
/// `Resolver::reset` so a half-typed sequence from one pane cannot
/// complete in another.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextStack {
    stack: Vec<Context>,
}

impl Default for ContextStack {
    fn default() -> Self {
        Self::new()
    }
}

impl ContextStack {
    /// A stack holding only `document`.
    pub fn new() -> Self {
        Self {
            stack: vec![Context::Document],
        }
    }

    /// Makes `context` the active one.
    pub fn push(&mut self, context: Context) {
        self.stack.push(context);
    }

    /// Removes the active context and returns it, or `None` (leaving the
    /// stack unchanged) when only the bottom `document` remains.
    pub fn pop(&mut self) -> Option<Context> {
        (self.stack.len() > 1).then(|| self.stack.pop()).flatten()
    }

    /// The top-of-stack context.
    pub fn active(&self) -> Context {
        *self.stack.last().expect("stack is never empty")
    }

    /// Number of contexts on the stack, at least one.
    pub fn depth(&self) -> usize {
        self.stack.len()
    }

    /// The contexts a key typed now is looked up in, nearest first: the
    /// active one, then where a miss falls through. Each falls through
    /// to its [`Context::fallback`], except `select` right above
    /// `record` or `help`: it falls through to that one first, so that
    /// its keys still work while something is selected (in the record
    /// view the line steps move a table row, and `q` leaves the help
    /// rather than closes the viewer), and from there to `document`.
    pub fn chain(&self) -> Vec<Context> {
        let mut chain = vec![self.active()];
        let under = self.stack.len().checked_sub(2).map(|i| self.stack[i]);
        if self.active() == Context::Select {
            chain.extend(under.filter(|under| matches!(under, Context::Record | Context::Help)));
        }
        while let Some(next) = chain.last().and_then(|c| c.fallback()) {
            chain.push(next);
        }
        chain
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Outcome, Resolution, Resolver, parse};
    use proptest::prelude::*;

    fn k(s: &str) -> Key {
        parse(s).unwrap()
    }
    fn ks(s: &str) -> Vec<Key> {
        s.split_whitespace().map(k).collect()
    }
    fn keymap(list: &[(Context, &str, &str)]) -> Keymap {
        let mut m = Keymap::new();
        for (c, keys, cmd) in list {
            m.insert(*c, &ks(keys), *cmd).unwrap();
        }
        m
    }

    #[test]
    fn document_binding_resolves_from_toc() {
        let m = keymap(&[(Context::Document, "j", "view.down")]);
        assert_eq!(
            m.lookup(Context::Toc, &ks("j")),
            Lookup::Command("view.down")
        );
    }

    #[test]
    fn prompt_does_not_fall_through() {
        let m = keymap(&[(Context::Document, "j", "view.down")]);
        assert_eq!(m.lookup(Context::Prompt, &ks("j")), Lookup::Unbound);
        assert_eq!(m.lookup(Context::Hints, &ks("j")), Lookup::Unbound);
        assert_eq!(m.lookup(Context::Ask, &ks("j")), Lookup::Unbound);
    }

    #[test]
    fn select_falls_through_to_document() {
        let m = keymap(&[
            (Context::Document, "j", "view.down"),
            (Context::Document, "y", "doc.y"),
            (Context::Select, "y", "sel.y"),
        ]);
        assert_eq!(
            m.lookup(Context::Select, &ks("j")),
            Lookup::Command("view.down")
        );
        assert_eq!(
            m.lookup(Context::Select, &ks("y")),
            Lookup::Command("sel.y")
        );
    }

    #[test]
    fn record_falls_through_to_document() {
        let record: Context = "record".parse().expect("`record` is a key context");
        assert_eq!(record.name(), "record");
        assert_eq!(record.fallback(), Some(Context::Document));
        let m = keymap(&[
            (Context::Document, "j", "view.down"),
            (Context::Document, "x", "view.record"),
            (record, "j", "view.record_step"),
        ]);
        assert_eq!(
            m.lookup(record, &ks("j")),
            Lookup::Command("view.record_step")
        );
        assert_eq!(m.lookup(record, &ks("x")), Lookup::Command("view.record"));
        assert_eq!(
            m.lookup(Context::Document, &ks("j")),
            Lookup::Command("view.down")
        );
    }

    #[test]
    fn select_right_above_record_falls_through_to_record_then_document() {
        let mut stack = ContextStack::new();
        assert_eq!(stack.chain(), [Context::Document]);
        stack.push(Context::Record);
        assert_eq!(stack.chain(), [Context::Record, Context::Document]);
        stack.push(Context::Select);
        assert_eq!(
            stack.chain(),
            [Context::Select, Context::Record, Context::Document]
        );
        let mut stack = ContextStack::new();
        stack.push(Context::Toc);
        stack.push(Context::Select);
        assert_eq!(stack.chain(), [Context::Select, Context::Document]);
        let mut stack = ContextStack::new();
        stack.push(Context::Record);
        stack.push(Context::Cursor);
        assert_eq!(stack.chain(), [Context::Cursor, Context::Document]);
    }

    #[test]
    fn select_right_above_help_falls_through_to_help_then_document() {
        let mut stack = ContextStack::new();
        stack.push(Context::Help);
        stack.push(Context::Select);
        assert_eq!(
            stack.chain(),
            [Context::Select, Context::Help, Context::Document]
        );
        let mut stack = ContextStack::new();
        stack.push(Context::Help);
        stack.push(Context::Cursor);
        assert_eq!(stack.chain(), [Context::Cursor, Context::Document]);
    }

    #[test]
    fn cursor_falls_through_to_document() {
        let cursor: Context = "cursor".parse().expect("`cursor` is a key context");
        assert_eq!(cursor.name(), "cursor");
        assert_eq!(cursor.fallback(), Some(Context::Document));
        let m = keymap(&[
            (Context::Document, "j", "view.down"),
            (Context::Document, "w", "pane.next"),
            (cursor, "w", "word.next"),
            (Context::Select, "y", "sel.y"),
        ]);
        assert_eq!(m.lookup(cursor, &ks("j")), Lookup::Command("view.down"));
        assert_eq!(m.lookup(cursor, &ks("w")), Lookup::Command("word.next"));
        assert_eq!(
            m.lookup(Context::Document, &ks("w")),
            Lookup::Command("pane.next")
        );
        assert_eq!(m.lookup(cursor, &ks("y")), Lookup::Unbound);
    }

    #[test]
    fn push_then_pop_restores_document() {
        let mut s = ContextStack::new();
        assert_eq!(s.active(), Context::Document);
        s.push(Context::Dir);
        assert_eq!(s.active(), Context::Dir);
        assert_eq!(s.pop(), Some(Context::Dir));
        assert_eq!(s.active(), Context::Document);
    }

    #[test]
    fn popping_the_bottom_is_a_no_op() {
        let mut s = ContextStack::new();
        assert_eq!(s.pop(), None);
        assert_eq!(s.active(), Context::Document);
        assert_eq!(s.depth(), 1);
    }

    #[test]
    fn nearest_binding_wins() {
        let m = keymap(&[
            (Context::Document, "j", "view.down"),
            (Context::Dir, "j", "dir.next"),
        ]);
        assert_eq!(
            m.lookup(Context::Dir, &ks("j")),
            Lookup::Command("dir.next")
        );
        assert_eq!(
            m.lookup(Context::Document, &ks("j")),
            Lookup::Command("view.down")
        );
    }

    #[test]
    fn siblings_are_never_searched() {
        let m = keymap(&[(Context::Toc, "x", "toc.x")]);
        assert_eq!(m.lookup(Context::Dir, &ks("x")), Lookup::Unbound);
        assert_eq!(m.lookup(Context::Results, &ks("x")), Lookup::Unbound);
    }

    #[test]
    fn fallback_rules() {
        for c in [
            Context::Toc,
            Context::Dir,
            Context::Results,
            Context::Select,
        ] {
            assert_eq!(c.fallback(), Some(Context::Document));
        }
        for c in [
            Context::Document,
            Context::Prompt,
            Context::Hints,
            Context::Ask,
        ] {
            assert_eq!(c.fallback(), None);
        }
    }

    #[test]
    fn names_round_trip_through_parse_display_and_serde() {
        for c in Context::ALL {
            assert_eq!(c.to_string().parse::<Context>(), Ok(c));
            let json = serde_json::to_string(&c).unwrap();
            assert_eq!(json, format!("\"{}\"", c.name()));
            assert_eq!(serde_json::from_str::<Context>(&json).unwrap(), c);
        }
        assert_eq!(
            "nope".parse::<Context>(),
            Err(ContextParseError("nope".into()))
        );
        let _ = schemars::schema_for!(Context);
    }

    #[test]
    fn the_nearer_context_that_binds_a_key_keeps_the_sequences_that_start_with_it() {
        let m = keymap(&[
            (Context::Toc, "g", "toc.g"),
            (Context::Document, "g g", "view.top"),
        ]);
        assert_eq!(m.lookup(Context::Toc, &ks("g")), Lookup::Command("toc.g"));
        assert_eq!(m.lookup(Context::Document, &ks("g")), Lookup::Prefix);
        let view = m.view(Context::Toc);
        let mut r = Resolver::new();
        let out = r.feed(&view, k("g"));
        assert!(matches!(&out[..], [Outcome::Resolved(x)] if x.command == "toc.g"));
        let out = r.feed(&view, k("g"));
        assert!(matches!(&out[..], [Outcome::Resolved(x)] if x.command == "toc.g"));
    }

    #[test]
    fn the_fallback_is_asked_at_every_key_about_the_keys_typed_so_far() {
        let m = keymap(&[
            (Context::Help, "g ?", "nav.back"),
            (Context::Document, "g", "view.first"),
            (Context::Document, "g g", "view.top"),
        ]);
        assert_eq!(m.lookup(Context::Help, &ks("g")), Lookup::Prefix);
        assert_eq!(
            m.lookup(Context::Help, &ks("g ?")),
            Lookup::Command("nav.back")
        );
        assert_eq!(
            m.lookup(Context::Help, &ks("g g")),
            Lookup::Command("view.top")
        );
        let view = m.view(Context::Help);
        let mut r = Resolver::new();
        assert_eq!(
            r.feed(&view, k("g")),
            vec![Outcome::Pending { timeout: None }]
        );
        let out = r.feed(&view, k("g"));
        assert!(matches!(&out[..], [Outcome::Resolved(x)] if x.command == "view.top"));
        r.feed(&view, k("g"));
        let out = r.feed(&view, k("?"));
        assert!(matches!(&out[..], [Outcome::Resolved(x)] if x.command == "nav.back"));
        r.feed(&view, k("g"));
        assert_eq!(r.feed(&view, k("x")), vec![Outcome::Reset]);
        assert!(r.is_empty());
    }

    #[test]
    fn a_nearer_prefix_hides_the_outer_binding_of_its_first_key() {
        let m = keymap(&[
            (Context::Cursor, "f x", "mode.find"),
            (Context::Document, "f", "hints.show"),
            (Context::Document, "j", "view.down"),
        ]);
        assert_eq!(m.lookup(Context::Cursor, &ks("f")), Lookup::Prefix);
        assert_eq!(
            m.lookup(Context::Cursor, &ks("f x")),
            Lookup::Command("mode.find")
        );
        assert_eq!(m.lookup(Context::Cursor, &ks("f y")), Lookup::Unbound);
        assert_eq!(
            m.lookup(Context::Cursor, &ks("j")),
            Lookup::Command("view.down")
        );
        assert_eq!(
            m.lookup(Context::Document, &ks("f")),
            Lookup::Command("hints.show")
        );
    }

    #[test]
    fn a_nearer_prefix_waits_for_ever_with_no_timeout_to_the_outer_binding() {
        let m = keymap(&[
            (Context::Cursor, "f <char>", "mode.find {char}"),
            (Context::Document, "f", "hints.show"),
        ]);
        let view = m.view(Context::Cursor);
        let mut r = Resolver::new();
        assert_eq!(
            r.feed(&view, k("f")),
            vec![Outcome::Pending { timeout: None }]
        );
        assert_eq!(r.timeout(), None);
        let mut r = Resolver::new();
        r.feed(&view, k("f"));
        let out = r.feed(&view, k("x"));
        assert!(
            matches!(&out[..], [Outcome::Resolved(x)] if x.command.starts_with("mode.find ") && x.command.contains('x'))
        );
    }

    #[test]
    fn a_binding_that_is_also_a_prefix_in_the_nearer_context_resolves_after_the_timeout() {
        let m = keymap(&[
            (Context::Toc, "g", "toc.g"),
            (Context::Toc, "g x", "toc.gx"),
            (Context::Document, "g g", "view.top"),
        ]);
        assert_eq!(m.lookup(Context::Toc, &ks("g")), Lookup::Both("toc.g"));
        let view = m.view(Context::Toc);
        let mut r = Resolver::new();
        assert!(matches!(
            r.feed(&view, k("g"))[..],
            [Outcome::Pending { timeout: Some(_) }]
        ));
        assert_eq!(r.timeout().unwrap().command, "toc.g");
    }

    #[test]
    fn resolver_uses_the_chain() {
        let m = keymap(&[
            (Context::Toc, "g", "toc.g"),
            (Context::Document, "g g", "view.top"),
            (Context::Document, "j", "view.down"),
        ]);
        let view = m.view(Context::Toc);
        let mut r = Resolver::new();
        let out = r.feed(&view, k("j"));
        assert_eq!(
            out,
            vec![Outcome::Resolved(Resolution {
                command: "view.down".into(),
                count: None,
                keys: ks("j"),
            })]
        );
        let out = r.feed(&view, k("g"));
        assert!(matches!(&out[..], [Outcome::Resolved(x)] if x.command == "toc.g"));
    }

    #[test]
    fn a_key_the_nearer_context_does_not_know_falls_through_with_its_sequence() {
        let m = keymap(&[
            (Context::Toc, "j", "toc.j"),
            (Context::Document, "g g", "view.top"),
        ]);
        let view = m.view(Context::Toc);
        let mut r = Resolver::new();
        r.feed(&view, k("g"));
        let out = r.feed(&view, k("g"));
        assert!(matches!(&out[..], [Outcome::Resolved(x)] if x.command == "view.top"));
    }

    #[test]
    fn reset_drops_a_half_typed_sequence() {
        let m = keymap(&[(Context::Document, "g g", "view.top")]);
        let mut r = Resolver::new();
        r.feed(&m.view(Context::Document), k("g"));
        assert!(!r.is_empty());
        r.reset();
        assert!(r.is_empty());
        assert_eq!(
            r.feed(&m.view(Context::Document), k("g"))[0],
            Outcome::Pending { timeout: None }
        );
    }

    #[derive(Debug, Clone)]
    enum Op {
        Push(Context),
        Pop,
    }

    fn any_context() -> impl Strategy<Value = Context> {
        (0..Context::ALL.len()).prop_map(|i| Context::ALL[i])
    }

    /// A balanced op sequence: every pop matches an earlier push.
    fn balanced() -> impl Strategy<Value = Vec<Op>> {
        proptest::collection::vec((any_context(), any::<bool>()), 0..40).prop_map(|steps| {
            let mut ops = Vec::new();
            let mut open = 0;
            for (c, push) in steps {
                if push || open == 0 {
                    ops.push(Op::Push(c));
                    open += 1;
                } else {
                    ops.push(Op::Pop);
                    open -= 1;
                }
            }
            ops.extend((0..open).map(|_| Op::Pop));
            ops
        })
    }

    /// Bindings of sequences over a small alphabet, so that sequences
    /// of two generated sets share prefixes.
    fn rules() -> impl Strategy<Value = Vec<(Vec<Key>, String)>> {
        proptest::collection::vec((proptest::collection::vec("[a-c]", 1..4), "[a-z]{3}"), 0..6)
            .prop_map(|rows| {
                rows.into_iter()
                    .map(|(keys, cmd)| (keys.iter().map(|s| k(s)).collect(), cmd))
                    .collect()
            })
    }

    proptest! {
        #[test]
        fn balanced_push_pop_returns_to_start(ops in balanced(), pre in proptest::collection::vec(any_context(), 0..4)) {
            let mut s = ContextStack::new();
            for c in pre {
                s.push(c);
            }
            let start = s.clone();
            for op in ops {
                match op {
                    Op::Push(c) => s.push(c),
                    Op::Pop => { prop_assert!(s.pop().is_some()); }
                }
            }
            prop_assert_eq!(s, start);
        }

        #[test]
        fn non_falling_contexts_never_see_document_only_bindings(
            seq in proptest::collection::vec("[a-z]", 1..4),
            probe in proptest::collection::vec("[a-z]", 1..4),
        ) {
            let keys: Vec<Key> = seq.iter().map(|s| k(s)).collect();
            let probe: Vec<Key> = probe.iter().map(|s| k(s)).collect();
            let mut m = Keymap::new();
            m.insert(Context::Document, &keys, "doc.only").unwrap();
            for c in [Context::Prompt, Context::Hints, Context::Ask] {
                prop_assert_eq!(m.lookup(c, &probe), Lookup::Unbound);
            }
        }

        #[test]
        fn the_nearer_context_wins_whenever_it_binds_or_begins_the_keys_typed_so_far(
            nearer in rules(),
            outer in rules(),
            probe in proptest::collection::vec("[a-c]", 1..4),
        ) {
            let probe: Vec<Key> = probe.iter().map(|s| k(s)).collect();
            let mut m = Keymap::new();
            let (mut near, mut far) = (Bindings::new(), Bindings::new());
            for (keys, cmd) in &nearer {
                m.insert(Context::Toc, keys, cmd.as_str()).unwrap();
                near.insert(keys, cmd.as_str()).unwrap();
            }
            for (keys, cmd) in &outer {
                m.insert(Context::Document, keys, cmd.as_str()).unwrap();
                far.insert(keys, cmd.as_str()).unwrap();
            }
            let expected = match near.lookup(&probe) {
                Lookup::Unbound => far.lookup(&probe),
                nearer => nearer,
            };
            prop_assert_eq!(m.lookup(Context::Toc, &probe), expected);
        }
    }
}
