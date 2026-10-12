//! `.editorconfig`: core gives a file's document the tab width its
//! `.editorconfig` declares, wherever a file is parsed, and decodes a
//! file declared Latin-1 as ISO 8859-1. On `fixtures/editorconfig`,
//! whose trees have `root = true` at their top.

use codeless_core::Session;
use serde_json::{Value, json};

fn fixture(name: &str) -> String {
    let path = format!(
        "{}/../../fixtures/editorconfig/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::canonicalize(path)
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

fn parse(session: &mut Session, name: &str) -> Value {
    let result = session
        .dispatch("doc.parse", json!({"path": fixture(name)}))
        .unwrap();
    result["document"].clone()
}

#[test]
fn doc_parse_gives_a_matched_file_its_tab_width_and_no_other() {
    let mut session = Session::new();
    let python = parse(&mut session, "project/tabs.py");
    assert_eq!(python["kind"], "source");
    assert_eq!(python["tab_width"], 2);
    assert!(
        python["text"]["text"].as_str().unwrap().contains('\t'),
        "the document keeps its tabs"
    );
    let go = parse(&mut session, "project/main.go");
    assert!(go.as_object().unwrap().get("tab_width").is_none());
}

#[test]
fn the_later_section_decides_the_tab_width_of_a_makefile() {
    let mut session = Session::new();
    assert_eq!(parse(&mut session, "precedence/Makefile")["tab_width"], 3);
    assert_eq!(parse(&mut session, "precedence/other.c")["tab_width"], 8);
    assert_eq!(
        parse(&mut session, "precedence/nested/Makefile")["tab_width"],
        3
    );
}

#[test]
fn the_option_tabs_width_does_not_change_what_doc_parse_returns() {
    let mut session = Session::new();
    session
        .dispatch("config.set", json!({"name": "tabs.width", "value": 8}))
        .unwrap();
    assert_eq!(parse(&mut session, "project/tabs.py")["tab_width"], 2);
    let go = parse(&mut session, "project/main.go");
    assert!(go.as_object().unwrap().get("tab_width").is_none());
}

#[test]
fn doc_open_nav_goto_and_dir_enter_give_the_document_its_tab_width() {
    let mut session = Session::new();
    session
        .dispatch("doc.open", json!({"path": fixture("project/tabs.py")}))
        .unwrap();
    assert_eq!(session.current_document().unwrap().tab_width, Some(2));
    session
        .dispatch(
            "nav.goto",
            json!({"path": fixture("precedence/other.c"), "line": 2}),
        )
        .unwrap();
    assert_eq!(session.current_document().unwrap().tab_width, Some(8));

    let mut session = Session::new();
    session
        .dispatch("dir.open", json!({"path": fixture("precedence")}))
        .unwrap();
    let listing = session.current_document().unwrap();
    assert_eq!(listing.tab_width, None, "a listing is not a file");
    let line = (1..=listing.text.line_count())
        .find(|&line| listing.text.line_text(line).unwrap().contains("Makefile"))
        .unwrap();
    session
        .dispatch("nav.update", json!({"pos": {"line": line}}))
        .unwrap();
    session.dispatch("dir.enter", json!({})).unwrap();
    let entered = session.current_document().unwrap();
    assert!(entered.path.ends_with("/Makefile"), "{}", entered.path);
    assert_eq!(entered.tab_width, Some(3));
}

#[test]
fn a_latin1_file_is_decoded_as_iso_8859_1() {
    let bytes = std::fs::read(fixture("project/latin1.txt")).unwrap();
    assert!(std::str::from_utf8(&bytes).is_err());
    let mut session = Session::new();
    let document = parse(&mut session, "project/latin1.txt");
    assert_eq!(
        document["text"]["text"],
        "caf\u{e9} na\u{ef}ve\n\tcsi \u{9b}31mred\n"
    );
    assert_eq!(document["text"]["replacements"], json!([]));
    assert!(document.as_object().unwrap().get("tab_width").is_none());
    let second = &document["blocks"][1]["source"];
    assert_eq!(second["start"]["offset"], "caf\u{e9} na\u{ef}ve\n".len());
}

#[test]
fn doc_text_and_doc_open_decode_a_latin1_file_the_same_way() {
    let mut session = Session::new();
    let text = session
        .dispatch("doc.text", json!({"path": fixture("project/latin1.txt")}))
        .unwrap();
    assert_eq!(text["text"], "caf\u{e9} na\u{ef}ve\n\tcsi \u{fffd}31mred\n");
    session
        .dispatch("doc.open", json!({"path": fixture("project/latin1.txt")}))
        .unwrap();
    let opened = session.current_document().unwrap();
    assert_eq!(opened.text.line_text(1), Some("caf\u{e9} na\u{ef}ve"));
    let text = session
        .dispatch(
            "doc.text",
            json!({"range": {"start": {"line": 1, "col": 4}, "end": {"line": 1, "col": 5}}}),
        )
        .unwrap();
    assert_eq!(text["text"], "\u{e9}");
}
