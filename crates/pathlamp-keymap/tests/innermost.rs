//! The innermost key context wins: in the shipped profiles, a key the
//! cursor mode begins a sequence with is the mode's, whatever the wait.

use pathlamp_keymap::{
    Context, Key, Layers, Lookup, Outcome, Resolver, base, lint_shipped, parse, profile,
};

fn ks(s: &str) -> Vec<Key> {
    s.split_whitespace().map(|k| parse(k).unwrap()).collect()
}

fn layers(name: &str) -> Layers {
    let mut layers = Layers::new(base().layer);
    layers.set_profile(name, profile(name).unwrap().layer);
    layers
}

fn feed(resolver: &mut Resolver, layers: &Layers, context: Context, keys: &str) -> Vec<Outcome> {
    let bindings = layers.bindings(context);
    ks(keys)
        .into_iter()
        .flat_map(|key| resolver.feed(&bindings, key))
        .collect()
}

#[test]
fn the_cursor_modes_find_keys_wait_for_their_character_whatever_the_wait() {
    let finds = [
        ("vi", ["f", "F", "t", "T"]),
        ("emacs", ["F", "t", "T", "F"]),
        ("less", ["f", "f", "f", "f"]),
    ];
    for (name, keys) in finds {
        let layers = layers(name);
        for key in keys {
            let mut resolver = Resolver::new();
            let out = feed(&mut resolver, &layers, Context::Cursor, key);
            assert_eq!(
                out,
                [Outcome::Pending { timeout: None }],
                "{name} {key} asks for no timeout"
            );
            let out = feed(&mut resolver, &layers, Context::Cursor, "x");
            assert!(
                matches!(&out[..], [Outcome::Resolved(r)] if r.command.starts_with("view.goto target=")
                    && r.command.contains("\\\"x\\\"")),
                "{name} {key} x: {out:?}"
            );
        }
    }
}

#[test]
fn in_less_esc_leaves_the_cursor_mode_at_once() {
    let layers = layers("less");
    let mut resolver = Resolver::new();
    let out = feed(&mut resolver, &layers, Context::Cursor, "esc");
    assert!(
        matches!(&out[..], [Outcome::Resolved(r)] if r.command == "view.column enabled=false"),
        "{out:?}"
    );
}

#[test]
fn a_key_the_cursor_mode_does_not_know_still_falls_through_to_the_document() {
    let layers = layers("vi");
    let mut resolver = Resolver::new();
    let out = feed(&mut resolver, &layers, Context::Cursor, "g g");
    assert!(
        matches!(&out[..], [.., Outcome::Resolved(r)] if r.command == "view.goto target=line value=1"),
        "{out:?}"
    );
    let toc = layers.bindings(Context::Toc);
    assert!(matches!(toc.lookup(&ks("w")), Lookup::Command(_)));
}

#[test]
fn the_cursor_modes_effective_bindings_do_not_list_the_hidden_ones() {
    let layers = layers("vi");
    let rows: Vec<String> = layers
        .effective(Context::Cursor)
        .iter()
        .map(|e| e.notation())
        .collect();
    assert!(rows.contains(&"f <char>".to_string()));
    for hidden in ["f", "F", "t", "T"] {
        assert!(!rows.contains(&hidden.to_string()), "{hidden} is listed");
    }
}

#[test]
fn lint_names_the_hidden_outer_bindings_as_information() {
    let report = lint_shipped(&[]).unwrap();
    assert!(report.errors.is_empty());
    for (profile, hidden) in [
        (
            "vi",
            &["hints.show", "view.goto target=link direction=prev"][..],
        ),
        ("less", &["view.scroll unit=page"][..]),
    ] {
        for command in hidden {
            assert!(
                report.info.iter().any(|p| p.profile == profile
                    && p.context == Context::Cursor
                    && p.command == *command
                    && p.problem.contains("hidden")),
                "{profile}: no info line for {command}"
            );
        }
    }
}

#[test]
fn in_vis_help_g_g_goes_to_the_top_and_g_question_goes_back() {
    let layers = layers("vi");
    let mut resolver = Resolver::new();
    let resolved = |out: Vec<Outcome>| -> Vec<String> {
        out.into_iter()
            .filter_map(|o| match o {
                Outcome::Resolved(r) => Some(r.command),
                _ => None,
            })
            .collect()
    };
    for (typed, context) in [
        ("g g", Context::Document),
        ("g h", Context::Document),
        ("g y", Context::Document),
    ] {
        let in_help = resolved(feed(&mut resolver, &layers, Context::Help, typed));
        let in_document = resolved(feed(&mut resolver, &layers, context, typed));
        assert!(!in_help.is_empty(), "{typed}");
        assert_eq!(in_help, in_document, "{typed}");
    }
    assert_eq!(
        resolved(feed(&mut resolver, &layers, Context::Help, "g ?")),
        ["nav.back"]
    );
}

#[test]
fn lint_hides_nothing_in_vis_help() {
    let report = lint_shipped(&["vi"]).unwrap();
    assert!(
        !report
            .info
            .iter()
            .any(|p| p.context == Context::Help && p.problem.contains("hidden")),
        "{:?}",
        report.info
    );
}
