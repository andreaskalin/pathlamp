//! The `pick` key context: on top of `prompt` while a finder with a
//! candidate list is open. It falls through to `prompt`, and the
//! shipped profiles bind the selection keys in it.

use codeless_keymap::{
    Context, Key, Keymap, Layers, Lookup, PROFILE_NAMES, base, parse, profile,
};

fn ks(s: &str) -> Vec<Key> {
    s.split_whitespace().map(|k| parse(k).unwrap()).collect()
}

fn pick() -> Context {
    "pick".parse().expect("`pick` is a key context")
}

#[test]
fn pick_is_a_context_by_name_and_falls_through_to_prompt() {
    assert_eq!(pick().name(), "pick");
    assert!(Context::ALL.contains(&pick()));
    assert_eq!(pick().fallback(), Some(Context::Prompt));
    assert_eq!(Context::Prompt.fallback(), None);
}

#[test]
fn a_miss_in_pick_is_answered_by_prompt() {
    let mut map = Keymap::new();
    map.insert(Context::Prompt, &ks("enter"), "prompt.accept")
        .unwrap();
    map.insert(Context::Prompt, &ks("down"), "prompt.history")
        .unwrap();
    map.insert(pick(), &ks("down"), "prompt.select").unwrap();
    assert_eq!(
        map.lookup(pick(), &ks("enter")),
        Lookup::Command("prompt.accept")
    );
    assert_eq!(
        map.lookup(pick(), &ks("down")),
        Lookup::Command("prompt.select")
    );
    assert_eq!(
        map.lookup(Context::Prompt, &ks("down")),
        Lookup::Command("prompt.history")
    );
}

#[test]
fn every_profile_binds_the_selection_keys_in_pick() {
    for name in PROFILE_NAMES {
        let mut layers = Layers::new(base().layer);
        layers.set_profile(name, profile(name).unwrap().layer);
        let bindings = layers.bindings(pick());
        let command = |key: &str| match bindings.lookup(&ks(key)) {
            Lookup::Command(c) => c.to_owned(),
            other => panic!("{name}: `{key}` in pick is {other:?}"),
        };
        for key in ["down", "ctrl-n"] {
            assert_eq!(
                command(key),
                "prompt.edit action=select direction=next",
                "{name} {key}"
            );
        }
        for key in ["up", "ctrl-p"] {
            assert_eq!(
                command(key),
                "prompt.edit action=select direction=prev",
                "{name} {key}"
            );
        }
    }
}
