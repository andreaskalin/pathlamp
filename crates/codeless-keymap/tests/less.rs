//! The shipped less profile: what its keys resolve to in each context,
//! and a stand-in for the lint's "every command has an unmodified
//! path" rule until `keys.lint` exists.

use codeless_keymap::{
    Context, Key, Layers, Lookup, Outcome, Resolver, base, load, notation, parse, profile,
};

fn ks(s: &str) -> Vec<Key> {
    s.split_whitespace().map(|k| parse(k).unwrap()).collect()
}

fn less_layers() -> Layers {
    let mut layers = Layers::new(base().layer);
    layers.set_profile("less", profile("less").unwrap().layer);
    layers
}

fn resolve(context: Context, keys: &str) -> Vec<String> {
    let bindings = less_layers().bindings(context);
    let mut resolver = Resolver::new();
    let mut commands = Vec::new();
    for key in ks(keys) {
        for outcome in resolver.feed(&bindings, key) {
            if let Outcome::Resolved(r) = outcome {
                commands.push(r.command);
            }
        }
    }
    commands
}

#[test]
fn the_table_resolves_in_the_document() {
    let table = [
        ("enter", "view.scroll unit=line"),
        ("j", "view.scroll unit=line"),
        ("e", "view.scroll unit=line"),
        ("down", "view.scroll unit=line"),
        ("ctrl-e", "view.scroll unit=line"),
        ("y", "view.scroll unit=line count=-1"),
        ("k", "view.scroll unit=line count=-1"),
        ("up", "view.scroll unit=line count=-1"),
        ("ctrl-y", "view.scroll unit=line count=-1"),
        ("space", "view.scroll unit=page"),
        ("f", "view.scroll unit=page"),
        ("ctrl-f", "view.scroll unit=page"),
        ("b", "view.scroll unit=page count=-1"),
        ("ctrl-b", "view.scroll unit=page count=-1"),
        ("d", "view.scroll unit=half_page"),
        ("u", "view.scroll unit=half_page count=-1"),
        ("ctrl-d", "view.scroll unit=half_page"),
        ("ctrl-u", "view.scroll unit=half_page count=-1"),
        ("g", "view.goto target=line value=1"),
        ("G", "view.goto target=line"),
        ("%", "view.goto target=percent"),
        ("p", "view.goto target=percent"),
        ("/", "prompt.open kind=search direction=forward"),
        ("?", "prompt.open kind=search direction=backward"),
        ("n", "search.next"),
        ("N", "search.prev"),
        ("&", "search.filter_lines"),
        ("esc u", "search.clear"),
        (":", "prompt.open kind=command"),
        ("h", "pane.toggle name=help"),
        ("H", "pane.toggle name=help"),
        ("f1", "pane.toggle name=help"),
        ("q", "session.close"),
        ("r", "view.redraw"),
        ("ctrl-l", "view.redraw"),
        ("ctrl-z", "term.suspend"),
    ];
    for (keys, command) in table {
        assert_eq!(resolve(Context::Document, keys), [command], "{keys}");
    }
}

#[test]
fn marks_bind_a_typed_character() {
    // The command text with the typed key filled in is `keys.feed`'s
    // business (codeless-core's feed tests); here the rows themselves.
    let loaded = load("less.toml", include_str!("../profiles/less.toml")).unwrap();
    let command = |keys: &str| {
        loaded
            .entries
            .iter()
            .find(|e| e.notation == keys)
            .map(|e| e.command.clone())
    };
    assert_eq!(command("m <char>").unwrap(), "mark.set name={char}");
    assert_eq!(command("' <char>").unwrap(), "mark.jump name={char}");
    for keys in ["m a", "m 7", "' a"] {
        assert_eq!(resolve(Context::Document, keys).len(), 1, "{keys}");
    }
}

#[test]
fn unbound_keys_dispatch_nothing() {
    // `v` (editor) and `t`/`T` (tags) wait for their commands; there is
    // no bare `z` (ctrl-z suspends, P11); a lone `esc` is only a prefix.
    for keys in ["t", "T", "v", "z", "esc"] {
        assert!(resolve(Context::Document, keys).is_empty(), "{keys}");
    }
    for context in [Context::Toc, Context::Dir, Context::Results] {
        assert!(resolve(context, "t").is_empty());
    }
}

#[test]
fn esc_is_only_a_prefix() {
    let bindings = less_layers().bindings(Context::Document);
    assert_eq!(bindings.lookup(&ks("esc")), Lookup::Prefix);
}

#[test]
fn no_unmodified_key_is_bound_to_suspend() {
    let loaded = load("less.toml", include_str!("../profiles/less.toml")).unwrap();
    for e in loaded
        .entries
        .iter()
        .filter(|e| e.command == "term.suspend")
    {
        assert_eq!(e.notation, "ctrl-z");
    }
}

fn is_chord(keys: &[Key]) -> bool {
    keys.iter().any(|k| k.mods.ctrl || k.mods.alt)
}

/// Stand-in for the lint (story keymap-lint replaces it): every command
/// the profile binds has a binding without ctrl or alt, in the same
/// context or one it falls through to. `term.suspend`
/// is reached through the command prompt, which `:` opens.
#[test]
fn every_bound_command_has_an_unmodified_path() {
    let loaded = load("less.toml", include_str!("../profiles/less.toml")).unwrap();
    let base = base();
    let all: Vec<_> = loaded.entries.iter().chain(base.entries.iter()).collect();
    assert!(
        all.iter().any(|e| e.context == Context::Document
            && e.command == "prompt.open kind=command"
            && !is_chord(&e.keys)),
        "`:` must open the command prompt"
    );
    for e in &loaded.entries {
        if e.command == "term.suspend" {
            continue;
        }
        let mut context = Some(e.context);
        let mut found = false;
        while let Some(c) = context {
            found |= all
                .iter()
                .any(|o| o.context == c && o.command == e.command && !is_chord(&o.keys));
            context = c.fallback();
        }
        assert!(
            found,
            "`{}` ({}) has only chords: {}",
            e.command,
            e.context,
            notation(&e.keys)
        );
    }
}

#[test]
fn a_typed_count_resolves_with_g_and_percent() {
    let bindings = less_layers().bindings(Context::Document);
    for (keys, command, count) in [
        ("1 2 0 g", "view.goto target=line value=1", 120),
        ("1 2 0 G", "view.goto target=line", 120),
        ("5 0 %", "view.goto target=percent", 50),
        ("5 0 p", "view.goto target=percent", 50),
    ] {
        let mut resolver = Resolver::new();
        let resolved: Vec<_> = ks(keys)
            .into_iter()
            .flat_map(|k| resolver.feed(&bindings, k))
            .filter_map(|o| match o {
                Outcome::Resolved(r) => Some(r),
                _ => None,
            })
            .collect();
        assert_eq!(resolved.len(), 1, "{keys}");
        assert_eq!(resolved[0].command, command, "{keys}");
        assert_eq!(resolved[0].count, Some(count), "{keys}");
    }
}
