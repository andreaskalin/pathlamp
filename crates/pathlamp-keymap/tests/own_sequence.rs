//! A key sequence of the reader's own whose first key a shipped profile
//! binds: the shipped binding of that key alone gives way (release 5,
//! own-sequence-before-a-shipped-key).

use pathlamp_keymap::{Context, Key, Layers, Lookup, base, parse, profile};

const PROFILES: [&str; 3] = ["vi", "emacs", "less"];

fn ks(s: &str) -> Vec<Key> {
    s.split_whitespace().map(|k| parse(k).unwrap()).collect()
}

fn layers(name: &str, own: &[(Context, &str)]) -> Layers {
    let mut layers = Layers::new(base().layer);
    layers.set_profile(name, profile(name).unwrap().layer);
    for (context, keys) in own {
        layers.bind(*context, &ks(keys), "x.own").unwrap();
    }
    layers
}

/// What `keys` is in `context`: the command, `prefix`, `both` with its
/// command, or `unbound`.
fn is(layers: &Layers, context: Context, keys: &str) -> String {
    match layers.bindings(context).lookup(&ks(keys)) {
        Lookup::Command(command) => command.to_owned(),
        Lookup::Both(command) => format!("both {command}"),
        Lookup::Prefix => "prefix".to_owned(),
        Lookup::Unbound => "unbound".to_owned(),
    }
}

fn listed(layers: &Layers, context: Context, keys: &str) -> bool {
    layers
        .effective(context)
        .iter()
        .any(|e| e.notation() == keys)
}

#[test]
fn a_sequence_of_my_own_makes_the_shipped_key_alone_give_way() {
    for name in PROFILES {
        let layers = layers(name, &[(Context::Document, "S a")]);
        for context in [Context::Document, Context::Toc, Context::Cursor] {
            assert_eq!(is(&layers, context, "S"), "prefix", "{name} {context}");
            assert_eq!(is(&layers, context, "S a"), "x.own", "{name} {context}");
            assert!(!listed(&layers, context, "S"), "{name} {context}");
        }
    }
}

#[test]
fn a_key_of_the_base_layer_gives_way_too() {
    for name in PROFILES {
        let layers = layers(name, &[(Context::Document, "W w")]);
        assert_eq!(is(&layers, Context::Document, "W"), "prefix", "{name}");
    }
}

#[test]
fn a_longer_sequence_makes_its_first_key_give_way() {
    for name in PROFILES {
        let layers = layers(name, &[(Context::Document, "S a b")]);
        assert_eq!(is(&layers, Context::Document, "S"), "prefix", "{name}");
        assert_eq!(is(&layers, Context::Document, "S a"), "prefix", "{name}");
    }
}

#[test]
fn a_sequence_on_v_in_less_waits_too() {
    let layers = layers("less", &[(Context::Document, "v x")]);
    assert_eq!(is(&layers, Context::Document, "v"), "prefix");
}

#[test]
fn a_sequence_in_an_inner_context_makes_its_own_shipped_key_give_way() {
    let layers = layers("less", &[(Context::Select, "y y")]);
    assert_eq!(is(&layers, Context::Select, "y"), "prefix");
    assert_eq!(
        is(&layers, Context::Document, "y"),
        "view.scroll unit=line count=-1"
    );
}

#[test]
fn guard_with_the_key_bound_by_me_as_well_it_is_both() {
    for name in PROFILES {
        let layers = layers(
            name,
            &[(Context::Document, "S a"), (Context::Document, "S")],
        );
        assert_eq!(is(&layers, Context::Document, "S"), "both x.own", "{name}");
    }
}

#[test]
fn guard_without_a_sequence_of_mine_the_key_sends() {
    for name in PROFILES {
        let mine = layers(name, &[(Context::Document, "s a")]);
        assert_eq!(is(&mine, Context::Document, "S"), "view.send", "{name}");
        let mut unbinding = layers(name, &[]);
        unbinding.unbind(Context::Document, &ks("S a")).unwrap();
        assert_eq!(
            is(&unbinding, Context::Document, "S"),
            "view.send",
            "{name}"
        );
        let mut taken_back = layers(name, &[(Context::Document, "S a")]);
        taken_back.unbind(Context::Document, &ks("S a")).unwrap();
        assert_eq!(
            is(&taken_back, Context::Document, "S"),
            "view.send",
            "{name}"
        );
    }
}

#[test]
fn guard_a_sequence_of_one_context_leaves_the_key_of_the_others() {
    for name in PROFILES {
        let toc = layers(name, &[(Context::Toc, "S a")]);
        assert_eq!(is(&toc, Context::Toc, "S"), "prefix", "{name}");
        assert_eq!(is(&toc, Context::Document, "S"), "view.send", "{name}");
        let outer = layers(name, &[(Context::Document, "v x")]);
        assert_eq!(
            is(&outer, Context::Cursor, "v"),
            "sel.start mode=char",
            "{name}"
        );
    }
}

/// A bound `esc` runs at once and stays the start of its sequences
/// (`Resolver::feed`), so it takes nothing from one of the reader's.
#[test]
fn guard_esc_keeps_its_binding_beside_a_sequence_of_mine() {
    let less = layers(
        "less",
        &[(Context::Document, "esc x"), (Context::Select, "esc x")],
    );
    assert_eq!(is(&less, Context::Document, "esc"), "both view.clear_link");
    assert_eq!(is(&less, Context::Select, "esc"), "both sel.clear");
    for name in ["vi", "emacs"] {
        let layers = layers(name, &[(Context::Document, "esc x")]);
        assert_eq!(
            is(&layers, Context::Document, "esc"),
            "both search.clear",
            "{name}"
        );
    }
}
