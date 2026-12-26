//! The `link` key context (`docs/architecture.md`, "Keys"; P121): the
//! document area while `view.follow` has something to follow. It falls
//! through to `document`. The less profile binds `enter` there; the vi
//! and emacs profiles bind nothing in it.

use pathlamp_keymap::{
    Context, Key, Keymap, Layers, Lookup, base, lint_shipped, load, load_user, parse, profile,
};

fn ks(s: &str) -> Vec<Key> {
    s.split_whitespace().map(|k| parse(k).unwrap()).collect()
}

fn link() -> Context {
    "link".parse().expect("`link` is a key context")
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
fn link_is_a_context_by_name() {
    assert_eq!(link().name(), "link");
    assert_eq!(link().to_string(), "link");
    assert_eq!(serde_json::to_string(&link()).unwrap(), "\"link\"");
    assert!(Context::ALL.contains(&link()));
}

#[test]
fn link_falls_through_to_document_and_wins_where_it_binds() {
    let mut map = Keymap::new();
    map.insert(Context::Document, &ks("j"), "view.down")
        .unwrap();
    map.insert(Context::Document, &ks("enter"), "view.down")
        .unwrap();
    map.insert(link(), &ks("enter"), "view.follow").unwrap();
    assert_eq!(link().fallback(), Some(Context::Document));
    assert_eq!(map.lookup(link(), &ks("j")), Lookup::Command("view.down"));
    assert_eq!(
        map.lookup(link(), &ks("enter")),
        Lookup::Command("view.follow")
    );
    assert_eq!(
        map.lookup(Context::Document, &ks("enter")),
        Lookup::Command("view.down")
    );
}

#[test]
fn a_profile_file_may_bind_in_link() {
    let loaded = load("t.toml", "link = [[\"enter\", \"view.follow\"]]").unwrap();
    assert_eq!(loaded.entries[0].context, link());
}

#[test]
fn a_user_keymap_may_bind_in_link() {
    let user = load_user("[keys.link]\no = \"view.follow\"\n", &|_| Ok(()));
    assert!(user.issues.is_empty(), "{:?}", user.issues);
    assert!(user.layer.get(link(), &ks("o")).is_some());
}

#[test]
fn enter_in_link_follows_in_the_less_profile_and_is_a_line_down_outside_it() {
    assert_eq!(
        bound("less", link(), "enter").as_deref(),
        Some("view.follow")
    );
    assert_eq!(
        bound("less", Context::Document, "enter").as_deref(),
        Some("view.scroll unit=line")
    );
}

/// Every other key is the document's: `f` stays a page down.
#[test]
fn the_other_keys_of_link_are_the_documents_in_the_less_profile() {
    for keys in [
        "j", "e", "k", "y", "space", "f", "b", "d", "u", "g", "G", "t", "T", "q", "down", "up",
    ] {
        let there = bound("less", link(), keys);
        assert!(there.is_some(), "{keys}");
        assert_eq!(there, bound("less", Context::Document, keys), "{keys}");
    }
    assert_eq!(
        bound("less", link(), "f").as_deref(),
        Some("view.scroll unit=page")
    );
}

#[test]
fn tab_and_shift_tab_select_a_link_in_the_less_profile() {
    for (keys, command) in [
        ("tab", "view.goto target=link direction=next"),
        ("shift-tab", "view.goto target=link direction=prev"),
    ] {
        for context in [Context::Document, link()] {
            assert_eq!(
                bound("less", context, keys).as_deref(),
                Some(command),
                "{context}: {keys}"
            );
        }
    }
}

#[test]
fn the_vi_and_emacs_profiles_bind_nothing_in_link() {
    for name in ["vi", "emacs"] {
        let own: Vec<String> = layers(name)
            .effective(link())
            .into_iter()
            .filter(|e| e.context == link())
            .map(|e| e.command)
            .collect();
        assert!(own.is_empty(), "{name}: {own:?}");
        assert_eq!(
            bound(name, link(), "enter").as_deref(),
            Some("view.follow"),
            "{name}: the document's"
        );
    }
}

#[test]
fn the_shipped_profiles_lint_clean_with_the_link_context() {
    link();
    let report = lint_shipped(&[]).unwrap();
    assert_eq!(report.errors, [], "{:?}", report.errors);
}
