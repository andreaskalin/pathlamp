//! A digit typed where text is typed is a digit: the resolver asks the
//! context in effect whether it binds the digit before it starts a count
//! (`docs/command-signatures.md`, "Counts from the keyboard").

use codeless_keymap::{
    Context, Key, Layers, Outcome, Resolution, Resolver, base, lint_text, parse, profile,
};
use proptest::prelude::*;

fn ks(s: &str) -> Vec<Key> {
    s.split_whitespace().map(|k| parse(k).unwrap()).collect()
}

fn layers(name: &str) -> Layers {
    let mut layers = Layers::new(base().layer);
    layers.set_profile(name, profile(name).unwrap().layer);
    layers
}

/// Everything `keys` resolve to in `context`, each key fed with the
/// bindings of `context` as it is at that time.
fn resolutions(layers: &Layers, context: Context, keys: &str) -> Vec<Resolution> {
    let bindings = layers.bindings(context);
    let mut resolver = Resolver::new();
    let mut out = Vec::new();
    for key in ks(keys) {
        for outcome in resolver.feed(&bindings, key) {
            if let Outcome::Resolved(r) = outcome {
                out.push(r);
            }
        }
    }
    out
}

fn commands(layers: &Layers, context: Context, keys: &str) -> Vec<String> {
    resolutions(layers, context, keys)
        .into_iter()
        .map(|r| r.command)
        .collect()
}

fn insert(c: &str) -> String {
    format!(r#"prompt.edit action=insert text="\"{c}\"""#)
}

#[test]
fn digits_in_the_prompt_are_inserted_like_any_other_key() {
    for name in ["less", "vi", "emacs"] {
        assert_eq!(
            commands(&layers(name), Context::Prompt, "a 5 b 0 7"),
            ["a", "5", "b", "0", "7"].map(insert),
            "{name}"
        );
    }
}

#[test]
fn a_digit_in_the_prompt_carries_no_count() {
    let got = resolutions(&layers("less"), Context::Prompt, "5");
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].count, None);
    assert_eq!(got[0].keys, ks("5"));
}

#[test]
fn a_digit_in_hints_goes_through_the_char_row() {
    let got = resolutions(&layers("less"), Context::Hints, "7 0");
    assert_eq!(got.len(), 2, "{got:?}");
    assert!(got.iter().all(|r| r.count.is_none()));
    assert_eq!(got[0].command, r#"hints.type key="\"7\"""#);
    assert_eq!(got[1].command, r#"hints.type key="\"0\"""#);
}

#[test]
fn a_digit_in_ask_answers_no() {
    for digit in 1..=9 {
        assert_eq!(
            commands(&layers("less"), Context::Ask, &digit.to_string()),
            ["view.answer answer=no"],
            "{digit}"
        );
    }
}

#[test]
fn a_user_binding_of_a_digit_wins_over_the_count_in_document() {
    let mut layers = layers("less");
    layers
        .bind(Context::Document, &ks("5"), "nav.next")
        .unwrap();
    let got = resolutions(&layers, Context::Document, "5 j");
    assert_eq!(got[0].command, "nav.next");
    assert_eq!(got[0].count, None);
}

#[test]
fn a_digit_bound_in_document_is_that_key_in_the_contexts_that_fall_through_to_it() {
    let mut layers = layers("less");
    layers
        .bind(Context::Document, &ks("5"), "nav.next")
        .unwrap();
    let got = resolutions(&layers, Context::Toc, "5");
    assert_eq!(got[0].command, "nav.next");
    assert_eq!(got[0].count, None);
}

#[test]
fn a_digit_bound_in_document_hides_only_counts_that_start_with_it() {
    let mut layers = layers("less");
    layers
        .bind(Context::Document, &ks("5"), "nav.next")
        .unwrap();
    let got = resolutions(&layers, Context::Document, "1 5 j");
    assert_eq!(got[0].count, Some(15));
}

#[test]
fn the_context_in_effect_when_each_digit_arrives_decides() {
    let layers = layers("less");
    let document = layers.bindings(Context::Document);
    let prompt = layers.bindings(Context::Prompt);
    let mut resolver = Resolver::new();
    // `:` in the document, then the client switches to the prompt.
    let _ = resolver.feed(&document, parse("5").unwrap());
    resolver.reset();
    let out = resolver.feed(&prompt, parse("5").unwrap());
    assert!(
        matches!(&out[..], [Outcome::Resolved(r)] if r.command == insert("5")),
        "{out:?}"
    );
}

#[test]
fn lint_reports_a_digit_bound_as_a_key_in_a_counting_context() {
    for context in ["document", "toc", "dir", "results", "select", "help"] {
        let report =
            lint_text("test.toml", &format!("{context} = [[\"5\", \"nav.next\"]]")).unwrap();
        assert!(
            report.info.iter().any(|p| p.command == "nav.next"
                && p.problem.contains("hides counts that start with it")),
            "{context}: {:?}",
            report.info
        );
    }
}

#[test]
fn lint_does_not_mind_a_digit_where_text_is_typed_or_zero_anywhere() {
    for row in [
        "prompt = [[\"5\", \"prompt.edit action=yank\"]]",
        "hints = [[\"5\", \"hints.cancel\"]]",
        "ask = [[\"5\", \"view.answer answer=no\"]]",
        "document = [[\"0\", \"view.goto target=top\"]]",
    ] {
        let report = lint_text("test.toml", row).unwrap();
        assert!(
            !report
                .info
                .iter()
                .any(|p| p.problem.contains("hides counts")),
            "{row}: {:?}",
            report.info
        );
    }
}

proptest! {
    /// For every context whose `<char>` row inserts the key, any run of
    /// printable keys, digits included, reaches the context as the keys
    /// typed, in order.
    #[test]
    fn the_text_that_reaches_a_prompt_is_the_keys_typed(
        text in prop::collection::vec(prop::sample::select(
            "abcxyz0123456789 .-_/=:ZQ".chars().collect::<Vec<_>>()), 0..40)
    ) {
        let layers = layers("less");
        let bindings = layers.bindings(Context::Prompt);
        let mut resolver = Resolver::new();
        let mut typed = String::new();
        for c in &text {
            let key = if *c == ' ' { parse("space").unwrap() } else { parse(&c.to_string()).unwrap() };
            for outcome in resolver.feed(&bindings, key) {
                if let Outcome::Resolved(r) = outcome {
                    prop_assert_eq!(r.count, None);
                    let inner = r.command.split("text=\"\\\"").nth(1).and_then(|s| s.strip_suffix("\\\"\"")).unwrap_or("");
                    typed.push_str(if inner.is_empty() { " " } else { inner });
                }
            }
        }
        prop_assert_eq!(typed, text.iter().collect::<String>());
    }
}

#[test]
fn the_shipped_profiles_bind_no_digit_where_counts_are_typed() {
    let report = codeless_keymap::lint_shipped(&[]).unwrap();
    assert!(
        !report
            .info
            .iter()
            .any(|p| p.problem.contains("hides counts")),
        "{:?}",
        report.info
    );
}

#[test]
fn counts_in_document_are_unchanged_by_the_rule() {
    let layers = layers("less");
    let got = resolutions(&layers, Context::Document, "5 j 1 2 j 0 j");
    let counts: Vec<_> = got.iter().map(|r| r.count).collect();
    assert_eq!(counts, [Some(5), Some(12), None]);
}

#[test]
fn a_count_started_in_document_goes_on_when_the_next_context_binds_the_digit() {
    let layers = layers("less");
    let document = layers.bindings(Context::Document);
    let prompt = layers.bindings(Context::Prompt);
    let mut resolver = Resolver::new();
    let _ = resolver.feed(&document, parse("1").unwrap());
    let out = resolver.feed(&prompt, parse("2").unwrap());
    assert_eq!(out, [Outcome::Pending { timeout: None }]);
    assert_eq!(resolver.pending(), "12");
}
