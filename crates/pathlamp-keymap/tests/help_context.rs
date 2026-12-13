//! The `help` key context (`docs/decisions.md`, P43): the document area
//! showing the help document. It falls through to `document`.

use pathlamp_keymap::{
    Context, Key, Keymap, Layers, Lookup, PROFILE_NAMES, base, labels, lint_shipped, load,
    load_user, notation, parse, profile,
};

fn ks(s: &str) -> Vec<Key> {
    s.split_whitespace().map(|k| parse(k).unwrap()).collect()
}

fn help() -> Context {
    "help".parse().expect("`help` is a key context")
}

#[test]
fn help_is_a_context_by_name() {
    assert_eq!(help().name(), "help");
    assert_eq!(help().to_string(), "help");
    assert!(Context::ALL.contains(&help()));
}

#[test]
fn help_falls_through_to_document_and_wins_where_it_binds() {
    let mut map = Keymap::new();
    map.insert(Context::Document, &ks("j"), "view.down")
        .unwrap();
    map.insert(Context::Document, &ks("q"), "session.close")
        .unwrap();
    map.insert(help(), &ks("q"), "nav.back").unwrap();
    assert_eq!(help().fallback(), Some(Context::Document));
    assert_eq!(map.lookup(help(), &ks("j")), Lookup::Command("view.down"));
    assert_eq!(map.lookup(help(), &ks("q")), Lookup::Command("nav.back"));
    assert_eq!(
        map.lookup(Context::Document, &ks("q")),
        Lookup::Command("session.close")
    );
    assert_eq!(
        map.lookup(Context::Toc, &ks("q")),
        Lookup::Command("session.close")
    );
}

#[test]
fn a_profile_file_may_bind_in_help() {
    let loaded = load("t.toml", "help = [[\"q\", \"nav.back\"]]").unwrap();
    assert_eq!(loaded.entries[0].context, help());
}

#[test]
fn a_user_keymap_may_bind_in_help() {
    let user = load_user("[keys.help]\nx = \"nav.back\"\n", &|_| Ok(()));
    assert!(user.issues.is_empty(), "{:?}", user.issues);
    assert!(user.layer.get(help(), &ks("x")).is_some());
}

fn layers(name: &str) -> Layers {
    let mut layers = Layers::new(base().layer);
    layers.set_profile(name, profile(name).unwrap().layer);
    layers
}

fn bound(name: &str, context: Context, keys: &str) -> Option<String> {
    match layers(name).bindings(context).lookup(&ks(keys)) {
        Lookup::Command(command) => Some(command.to_owned()),
        _ => None,
    }
}

#[test]
fn the_help_keys_of_every_profile_open_help() {
    for (name, keys) in [
        ("vi", "f1"),
        ("vi", "g ?"),
        ("emacs", "f1"),
        ("less", "f1"),
        ("less", "h"),
        ("less", "H"),
    ] {
        assert_eq!(
            bound(name, Context::Document, keys).as_deref(),
            Some("help.open"),
            "{name}: {keys}"
        );
    }
}

#[test]
fn in_help_q_goes_back_in_every_profile_and_quits_in_the_document() {
    for name in PROFILE_NAMES {
        assert_eq!(bound(name, help(), "q").as_deref(), Some("nav.back"));
        assert_eq!(
            bound(name, Context::Document, "q").as_deref(),
            Some("session.close")
        );
    }
}

#[test]
fn every_key_that_opens_help_goes_back_from_it() {
    for name in PROFILE_NAMES {
        let layers = layers(name);
        let opening: Vec<String> = layers
            .effective(Context::Document)
            .into_iter()
            .filter(|e| e.command == "help.open")
            .map(|e| e.notation())
            .collect();
        assert!(!opening.is_empty(), "{name} has a help key");
        for keys in opening {
            assert_eq!(
                bound(name, help(), &keys).as_deref(),
                Some("nav.back"),
                "{name}: {keys}"
            );
        }
    }
}

#[test]
fn what_help_does_not_bind_is_the_documents() {
    for name in PROFILE_NAMES {
        let layers = layers(name);
        let own: Vec<String> = layers
            .effective(help())
            .into_iter()
            .filter(|e| e.context == help())
            .map(|e| format!("{} {}", notation(&e.keys), e.command))
            .collect();
        assert!(own.iter().all(|row| row.ends_with(" nav.back")), "{own:?}");
        assert_eq!(
            bound(name, help(), "pgdn"),
            bound(name, Context::Document, "pgdn")
        );
    }
}

#[test]
fn help_open_is_labelled_and_the_pane_toggle_is_gone_from_the_table() {
    let label = labels().get("help.open").expect("help.open has a label");
    assert_eq!(
        (label.group.as_str(), label.label.as_str()),
        ("session", "help")
    );
    assert!(labels().get("pane.toggle name=help").is_none());
}

#[test]
fn the_shipped_profiles_lint_clean_with_the_help_context() {
    let report = lint_shipped(&[]).unwrap();
    assert_eq!(report.errors, [], "{:?}", report.errors);
}
