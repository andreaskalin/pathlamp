use pathlamp_highlight::{
    Highlighter, SyntectHighlighter, TokenSpan, resolve_language, validate_spans,
};

fn classes<'a>(text: &'a str, spans: &[TokenSpan], class: &str) -> Vec<&'a str> {
    spans
        .iter()
        .filter(|s| s.class == class)
        .map(|s| &text[s.range.clone()])
        .collect()
}

const RUST: &str = "fn main() {\n    let s = \"hi\";\n}\n";

#[test]
fn rust_block_has_keyword_and_string_spans() {
    let h = SyntectHighlighter::new();
    let out = h.highlight(resolve_language("rust").unwrap(), RUST, None);
    assert_eq!(validate_spans(RUST, &out.spans), Ok(()));
    let kw = classes(RUST, &out.spans, "token.keyword");
    assert!(kw.contains(&"fn"), "{kw:?}");
    assert!(kw.contains(&"let"), "{kw:?}");
    let strings = classes(RUST, &out.spans, "token.string");
    assert!(strings.iter().any(|s| s.contains("hi")), "{strings:?}");
}

#[test]
fn unknown_language_is_plain_text() {
    let h = SyntectHighlighter::new();
    let out = h.highlight_info("klingon", RUST, None);
    assert!(out.spans.is_empty());
}

#[test]
fn every_resolvable_language_has_a_syntax() {
    let h = SyntectHighlighter::new();
    let samples = [
        ("rust", "fn a() {}\n"),
        ("python", "def a():\n    return 1\n"),
        ("javascript", "const a = 1;\n"),
        ("typescript", "const a: number = 1;\n"),
        ("shell", "if true; then echo hi; fi\n"),
        ("go", "func main() {}\n"),
        ("json", "{\"a\": 1}\n"),
        ("toml", "[a]\nb = \"c\"\n"),
        ("yaml", "a: 1\n"),
        ("css", "a { color: red; }\n"),
        ("sql", "SELECT 1 FROM t;\n"),
        ("c", "int main() { return 0; }\n"),
        ("cpp", "int main() { return 0; }\n"),
        ("java", "class A {}\n"),
        ("ruby", "def a; end\n"),
    ];
    for (info, text) in samples {
        let out = h.highlight(resolve_language(info).unwrap(), text, None);
        assert!(!out.spans.is_empty(), "{info} was left plain");
        assert_eq!(validate_spans(text, &out.spans), Ok(()), "{info}");
    }
}

#[test]
fn text_without_a_final_newline_is_highlighted_in_bounds() {
    let h = SyntectHighlighter::new();
    let text = "let s = \"hi\"";
    let out = h.highlight(resolve_language("rust").unwrap(), text, None);
    assert_eq!(validate_spans(text, &out.spans), Ok(()));
    assert!(!classes(text, &out.spans, "token.string").is_empty());
}

#[test]
fn state_resumes_inside_a_block_comment() {
    let h = SyntectHighlighter::new();
    let lang = resolve_language("rust").unwrap();
    let first = h.highlight(lang, "/* open\n", None);
    let second = h.highlight(lang, "still comment\n", Some(&first.state));
    assert_eq!(
        classes("still comment\n", &second.spans, "token.comment"),
        vec!["still comment\n"]
    );
}

#[test]
fn multibyte_text_keeps_char_boundaries() {
    let h = SyntectHighlighter::new();
    let text = "let s = \"åäö→\"; // ü\n";
    let out = h.highlight(resolve_language("rust").unwrap(), text, None);
    assert_eq!(validate_spans(text, &out.spans), Ok(()));
}

#[test]
fn two_highlighters_on_two_threads_are_independent() {
    let run = |info: &'static str, text: &'static str| {
        std::thread::spawn(move || {
            let h = SyntectHighlighter::new();
            let mut last = None;
            for _ in 0..20 {
                let out = h.highlight(resolve_language(info).unwrap(), text, None);
                if let Some(prev) = &last {
                    assert_eq!(prev, &out.spans);
                }
                last = Some(out.spans);
            }
            last.unwrap()
        })
    };
    let rust = run("rust", RUST);
    let py = run("python", "def f():\n    return \"x\"\n");
    let (rust, py) = (rust.join().unwrap(), py.join().unwrap());
    let alone = SyntectHighlighter::new()
        .highlight(resolve_language("rust").unwrap(), RUST, None)
        .spans;
    assert_eq!(rust, alone);
    assert!(classes("def f():\n    return \"x\"\n", &py, "token.keyword").contains(&"def"));
}

fn spans_of(text: &str) -> Vec<(&str, &'static str)> {
    let h = SyntectHighlighter::new();
    let out = h.highlight(resolve_language("rust").unwrap(), text, None);
    out.spans
        .iter()
        .map(|s| (&text[s.range.clone()], s.class))
        .collect()
}

#[test]
fn a_string_is_one_span_not_one_per_scope_change() {
    let spans = spans_of("let s = \"hi\";\n");
    let strings: Vec<_> = spans.iter().filter(|(_, c)| *c == "token.string").collect();
    assert_eq!(strings, [&("\"hi\"", "token.string")], "{spans:?}");
}

#[test]
fn spans_of_the_same_class_with_a_gap_stay_apart() {
    let spans = spans_of("let mut x;\n");
    let kw: Vec<_> = spans
        .iter()
        .filter(|(_, c)| *c == "token.keyword")
        .map(|(t, _)| *t)
        .collect();
    assert_eq!(kw, ["let", "mut"], "{spans:?}");
}

#[test]
fn touching_spans_of_different_classes_stay_apart() {
    // `1u8`: the number and its suffix; and `"a"` next to a comment.
    let text = "let s = \"a\";//c\n";
    let spans = spans_of(text);
    assert!(spans.contains(&("\"a\"", "token.string")), "{spans:?}");
    assert!(spans.contains(&("//c\n", "token.comment")), "{spans:?}");
}

#[test]
fn a_block_comment_over_lines_is_one_span() {
    let text = "/* a\nb\nc */\nfn x() {}\n";
    let spans = spans_of(text);
    let comment: Vec<_> = spans
        .iter()
        .filter(|(_, c)| *c == "token.comment")
        .collect();
    assert_eq!(comment.len(), 1, "{spans:?}");
    assert!(comment[0].0.starts_with("/* a") && comment[0].0.contains("c */"));
}
