//! A key sequence of the reader's own whose first key a shipped profile
//! binds: where the profile's `give_way` list names the key, its binding
//! alone gives way, and else it runs by the key timeout as ever (release
//! 5, own-sequence-before-a-shipped-key). The lists name the keys that
//! 0.2.2 did not bind.

use pathlamp_keymap::{Context, Key, Layers, Lookup, base, lint_text, load, parse, profile};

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
fn a_key_that_0_2_2_bound_runs_by_the_timeout_as_it_did() {
    let less = layers(
        "less",
        &[(Context::Document, "g s"), (Context::Document, "& &")],
    );
    assert_eq!(
        is(&less, Context::Document, "g"),
        "both view.goto target=line value=1"
    );
    assert_eq!(
        is(&less, Context::Document, "&"),
        "both prompt.open kind=lines"
    );
    for name in PROFILES {
        let layers = layers(name, &[(Context::Document, "j k")]);
        assert_eq!(
            is(&layers, Context::Document, "j"),
            "both view.scroll unit=line",
            "{name}"
        );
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

/// What the files of 0.2.2 bound alone, by file and context.
const KEYS_OF_0_2_2: &str = include_str!("keys_of_0_2_2.toml");

/// A key is in the way of a sequence that worked in 0.2.2 when 0.2.2 did
/// not bind it in that context: one it fell through to did not count, since
/// the sequence hid the key there. So a key that is bound from now on and is
/// in no `give_way` list fails here. `esc` gives way nowhere: it runs at once
/// and stays the start. Nobody had keys in `link`, which is new.
#[test]
fn a_shipped_key_gives_way_just_when_0_2_2_did_not_bind_it() {
    let old: toml::Table = KEYS_OF_0_2_2.parse().unwrap();
    let mut wrong = Vec::new();
    for name in PROFILES {
        let shipped = layers(name, &[]);
        for context in Context::ALL {
            let bound = |context: Context, key: &str| {
                ["base", name].iter().any(|file| {
                    old[*file]
                        .get(context.name())
                        .and_then(toml::Value::as_str)
                        .is_some_and(|keys| keys.split(' ').any(|k| k == key))
                })
            };
            for e in shipped.effective(context) {
                let key = e.notation();
                if e.context != context || e.keys.len() != 1 || key == "<char>" {
                    continue;
                }
                let was = bound(context, &key) || context == Context::Link;
                let own = format!("{key} x");
                let given = layers(name, &[(context, &own)]);
                let gives_way = is(&given, context, &key) == "prefix";
                if gives_way != (!was && key != "esc") {
                    wrong.push(format!("{name} {context} `{key}`: gives way {gives_way}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// What the lint says of the `give_way` list of the profile `text`.
fn listed_faults(text: &str) -> Vec<String> {
    lint_text("vi", text)
        .expect("a profile with a `give_way` list loads")
        .errors
        .into_iter()
        .map(|p| p.problem)
        .filter(|p| p.contains("give_way"))
        .collect()
}

#[test]
fn a_name_on_a_give_way_list_that_is_not_bound_is_a_lint_error() {
    assert_eq!(
        listed_faults("give_way = { document = [\"Z\", \"q\"] }\n"),
        ["`Z` is in `give_way` but is not bound in `document`"]
    );
}

#[test]
fn a_give_way_list_holds_single_keys() {
    let error = load("vi", "give_way = { document = [\"g g\"] }\n").unwrap_err();
    assert!(error.to_string().contains("single keys"), "{error}");
}
