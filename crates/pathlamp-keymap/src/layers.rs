//! Three ordered layers of bindings per context: `base`, the active
//! `profile`, and `user`. Later layers win key by key.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt;

use crate::sequence::ESC;
use crate::{BindError, Bindings, Context, Key, Lookup, format};

/// What a layer says about one key sequence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    /// Bind the sequence to this command string.
    Command(String),
    /// Hide any lower layer's binding of the sequence, with no
    /// replacement.
    Unbind,
}

/// One layer: per context, a map from key sequence to [`Entry`], and the
/// keys whose binding gives way to a sequence of the `user` layer.
#[derive(Debug, Clone, Default)]
pub struct Layer {
    contexts: [HashMap<Vec<Key>, Entry>; Context::ALL.len()],
    give_way: [HashSet<Key>; Context::ALL.len()],
}

impl Layer {
    pub fn new() -> Self {
        Self::default()
    }

    fn slot(&mut self, context: Context) -> &mut HashMap<Vec<Key>, Entry> {
        &mut self.contexts[Context::ALL.iter().position(|c| *c == context).unwrap()]
    }

    /// Lets a binding of `key` alone in `context` give way to a sequence
    /// of the `user` layer that begins with it, whichever shipped layer
    /// holds the binding.
    pub(crate) fn let_give_way(&mut self, context: Context, key: Key) {
        self.give_way[Context::ALL.iter().position(|c| *c == context).unwrap()].insert(key);
    }

    /// The keys that [give way](Layer::let_give_way) in `context`.
    pub(crate) fn giving_way(&self, context: Context) -> impl Iterator<Item = Key> {
        self.give_way[Context::ALL.iter().position(|c| *c == context).unwrap()]
            .iter()
            .copied()
    }

    fn map(&self, context: Context) -> &HashMap<Vec<Key>, Entry> {
        &self.contexts[Context::ALL.iter().position(|c| *c == context).unwrap()]
    }

    /// Sets the entry for `keys` in `context`, replacing an earlier one.
    pub fn set(&mut self, context: Context, keys: &[Key], entry: Entry) -> Result<(), BindError> {
        if keys.is_empty() {
            return Err(BindError::EmptySequence);
        }
        self.slot(context).insert(keys.to_vec(), entry);
        Ok(())
    }

    /// Binds `command` to `keys` in `context`.
    pub fn bind(
        &mut self,
        context: Context,
        keys: &[Key],
        command: impl Into<String>,
    ) -> Result<(), BindError> {
        self.set(context, keys, Entry::Command(command.into()))
    }

    /// Removes the entry for `keys` in `context`, whatever it is;
    /// returns whether there was one.
    pub fn remove(&mut self, context: Context, keys: &[Key]) -> bool {
        self.slot(context).remove(keys).is_some()
    }

    /// The entry for `keys` in `context`, if the layer has one.
    pub fn get(&self, context: Context, keys: &[Key]) -> Option<&Entry> {
        self.map(context).get(keys)
    }
}

/// Which layer a binding comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Origin {
    Base,
    Profile(String),
    User,
}

impl fmt::Display for Origin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Origin::Base => f.write_str("base"),
            Origin::Profile(name) => write!(f, "profile:{name}"),
            Origin::User => f.write_str("user"),
        }
    }
}

/// One resolved binding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Effective {
    /// The context that holds the binding: the queried one, or the one
    /// it falls through to (`document` for `toc`, `dir`, `results`).
    pub context: Context,
    pub keys: Vec<Key>,
    pub command: String,
    pub origin: Origin,
}

impl Effective {
    /// The keys in notation, a space between the keys of a sequence.
    pub fn notation(&self) -> String {
        notation(&self.keys)
    }
}

/// A key sequence in notation.
pub fn notation(keys: &[Key]) -> String {
    keys.iter().map(format).collect::<Vec<_>>().join(" ")
}

/// Whether a sequence of a fallback context is out of reach because
/// the nearer contexts' `bindings` bind or begin it (`keys` is a
/// strict prefix of one of their bindings, or one of them), or complete
/// a proper prefix of it, which runs at once. A proper prefix that is
/// also the start of a longer binding does not hide it: the keys that
/// follow may still leave the nearer context.
pub(crate) fn hidden_by(nearer: &Bindings, keys: &[Key]) -> bool {
    nearer.lookup(keys) != Lookup::Unbound
        || (1..keys.len()).any(|n| matches!(nearer.lookup(&keys[..n]), Lookup::Command(_)))
}

/// `base`, an optional named `profile` and `user`.
#[derive(Debug, Clone, Default)]
pub struct Layers {
    base: Layer,
    profile: Option<(String, Layer)>,
    user: Layer,
}

impl Layers {
    /// Layers with `base`, no profile and an empty `user` layer.
    pub fn new(base: Layer) -> Self {
        Layers {
            base,
            profile: None,
            user: Layer::new(),
        }
    }

    /// Makes `layer` the profile layer, named `name`.
    pub fn set_profile(&mut self, name: impl Into<String>, layer: Layer) {
        self.profile = Some((name.into(), layer));
    }

    /// The active profile's name.
    pub fn profile_name(&self) -> Option<&str> {
        self.profile.as_ref().map(|(n, _)| n.as_str())
    }

    /// The `user` layer.
    pub fn user(&self) -> &Layer {
        &self.user
    }

    /// Replaces the `user` layer.
    pub fn set_user(&mut self, layer: Layer) {
        self.user = layer;
    }

    /// Binds `keys` in the `user` layer, replacing any user entry.
    pub fn bind(
        &mut self,
        context: Context,
        keys: &[Key],
        command: impl Into<String>,
    ) -> Result<(), BindError> {
        self.user.bind(context, keys, command)
    }

    /// Unbinds `keys` in `context`, touching only the `user` layer. If
    /// the user layer holds a binding of the sequence, that entry is
    /// removed, so lower layers show through again (this makes a
    /// `bind` followed by `unbind` a no-op). Otherwise an unbind marker
    /// is added that hides the lower layers' binding, with no
    /// replacement.
    pub fn unbind(&mut self, context: Context, keys: &[Key]) -> Result<(), BindError> {
        if keys.is_empty() {
            return Err(BindError::EmptySequence);
        }
        if matches!(self.user.get(context, keys), Some(Entry::Command(_))) {
            self.user.remove(context, keys);
            Ok(())
        } else {
            self.user.set(context, keys, Entry::Unbind)
        }
    }

    /// What one context alone says about `keys`: the highest layer with
    /// an entry wins. `None` means no layer has one.
    fn resolve(&self, context: Context, keys: &[Key]) -> Option<(Option<String>, Origin)> {
        let profile = self
            .profile
            .as_ref()
            .map(|(n, l)| (l, Origin::Profile(n.clone())));
        [
            Some((&self.user, Origin::User)),
            profile,
            Some((&self.base, Origin::Base)),
        ]
        .into_iter()
        .flatten()
        .find_map(|(layer, origin)| {
            layer.get(context, keys).map(|e| match e {
                Entry::Command(c) => (Some(c.clone()), origin),
                Entry::Unbind => (None, origin),
            })
        })
    }

    /// The keys that give way in `context`: those of the `base` layer
    /// and of the profile.
    fn giving_way(&self, context: Context) -> impl Iterator<Item = Key> {
        [Some(&self.base), self.profile.as_ref().map(|p| &p.1)]
            .into_iter()
            .flatten()
            .flat_map(move |layer| layer.giving_way(context))
    }

    /// The sequence of the `user` layer that a shipped binding of
    /// `keys` alone in `context` gives way to: `keys` is one key that a
    /// shipped layer [lets give way](Layer::let_give_way) there, the user
    /// layer says nothing about it, and binds a longer sequence that
    /// begins with it. So a key that got a meaning takes nothing from a
    /// sequence the reader already had. Of several sequences, the first
    /// in notation.
    pub(crate) fn gives_way_to(&self, context: Context, keys: &[Key]) -> Option<&[Key]> {
        let user = self.user.map(context);
        let [key] = keys else { return None };
        if user.contains_key(keys) || !self.giving_way(context).any(|k| k == *key) {
            return None;
        }
        user.iter()
            .filter(|(own, entry)| own.first() == Some(key) && matches!(entry, Entry::Command(_)))
            .map(|(own, _)| own.as_slice())
            .min_by_key(|own| notation(own))
    }

    /// The shipped bindings that give way to a sequence of the `user`
    /// layer ([`gives_way_to`](Layers::gives_way_to)), each with that
    /// sequence, in the order of the contexts and then of the notation.
    pub(crate) fn given_way(&self) -> Vec<(Effective, &[Key])> {
        let mut out = Vec::new();
        for context in Context::ALL {
            let mut keys: Vec<Key> = self.giving_way(context).collect();
            keys.sort_by_cached_key(format);
            keys.dedup();
            for key in keys {
                let keys = vec![key];
                if let Some(own) = self.gives_way_to(context, &keys)
                    && let Some((Some(command), origin)) = self.resolve(context, &keys)
                {
                    let shipped = Effective {
                        context,
                        keys,
                        command,
                        origin,
                    };
                    out.push((shipped, own));
                }
            }
        }
        out
    }

    /// The effective bindings of `context` as a trie, for
    /// `Resolver::feed`: the same bindings [`effective`](Layers::effective)
    /// lists, fall-through included.
    pub fn bindings(&self, context: Context) -> Bindings {
        self.bindings_in(&chain_of(context))
    }

    /// [`bindings`](Layers::bindings) over the fall-through `chain`,
    /// nearest first, as [`ContextStack::chain`](crate::ContextStack::chain)
    /// gives it for the contexts in effect. `esc` runs at once in them only
    /// where a built-in binding, not the user's, begins a sequence with it;
    /// else it waits for the user's own ([`KeyLookup::esc_waits`]).
    ///
    /// [`KeyLookup::esc_waits`]: crate::KeyLookup::esc_waits
    pub fn bindings_in(&self, chain: &[Context]) -> Bindings {
        let mut bindings = Bindings::new();
        bindings.esc_waits = !self.built_in_begins_with_esc(chain);
        for e in self.effective_in(chain) {
            bindings
                .insert(&e.keys, e.command)
                .expect("a layer holds no empty sequence");
        }
        bindings
    }

    /// Whether, the user's bindings aside, a sequence that begins with a
    /// plain `esc` is in reach over `chain`: the nearest context that
    /// binds one, or `esc` alone, which hides those further out, says.
    fn built_in_begins_with_esc(&self, chain: &[Context]) -> bool {
        let profile = self.profile.as_ref().map(|(_, layer)| layer);
        let built_in = [Some(&self.base), profile];
        for &context in chain {
            let mut alone = false;
            for layer in built_in.into_iter().flatten() {
                for (keys, entry) in layer.map(context) {
                    if keys[0] != ESC || !matches!(entry, Entry::Command(_)) {
                        continue;
                    }
                    if keys.len() > 1 {
                        return true;
                    }
                    alone = true;
                }
            }
            if alone {
                return false;
            }
        }
        false
    }

    /// The resolved bindings of `context`, sorted by key notation. Each
    /// context in the fall-through chain is resolved from its layers
    /// first; a sequence is then taken from the nearest context that
    /// says anything about it, so an unbind in `toc` also hides
    /// `document`'s binding of that sequence for `toc`. The innermost
    /// context wins: a sequence of a fallback context that a nearer
    /// context binds or begins, or whose proper prefix it completes, is
    /// not listed, since typed in the nearer context it never reaches
    /// the fallback. Entries that come from a fallback context carry
    /// that context. A shipped binding of one key that
    /// [gives way](Layers::gives_way_to) to a sequence of the `user`
    /// layer is not listed either.
    pub fn effective(&self, context: Context) -> Vec<Effective> {
        self.effective_in(&chain_of(context))
    }

    /// [`effective`](Layers::effective) over the fall-through `chain`,
    /// nearest first.
    pub fn effective_in(&self, chain: &[Context]) -> Vec<Effective> {
        let mut seen: BTreeSet<Vec<Key>> = BTreeSet::new();
        let mut out: Vec<Effective> = Vec::new();
        let mut nearer = Bindings::new();
        for &c in chain {
            let mut here = Vec::new();
            let mut sequences: BTreeSet<&Vec<Key>> = BTreeSet::new();
            for layer in [Some(&self.base), self.profile.as_ref().map(|p| &p.1)]
                .into_iter()
                .flatten()
                .chain([&self.user])
            {
                sequences.extend(layer.map(c).keys());
            }
            for keys in sequences {
                if !seen.insert(keys.clone()) || hidden_by(&nearer, keys) {
                    continue;
                }
                if self.gives_way_to(c, keys).is_none()
                    && let Some((Some(command), origin)) = self.resolve(c, keys)
                {
                    here.push(Effective {
                        context: c,
                        keys: keys.clone(),
                        command,
                        origin,
                    });
                }
            }
            for e in &here {
                nearer
                    .insert(&e.keys, e.command.as_str())
                    .expect("a layer holds no empty sequence");
            }
            out.extend(here);
        }
        out.sort_by_cached_key(Effective::notation);
        out
    }
}

/// `context` and the contexts a miss falls through to from it, nearest
/// first.
fn chain_of(context: Context) -> Vec<Context> {
    std::iter::successors(Some(context), |c| c.fallback()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Lookup, parse};
    use proptest::prelude::*;

    fn ks(s: &str) -> Vec<Key> {
        s.split_whitespace().map(|k| parse(k).unwrap()).collect()
    }

    fn layer(list: &[(Context, &str, &str)]) -> Layer {
        let mut l = Layer::new();
        for (c, keys, cmd) in list {
            l.bind(*c, &ks(keys), *cmd).unwrap();
        }
        l
    }

    fn summary(layers: &Layers, context: Context) -> Vec<(String, String, String)> {
        layers
            .effective(context)
            .iter()
            .map(|e| (e.notation(), e.command.clone(), e.origin.to_string()))
            .collect()
    }

    fn row(keys: &str, command: &str, origin: &str) -> (String, String, String) {
        (keys.into(), command.into(), origin.into())
    }

    fn sample() -> Layers {
        let mut layers = Layers::new(layer(&[
            (Context::Document, "j", "view.down"),
            (Context::Document, "q", "app.quit"),
        ]));
        layers.set_profile(
            "vi",
            layer(&[
                (Context::Document, "j", "view.line.vi"),
                (Context::Document, "g g", "view.top"),
            ]),
        );
        layers
    }

    #[test]
    fn origins_are_base_profile_and_user() {
        let layers = sample();
        assert_eq!(
            summary(&layers, Context::Document),
            [
                row("g g", "view.top", "profile:vi"),
                row("j", "view.line.vi", "profile:vi"),
                row("q", "app.quit", "base"),
            ]
        );
        let mut layers = layers;
        layers.bind(Context::Document, &ks("q"), "x.y").unwrap();
        assert_eq!(
            summary(&layers, Context::Document)[2],
            row("q", "x.y", "user")
        );
    }

    #[test]
    fn layers_override_key_by_key_not_layer_by_layer() {
        let layers = sample();
        assert!(
            layers
                .effective(Context::Document)
                .iter()
                .any(|e| e.notation() == "q" && e.origin == Origin::Base)
        );
    }

    #[test]
    fn unbind_hides_a_lower_layers_binding() {
        let mut layers = sample();
        layers.unbind(Context::Document, &ks("q")).unwrap();
        layers.unbind(Context::Document, &ks("j")).unwrap();
        assert_eq!(
            summary(&layers, Context::Document),
            [row("g g", "view.top", "profile:vi")]
        );
    }

    #[test]
    fn unbind_of_a_user_binding_removes_it_and_reveals_the_lower_layer() {
        let mut layers = sample();
        layers.bind(Context::Document, &ks("q"), "x.y").unwrap();
        layers.unbind(Context::Document, &ks("q")).unwrap();
        assert_eq!(
            summary(&layers, Context::Document)[2],
            row("q", "app.quit", "base")
        );
        assert_eq!(layers.user().get(Context::Document, &ks("q")), None);
    }

    #[test]
    fn a_user_binding_replaces_an_unbind_marker() {
        let mut layers = sample();
        layers.unbind(Context::Document, &ks("q")).unwrap();
        layers.bind(Context::Document, &ks("q"), "x.y").unwrap();
        assert_eq!(
            summary(&layers, Context::Document)[2],
            row("q", "x.y", "user")
        );
    }

    #[test]
    fn empty_sequences_are_rejected() {
        let mut layers = sample();
        assert_eq!(
            layers.bind(Context::Document, &[], "x"),
            Err(BindError::EmptySequence)
        );
        assert_eq!(
            layers.unbind(Context::Document, &[]),
            Err(BindError::EmptySequence)
        );
    }

    #[test]
    fn fall_through_entries_carry_the_context_they_come_from() {
        let mut layers = sample();
        layers.bind(Context::Toc, &ks("j"), "toc.next").unwrap();
        let toc = layers.effective(Context::Toc);
        let j = toc.iter().find(|e| e.notation() == "j").unwrap();
        assert_eq!((j.context, j.origin.clone()), (Context::Toc, Origin::User));
        let q = toc.iter().find(|e| e.notation() == "q").unwrap();
        assert_eq!(
            (q.context, q.origin.clone()),
            (Context::Document, Origin::Base)
        );
        // Document itself is not affected by toc's binding.
        assert_eq!(summary(&layers, Context::Document)[1].1, "view.line.vi");
    }

    #[test]
    fn unbind_in_a_context_also_stops_the_fall_through() {
        let mut layers = sample();
        layers.unbind(Context::Toc, &ks("q")).unwrap();
        assert!(
            !layers
                .effective(Context::Toc)
                .iter()
                .any(|e| e.notation() == "q")
        );
        assert!(
            layers
                .effective(Context::Document)
                .iter()
                .any(|e| e.notation() == "q")
        );
    }

    #[test]
    fn bindings_are_the_effective_ones_as_a_lookup_trie() {
        let mut layers = sample();
        layers.unbind(Context::Toc, &ks("q")).unwrap();
        let toc = layers.bindings(Context::Toc);
        assert_eq!(toc.lookup(&ks("g")), Lookup::Prefix);
        assert_eq!(toc.lookup(&ks("g g")), Lookup::Command("view.top"));
        assert_eq!(toc.lookup(&ks("j")), Lookup::Command("view.line.vi"));
        assert_eq!(toc.lookup(&ks("q")), Lookup::Unbound);
        assert_eq!(
            layers.bindings(Context::Document).lookup(&ks("q")),
            Lookup::Command("app.quit")
        );
    }

    #[test]
    fn a_nearer_prefix_hides_the_outer_bindings_that_start_with_its_key() {
        let mut layers = Layers::new(layer(&[
            (Context::Document, "f", "hints.show"),
            (Context::Document, "g g", "view.top"),
            (Context::Document, "j", "view.down"),
            (Context::Cursor, "f <char>", "mode.find"),
            (Context::Cursor, "g", "mode.g"),
        ]));
        layers.set_profile("vi", Layer::new());
        assert_eq!(
            summary(&layers, Context::Cursor),
            [
                row("f <char>", "mode.find", "base"),
                row("g", "mode.g", "base"),
                row("j", "view.down", "base"),
            ]
        );
        let cursor = layers.bindings(Context::Cursor);
        assert_eq!(cursor.lookup(&ks("f")), Lookup::Prefix);
        assert_eq!(cursor.lookup(&ks("g g")), Lookup::Unbound);
        assert_eq!(summary(&layers, Context::Document).len(), 3);
    }

    #[test]
    fn a_nearer_context_that_begins_a_key_leaves_the_outer_sequences_it_does_not_bind() {
        let layers = Layers::new(layer(&[
            (Context::Help, "g ?", "nav.back"),
            (Context::Document, "g g", "view.top"),
            (Context::Document, "g h", "pane.history"),
            (Context::Document, "g", "view.first"),
            (Context::Document, "f", "hints.show"),
            (Context::Cursor, "f <char>", "mode.find"),
        ]));
        assert_eq!(
            summary(&layers, Context::Help),
            [
                row("f", "hints.show", "base"),
                row("g ?", "nav.back", "base"),
                row("g g", "view.top", "base"),
                row("g h", "pane.history", "base"),
            ]
        );
        assert!(!summary(&layers, Context::Cursor).iter().any(|r| r.0 == "f"));
        let help = layers.bindings(Context::Help);
        assert_eq!(help.lookup(&ks("g")), Lookup::Prefix);
        assert_eq!(help.lookup(&ks("g g")), Lookup::Command("view.top"));
    }

    #[test]
    fn a_nearer_context_that_does_not_know_the_key_leaves_the_outer_rows_whole() {
        let layers = Layers::new(layer(&[
            (Context::Document, "g g", "view.top"),
            (Context::Toc, "j", "toc.j"),
        ]));
        assert_eq!(
            summary(&layers, Context::Toc),
            [row("g g", "view.top", "base"), row("j", "toc.j", "base")]
        );
    }

    #[test]
    fn non_falling_contexts_do_not_inherit() {
        assert!(sample().effective(Context::Prompt).is_empty());
    }

    #[test]
    fn origin_reflects_the_canonical_key_not_the_spelling() {
        let mut layers = Layers::new(Layer::new());
        layers
            .bind(Context::Document, &ks("ctrl-o"), "nav.back")
            .unwrap();
        layers.unbind(Context::Document, &ks("ctrl-o")).unwrap();
        assert!(layers.effective(Context::Document).is_empty());
    }

    fn any_context() -> impl Strategy<Value = Context> {
        (0..Context::ALL.len()).prop_map(|i| Context::ALL[i])
    }

    fn any_keys() -> impl Strategy<Value = Vec<Key>> {
        proptest::collection::vec("[a-z]|ctrl-[a-z]|enter|space", 1..4)
            .prop_map(|v| v.iter().map(|s| parse(s).unwrap()).collect())
    }

    fn small_rules() -> impl Strategy<Value = Vec<(Vec<Key>, String)>> {
        proptest::collection::vec((proptest::collection::vec("[a-c]", 1..4), "[a-z]{3}"), 0..6)
            .prop_map(|rows| {
                rows.into_iter()
                    .map(|(keys, cmd)| (keys.iter().map(|s| parse(s).unwrap()).collect(), cmd))
                    .collect()
            })
    }

    proptest! {
        #[test]
        fn bind_then_unbind_returns_to_the_pre_bind_state(
            context in any_context(),
            keys in any_keys(),
            command in "[a-z]{1,8}\\.[a-z]{1,8}",
            base in proptest::collection::vec((any_context(), any_keys(), "[a-z]{1,4}"), 0..8),
        ) {
            let mut base_layer = Layer::new();
            for (c, k, cmd) in &base {
                base_layer.bind(*c, k, cmd.clone()).unwrap();
            }
            let mut layers = Layers::new(base_layer);
            let before: Vec<_> = Context::ALL.iter().map(|c| layers.effective(*c)).collect();
            layers.bind(context, &keys, command).unwrap();
            layers.unbind(context, &keys).unwrap();
            let after: Vec<_> = Context::ALL.iter().map(|c| layers.effective(*c)).collect();
            prop_assert_eq!(before, after);
        }

        #[test]
        fn unbind_alone_removes_the_sequence_from_the_effective_map(
            context in any_context(),
            keys in any_keys(),
            command in "[a-z]{1,8}",
        ) {
            let mut base = Layer::new();
            base.bind(context, &keys, command).unwrap();
            let mut layers = Layers::new(base);
            layers.unbind(context, &keys).unwrap();
            prop_assert!(!layers.effective(context).iter().any(|e| e.keys == keys));
        }

        #[test]
        fn the_effective_trie_resolves_by_the_innermost_rule(
            nearer in small_rules(),
            outer in small_rules(),
            probe in proptest::collection::vec("[a-c]", 1..4),
        ) {
            let probe: Vec<Key> = probe.iter().map(|s| parse(s).unwrap()).collect();
            let mut layer = Layer::new();
            let (mut near, mut far) = (Bindings::new(), Bindings::new());
            for (keys, cmd) in &nearer {
                layer.bind(Context::Toc, keys, cmd.clone()).unwrap();
                near.insert(keys, cmd.clone()).unwrap();
            }
            for (keys, cmd) in &outer {
                layer.bind(Context::Document, keys, cmd.clone()).unwrap();
                far.insert(keys, cmd.clone()).unwrap();
            }
            // A proper prefix the nearer context completes runs at once,
            // so the probe is never typed.
            prop_assume!(!(1..probe.len()).any(|n| matches!(near.lookup(&probe[..n]), Lookup::Command(_))));
            let expected = match near.lookup(&probe) {
                Lookup::Unbound => far.lookup(&probe),
                nearer => nearer,
            };
            let toc = Layers::new(layer).bindings(Context::Toc);
            prop_assert_eq!(toc.lookup(&probe), expected);
        }
    }
}
