//! The shipped emacs profile: what its keys resolve to in each context,
//! and a stand-in for the lint's "every command has an unmodified
//! path" rule until `keys.lint` exists.

use codeless_keymap::{
    Context, Key, Layers, Lookup, Outcome, Resolver, base, load, notation, parse, profile,
};

fn ks(s: &str) -> Vec<Key> {
    s.split_whitespace().map(|k| parse(k).unwrap()).collect()
}

fn emacs_layers() -> Layers {
    let mut layers = Layers::new(base().layer);
    layers.set_profile("emacs", profile("emacs").unwrap().layer);
    layers
}

fn resolve(context: Context, keys: &str) -> Vec<String> {
    let bindings = emacs_layers().bindings(context);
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
        ("j", "view.scroll unit=line"),
        ("k", "view.scroll unit=line count=-1"),
        ("down", "view.scroll unit=line"),
        ("ctrl-n", "view.scroll unit=line"),
        ("up", "view.scroll unit=line count=-1"),
        ("ctrl-p", "view.scroll unit=line count=-1"),
        ("d", "view.scroll unit=half_page"),
        ("u", "view.scroll unit=half_page count=-1"),
        ("ctrl-d", "view.scroll unit=half_page"),
        ("ctrl-u", "view.scroll unit=half_page count=-1"),
        ("space", "view.scroll unit=page"),
        ("ctrl-v", "view.scroll unit=page"),
        ("backspace", "view.scroll unit=page count=-1"),
        ("pgup", "view.scroll unit=page count=-1"),
        ("alt-v", "view.scroll unit=page count=-1"),
        ("}", "view.goto target=block direction=next"),
        ("{", "view.goto target=block direction=prev"),
        ("alt-}", "view.goto target=block direction=next"),
        ("alt-{", "view.goto target=block direction=prev"),
        ("]", "view.goto target=heading direction=next"),
        ("[", "view.goto target=heading direction=prev"),
        ("alt-n", "view.goto target=heading direction=next"),
        ("alt-p", "view.goto target=heading direction=prev"),
        ("%", "view.goto target=percent"),
        ("<", "view.goto target=top"),
        (">", "view.goto target=bottom"),
        ("home", "view.goto target=top"),
        ("end", "view.goto target=bottom"),
        ("alt-<", "view.goto target=top"),
        ("alt->", "view.goto target=bottom"),
        ("G", "view.goto target=line"),
        ("alt-g g", "view.goto target=line"),
        ("tab", "view.goto target=link direction=next"),
        ("F", "view.goto target=link direction=prev"),
        ("shift-tab", "view.goto target=link direction=prev"),
        ("/", "prompt.open kind=search direction=forward"),
        ("?", "prompt.open kind=search direction=backward"),
        ("n", "search.next"),
        ("N", "search.prev"),
        ("o", "hints.show"),
        ("enter", "view.follow"),
        ("l", "nav.back"),
        ("L", "nav.forward"),
        ("t", "pane.toggle name=toc"),
        ("T", "pane.focus name=toc"),
        ("-", "pane.toggle name=dir"),
        ("ctrl-x d", "pane.toggle name=dir"),
        ("w", "pane.focus direction=next"),
        ("ctrl-x o", "pane.focus direction=next"),
        ("H", "pane.toggle name=history"),
        ("v", "sel.start mode=char"),
        ("V", "sel.start mode=line"),
        ("Y", "sel.yank target=line"),
        ("c", "sel.yank target=location"),
        (":", "prompt.open kind=command"),
        ("alt-x", "prompt.open kind=command"),
        ("ctrl-z", "term.suspend"),
        ("q", "session.close"),
        ("r", "view.redraw"),
        ("ctrl-l", "view.redraw"),
        ("f1", "pane.toggle name=help"),
    ];
    for (keys, command) in table {
        assert_eq!(resolve(Context::Document, keys), [command], "{keys}");
    }
}

#[test]
fn unbound_keys_dispatch_nothing() {
    // `ctrl-s` (zellij, XON/XOFF), `ctrl-space` (NUL), a bare `g`
    // (the last line is `G`) and `z` (ctrl-z suspends, P11) are not bound.
    for keys in ["ctrl-s", "ctrl-space", "g", "z"] {
        assert!(resolve(Context::Document, keys).is_empty(), "{keys}");
    }
}

#[test]
fn nothing_starts_with_ctrl_c_or_ctrl_h() {
    let loaded = load("emacs.toml", include_str!("../profiles/emacs.toml")).unwrap();
    for e in &loaded.entries {
        let first = e.keys[0];
        assert!(
            !(first == parse("ctrl-c").unwrap() || first == parse("ctrl-h").unwrap()),
            "{}",
            notation(&e.keys)
        );
    }
}

#[test]
fn ctrl_x_is_only_a_prefix() {
    let bindings = emacs_layers().bindings(Context::Document);
    assert_eq!(bindings.lookup(&ks("ctrl-x")), Lookup::Prefix);
    assert_eq!(bindings.lookup(&ks("alt-g")), Lookup::Prefix);
}

#[test]
fn f_and_slash_open_the_pane_prompts_in_panes() {
    for context in [Context::Toc, Context::Dir, Context::Results] {
        assert_eq!(resolve(context, "f"), ["prompt.open kind=filter"]);
        assert_eq!(resolve(context, "/"), ["prompt.open kind=find"]);
        // The rest falls through to the document.
        assert_eq!(resolve(context, "n"), ["search.next"]);
    }
    assert!(resolve(Context::Document, "f").is_empty());
}

#[test]
fn y_yanks_the_selection_in_select_context() {
    assert_eq!(resolve(Context::Select, "y"), ["sel.yank target=selection"]);
    assert_eq!(
        resolve(Context::Select, "alt-w"),
        ["sel.yank target=selection"]
    );
    assert!(resolve(Context::Document, "y").is_empty());
}

#[test]
fn no_unmodified_key_is_bound_to_suspend() {
    let loaded = load("emacs.toml", include_str!("../profiles/emacs.toml")).unwrap();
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
    let loaded = load("emacs.toml", include_str!("../profiles/emacs.toml")).unwrap();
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
fn a_typed_count_resolves_with_capital_g_and_percent() {
    let bindings = emacs_layers().bindings(Context::Document);
    for (keys, command, count) in [
        ("1 2 0 G", "view.goto target=line", 120),
        ("5 0 %", "view.goto target=percent", 50),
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
