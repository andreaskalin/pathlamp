use pathlamp_highlight::{
    Highlighted, Highlighter, InvalidSpan, LanguageId, TOKEN_CLASSES, TokenSpan, resolve_language,
    validate_spans,
};

/// Classes every word `fn` as a keyword; counts calls in its state.
struct Mock;

impl Highlighter for Mock {
    type State = usize;

    fn highlight(
        &self,
        _language: LanguageId,
        text: &str,
        state: Option<&usize>,
    ) -> Highlighted<usize> {
        let spans = text
            .match_indices("fn")
            .map(|(i, w)| TokenSpan {
                range: i..i + w.len(),
                class: "token.keyword",
            })
            .collect();
        Highlighted {
            spans,
            symbols: Vec::new(),
            state: state.copied().unwrap_or(0) + 1,
        }
    }
}

#[test]
fn taxonomy_is_the_fixed_nine() {
    assert_eq!(TOKEN_CLASSES.len(), 9);
    for c in TOKEN_CLASSES {
        assert!(c.starts_with("token."), "{c}");
    }
}

#[test]
fn trait_takes_language_text_and_state_and_returns_classed_spans() {
    let lang = resolve_language("rust").unwrap();
    let first = Mock.highlight(lang, "fn a() {}", None);
    assert_eq!(first.state, 1);
    assert_eq!(first.spans.len(), 1);
    let second = Mock.highlight(lang, "fn b() {}", Some(&first.state));
    assert_eq!(second.state, 2, "state is carried");
    assert_eq!(validate_spans("fn b() {}", &second.spans), Ok(()));
}

#[test]
fn rust_and_rs_resolve_to_the_same_id() {
    let a = resolve_language("rust").unwrap();
    assert_eq!(Some(a), resolve_language("rs"));
    assert_eq!(a.as_str(), "rust");
    assert_eq!(resolve_language("sh"), resolve_language("bash"));
    assert_eq!(resolve_language("js"), resolve_language("javascript"));
    assert_eq!(resolve_language("py"), resolve_language("python"));
    assert_eq!(resolve_language("Rust,ignore"), resolve_language("rs"));
}

#[test]
fn unknown_info_string_is_no_language() {
    assert_eq!(resolve_language("klingon"), None);
    assert_eq!(resolve_language(""), None);
}

#[test]
fn only_taxonomy_classes_are_valid_output() {
    let bad = [TokenSpan {
        range: 0..2,
        class: "token.bogus",
    }];
    assert_eq!(
        validate_spans("fn", &bad),
        Err(InvalidSpan::UnknownClass("token.bogus".into()))
    );
    let oob = [TokenSpan {
        range: 0..9,
        class: "token.keyword",
    }];
    assert_eq!(validate_spans("fn", &oob), Err(InvalidSpan::BadRange(0..9)));
}

#[test]
fn crate_source_has_no_global_state() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let forbidden = [
        ["Once", "Lock"].concat(),
        ["static", " mut"].concat(),
        ["thread", "_local"].concat(),
        ["Lazy", "Lock"].concat(),
    ];
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let src = std::fs::read_to_string(&path).unwrap();
        for word in &forbidden {
            assert!(!src.contains(word.as_str()), "{word} in {}", path.display());
        }
    }
}

fn span(range: std::ops::Range<usize>) -> [TokenSpan; 1] {
    [TokenSpan {
        range,
        class: "token.keyword",
    }]
}

#[test]
fn empty_and_reversed_ranges_are_invalid() {
    let (start, end) = (2, 1);
    let reversed = start..end;
    assert_eq!(
        validate_spans("fn", &span(1..1)),
        Err(InvalidSpan::BadRange(1..1))
    );
    assert_eq!(
        validate_spans("fn", &span(reversed.clone())),
        Err(InvalidSpan::BadRange(reversed))
    );
}

#[test]
fn ranges_inside_a_character_are_invalid() {
    let text = "aéb";
    assert_eq!(
        validate_spans(text, &span(0..2)),
        Err(InvalidSpan::BadRange(0..2))
    );
    assert_eq!(
        validate_spans(text, &span(2..4)),
        Err(InvalidSpan::BadRange(2..4))
    );
    assert_eq!(validate_spans(text, &span(1..3)), Ok(()));
    assert_eq!(validate_spans(text, &span(0..4)), Ok(()));
}

#[test]
fn a_range_ending_at_the_text_end_is_valid() {
    assert_eq!(validate_spans("fn", &span(0..2)), Ok(()));
}
