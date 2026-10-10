//! The `help` key context (`docs/decisions.md`, P43): the document area
//! showing the help document. It falls through to `document`.

use codeless_keymap::{Context, Key, Keymap, Lookup, load, load_user, parse};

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
