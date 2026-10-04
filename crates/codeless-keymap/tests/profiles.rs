use codeless_keymap::{
    Context, Key, Layer, Layers, LoadErrorKind, Lookup, Outcome, PROFILE_NAMES, Resolver, base,
    load, notation, parse, profile, shipped_files,
};
use proptest::prelude::*;

fn ks(s: &str) -> Vec<Key> {
    s.split_whitespace().map(|k| parse(k).unwrap()).collect()
}

#[test]
fn every_shipped_file_loads_and_is_not_empty() {
    assert_eq!(shipped_files().len(), 1 + PROFILE_NAMES.len());
    for (file, text) in shipped_files() {
        let loaded = load(file, text).unwrap_or_else(|e| panic!("{e}"));
        assert!(!loaded.entries.is_empty(), "{file} has no rows");
    }
    assert!(!base().entries.is_empty());
    for name in PROFILE_NAMES {
        assert!(profile(name).is_some());
    }
    assert!(profile("nano").is_none());
}

#[test]
fn shipped_profiles_have_no_duplicate_rows() {
    for (file, text) in shipped_files() {
        let loaded = load(file, text).unwrap();
        for (i, a) in loaded.entries.iter().enumerate() {
            for b in &loaded.entries[i + 1..] {
                assert!(
                    (a.context, &a.keys) != (b.context, &b.keys),
                    "{file}: `{}` twice in {}",
                    a.notation,
                    a.context
                );
            }
        }
    }
}

#[test]
fn a_duplicate_sequence_loads_and_both_rows_are_reported() {
    let text = r#"
document = [
    ["j", "view.scroll unit=line"],
    ["k", "view.scroll unit=line count=-1"],
    ["j", "view.scroll unit=page"],
]
"#;
    let loaded = load("dup.toml", text).unwrap();
    let rows: Vec<_> = loaded
        .entries
        .iter()
        .map(|e| (e.notation.as_str(), e.command.as_str()))
        .collect();
    assert_eq!(
        rows,
        [
            ("j", "view.scroll unit=line"),
            ("k", "view.scroll unit=line count=-1"),
            ("j", "view.scroll unit=page"),
        ]
    );
    // The layer, being a map, keeps the later row.
    let layers = Layers::new(loaded.layer);
    let j = layers
        .effective(Context::Document)
        .into_iter()
        .find(|e| e.notation() == "j")
        .unwrap();
    assert_eq!(j.command, "view.scroll unit=page");
}

fn error_of(text: &str) -> (String, LoadErrorKind) {
    let e = load("x.toml", text).unwrap_err();
    (e.to_string(), e.kind)
}

#[test]
fn a_malformed_key_names_file_context_and_row() {
    let (msg, kind) = error_of("document = [[\"j\", \"a.b\"], [\"ctrl-\", \"c.d\"]]");
    assert!(matches!(kind, LoadErrorKind::BadKey(_)), "{kind:?}");
    assert!(
        msg.starts_with("x.toml, context `document`, row 2: "),
        "{msg}"
    );
}

#[test]
fn an_unknown_context_names_file_and_context() {
    let (msg, kind) = error_of("pager = [[\"j\", \"a.b\"]]");
    assert_eq!(kind, LoadErrorKind::UnknownContext);
    assert!(msg.starts_with("x.toml, context `pager`: "), "{msg}");
}

#[test]
fn an_empty_sequence_names_file_context_and_row() {
    let (msg, kind) = error_of("dir = [[\"enter\", \"a.b\"], [\"  \", \"c.d\"]]");
    assert_eq!(kind, LoadErrorKind::EmptySequence);
    assert!(msg.starts_with("x.toml, context `dir`, row 2: "), "{msg}");
}

#[test]
fn badly_shaped_data_is_an_error() {
    assert_eq!(error_of("document = \"j\"").1, LoadErrorKind::NotRows,);
    assert_eq!(error_of("document = [[\"j\"]]").1, LoadErrorKind::BadRow,);
    assert_eq!(error_of("document = [[\"j\", 3]]").1, LoadErrorKind::BadRow,);
    assert!(matches!(
        error_of("document = [").1,
        LoadErrorKind::Syntax(_)
    ));
}

fn feed(layer: Layer, keys: &str) -> Vec<String> {
    let bindings = Layers::new(layer).bindings(Context::Document);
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

const MARKS: &str = r#"
document = [
    ["m <char>", "mark.set name={char}"],
    ["m x", "mark.special"],
]
"#;

#[test]
fn char_matches_any_printable_key_and_fills_the_command() {
    let layer = load("marks.toml", MARKS).unwrap().layer;
    assert_eq!(feed(layer.clone(), "m a"), [r#"mark.set name="\"a\"""#]);
    assert_eq!(feed(layer, "m G"), [r#"mark.set name="\"G\"""#]);
}

#[test]
fn a_specific_binding_wins_over_char() {
    let layer = load("marks.toml", MARKS).unwrap().layer;
    assert_eq!(feed(layer, "m x"), ["mark.special"]);
}

#[test]
fn char_does_not_match_chords_and_named_keys() {
    let layer = load("marks.toml", MARKS).unwrap().layer;
    for keys in ["m ctrl-a", "m alt-a", "m enter", "m space", "m esc"] {
        assert!(feed(layer.clone(), keys).is_empty(), "{keys}");
    }
}

#[test]
fn char_is_shown_as_written() {
    let layers = Layers::new(load("marks.toml", MARKS).unwrap().layer);
    let shown: Vec<_> = layers
        .effective(Context::Document)
        .iter()
        .map(|e| e.notation())
        .collect();
    assert_eq!(shown, ["m <char>", "m x"]);
    assert_eq!(notation(&ks("m <char>")), "m <char>");
    assert!(parse("ctrl-<char>").is_err());
}

#[test]
fn char_is_a_prefix_step_in_lookup() {
    let bindings =
        Layers::new(load("marks.toml", MARKS).unwrap().layer).bindings(Context::Document);
    assert_eq!(bindings.lookup(&ks("m")), Lookup::Prefix);
    assert_eq!(
        bindings.lookup(&ks("m q")),
        Lookup::Command("mark.set name={char}")
    );
}

#[test]
fn quotes_and_backslashes_survive_substitution() {
    let layer = load("marks.toml", MARKS).unwrap().layer;
    assert_eq!(feed(layer.clone(), "m \""), [r#"mark.set name="\"\\\"\"""#]);
    assert_eq!(feed(layer, "m \\"), [r#"mark.set name="\"\\\\\"""#]);
}

fn any_context() -> impl Strategy<Value = Context> {
    (0..Context::ALL.len()).prop_map(|i| Context::ALL[i])
}

fn any_sequence() -> impl Strategy<Value = String> {
    proptest::collection::vec(
        "[a-zA-Z0-9]|ctrl-[a-z]|alt-[a-z]|enter|space|tab|f[1-9]|<char>",
        1..4,
    )
    .prop_map(|v| v.join(" "))
}

fn toml_string(s: &str) -> String {
    toml::Value::String(s.to_string()).to_string()
}

proptest! {
    #[test]
    fn writing_bindings_as_toml_and_loading_gives_the_same_layer_and_rows(
        rows in proptest::collection::vec(
            (any_context(), any_sequence(), "[a-z.]{1,8}( [a-z]{1,4}=[a-z0-9\"\\\\ ]{1,4})?"),
            0..24,
        ),
        order in Just(Context::ALL.to_vec()).prop_shuffle(),
    ) {
        // Contexts are written in the generated `order`, rows in the
        // generated order within each.
        let mut text = String::new();
        let mut expected = Vec::new();
        let mut layer = Layer::new();
        for context in order {
            let mine: Vec<_> = rows.iter().filter(|r| r.0 == context).collect();
            if mine.is_empty() {
                continue;
            }
            text.push_str(&format!("{} = [\n", context.name()));
            for (_, keys, command) in mine {
                text.push_str(&format!("  [{}, {}],\n", toml_string(keys), toml_string(command)));
                layer.bind(context, &ks(keys), command.as_str()).unwrap();
                expected.push((context, keys.clone(), command.clone()));
            }
            text.push_str("]\n");
        }
        let loaded = load("p.toml", &text).unwrap();
        let got: Vec<_> = loaded
            .entries
            .iter()
            .map(|e| (e.context, e.notation.clone(), e.command.clone()))
            .collect();
        prop_assert_eq!(got, expected);
        let (a, b) = (Layers::new(loaded.layer), Layers::new(layer));
        for context in Context::ALL {
            prop_assert_eq!(a.effective(context), b.effective(context));
        }
    }
}

#[test]
fn base_binds_only_unmodified_keys_and_only_the_document_context() {
    // Stands in for `keys.lint` until it exists.
    let (_, text) = shipped_files()[0];
    assert!(!text.contains("ctrl-") && !text.contains("alt-"));
    let base = base();
    assert!(base.entries.iter().all(|e| e.context == Context::Document));
    for entry in &base.entries {
        for key in entry.notation.split_whitespace() {
            assert!(!key.contains('-'), "{} is modified", entry.notation);
        }
    }
}
