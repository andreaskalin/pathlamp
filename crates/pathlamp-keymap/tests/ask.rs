//! The key context `ask`: in effect while a yes/no question is open
//! (P44). It falls through nowhere, and the base layer binds `y` to yes
//! and every other key to no, the same in every profile. A digit is a
//! key like any other here (see `digits.rs`): the resolver starts no
//! count for a digit the context binds.

use pathlamp_keymap::{
    Context, Key, Layers, Lookup, Outcome, Resolver, base, lint_shipped, load_user, parse, profile,
};

const YES: &str = "view.answer answer=yes";
const NO: &str = "view.answer answer=no";

fn ask() -> Context {
    "ask".parse().expect("`ask` is a key context")
}

fn ks(s: &str) -> Vec<Key> {
    s.split_whitespace().map(|k| parse(k).unwrap()).collect()
}

fn layers(name: &str) -> Layers {
    let mut layers = Layers::new(base().layer);
    layers.set_profile(name, profile(name).unwrap().layer);
    layers
}

/// What `keys` resolve to in the `ask` context of the profile `name`.
fn resolve(name: &str, keys: &str) -> Vec<String> {
    let bindings = layers(name).bindings(ask());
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
fn ask_is_a_context_by_name_listed_between_hints_and_select() {
    assert_eq!(ask().name(), "ask");
    assert_eq!(ask().to_string(), "ask");
    assert_eq!(serde_json::to_string(&ask()).unwrap(), "\"ask\"");
    let names: Vec<&str> = Context::ALL.iter().map(|c| c.name()).collect();
    assert_eq!(
        names,
        [
            "document", "toc", "dir", "results", "prompt", "pick", "hints", "ask", "select",
            "help", "cursor", "record", "link"
        ]
    );
}

#[test]
fn ask_falls_through_nowhere() {
    assert_eq!(ask().fallback(), None);
    let mut map = pathlamp_keymap::Keymap::new();
    map.insert(Context::Document, &ks("j"), "view.down")
        .unwrap();
    assert_eq!(map.lookup(ask(), &ks("j")), Lookup::Unbound);
}

#[test]
fn y_is_yes_in_every_profile() {
    for name in ["vi", "emacs", "less"] {
        assert_eq!(resolve(name, "y"), [YES], "{name}");
    }
}

#[test]
fn every_other_key_is_no_in_every_profile() {
    for name in ["vi", "emacs", "less"] {
        for key in [
            "n",
            "Y",
            "q",
            "x",
            "j",
            "g",
            "0",
            "/",
            ":",
            "?",
            "-",
            "å",
            "esc",
            "enter",
            "tab",
            "space",
            "backspace",
            "ctrl-h",
            "up",
            "down",
            "left",
            "right",
            "home",
            "end",
            "pgup",
            "pgdn",
            "f1",
        ] {
            assert_eq!(resolve(name, key), [NO], "{name}: {key}");
        }
    }
}

#[test]
fn one_key_answers_and_no_sequence_is_left_pending() {
    for name in ["vi", "emacs", "less"] {
        let bindings = layers(name).bindings(ask());
        for key in ["y", "n", "g", "0", "esc"] {
            assert!(
                matches!(bindings.lookup(&ks(key)), Lookup::Command(_)),
                "{name}: {key} is a prefix too"
            );
        }
    }
}

#[test]
fn the_base_layer_binds_ask_and_a_profile_adds_only_backspace_and_its_alias_ctrl_h() {
    let base = base();
    assert!(base.entries.iter().any(|e| e.context == ask()));
    for name in ["vi", "emacs", "less"] {
        let own: Vec<(String, String)> = profile(name)
            .unwrap()
            .entries
            .into_iter()
            .filter(|e| e.context == ask())
            .map(|e| (e.notation, e.command))
            .collect();
        assert_eq!(
            own,
            [
                ("backspace".to_owned(), NO.to_owned()),
                ("ctrl-h".to_owned(), NO.to_owned())
            ],
            "{name}"
        );
    }
}

#[test]
fn a_user_file_may_bind_keys_in_ask() {
    let user = load_user("[keys.ask]\nj = \"view.answer answer=yes\"\n", &|_| Ok(()));
    assert!(user.issues.is_empty(), "{:?}", user.issues);
    let mut layers = layers("vi");
    layers.set_user(user.layer);
    let bindings = layers.bindings(ask());
    assert_eq!(bindings.lookup(&ks("j")), Lookup::Command(YES));
    assert_eq!(bindings.lookup(&ks("k")), Lookup::Command(NO));
}

#[test]
fn the_shipped_profiles_still_pass_the_lint() {
    let report = lint_shipped(&["vi", "emacs", "less"]).unwrap();
    assert!(report.errors.is_empty(), "{:?}", report.errors);
}
