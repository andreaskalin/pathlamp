//! Every command of this crate, through `Session::dispatch`, on real
//! files from `fixtures/`.

use pathlamp_command::code;
use pathlamp_core::Session;
use serde_json::{Value, json};

fn fixture(name: &str) -> String {
    format!("{}/../../fixtures/{name}", env!("CARGO_MANIFEST_DIR"))
}

fn dispatch(method: &str, params: Value) -> Result<Value, pathlamp_command::Error> {
    Session::new().dispatch(method, params)
}

#[test]
fn ping_returns_an_empty_object() {
    assert_eq!(dispatch("rpc.ping", json!({})), Ok(json!({})));
}

#[test]
fn every_command_is_registered_once_in_the_session() {
    let session = Session::new();
    let names: Vec<&str> = session.registry().commands().map(|c| c.name()).collect();
    assert_eq!(
        names,
        [
            "bookmark.delete",
            "bookmark.jump",
            "bookmark.list",
            "bookmark.set",
            "config.get",
            "config.list",
            "config.reload",
            "config.set",
            "config.sources",
            "config.toggle",
            "dir.collapse",
            "dir.enter",
            "dir.expand",
            "dir.filter",
            "dir.find",
            "dir.open",
            "dir.preview",
            "dir.sibling",
            "dir.sort",
            "dir.toggle_hidden",
            "dir.up",
            "doc.blocks",
            "doc.close",
            "doc.draw",
            "doc.info",
            "doc.links",
            "doc.list",
            "doc.open",
            "doc.outline",
            "doc.parse",
            "doc.reload",
            "doc.text",
            "events.subscribe",
            "events.unsubscribe",
            "fs.classify",
            "fs.list",
            "fs.resolve",
            "fs.root",
            "fs.stat",
            "git.blame",
            "git.diff",
            "git.show",
            "git.status",
            "help.open",
            "job.cancel",
            "job.list",
            "job.status",
            "job.wait",
            "keys.bind",
            "keys.effective",
            "keys.feed",
            "keys.lint",
            "keys.profile",
            "keys.unbind",
            "mark.delete",
            "mark.get",
            "mark.jump",
            "mark.list",
            "mark.set",
            "nav.back",
            "nav.breadcrumbs",
            "nav.follow",
            "nav.forward",
            "nav.goto",
            "nav.history",
            "nav.jump",
            "nav.update",
            "nav.visited",
            "prompt.complete",
            "rpc.discover",
            "rpc.ping",
            "search.abort",
            "search.accept",
            "search.clear",
            "search.files",
            "search.filter_lines",
            "search.headings",
            "search.history",
            "search.matches",
            "search.next",
            "search.prev",
            "search.recall",
            "search.start",
            "search.tree",
            "search.update",
            "session.close",
            "session.info",
            "session.list",
            "session.rename",
            "sym.callees",
            "sym.callers",
            "sym.definition",
            "sym.index",
            "sym.outline",
            "sym.references",
            "sym.rules",
            "sym.search",
            "text.fuzzy",
            "text.search",
            "user.changes",
            "user.follow",
            "user.open_editor",
            "user.open_with",
            "user.send",
            "user.send_kitty",
            "user.send_pane",
            "user.send_panes",
            "user.send_tmux",
            "user.send_wezterm",
            "user.send_zellij"
        ]
    );
}

#[test]
fn parse_gives_a_text_document_with_one_block_per_line() {
    let path = fixture("text/crlf.txt");
    let result = dispatch("doc.parse", json!({ "path": path })).unwrap();
    let document = &result["document"];
    assert_eq!(document["kind"], "text");
    assert_eq!(document["path"], path);
    let text = std::fs::read_to_string(&path).unwrap();
    assert_eq!(document["text"]["text"], text);
    let lines = text.lines().count();
    assert_eq!(document["blocks"].as_array().unwrap().len(), lines);
    assert_eq!(document["blocks"][0]["kind"], "line");
}

#[test]
fn parse_of_a_missing_file_is_1001_not_found() {
    let error = dispatch("doc.parse", json!({"path": fixture("does-not-exist.md")})).unwrap_err();
    assert_eq!(error.code(), code::NOT_FOUND);
    assert_eq!(error.kind(), "doc.not_found");
    assert!(error.message().contains("does-not-exist.md"), "{error}");
}

#[test]
fn parse_of_a_directory_is_1003_unreadable() {
    let error = dispatch("doc.parse", json!({"path": fixture("text")})).unwrap_err();
    assert_eq!(error.code(), code::NOT_PERMITTED);
    assert_eq!(error.kind(), "doc.unreadable");
}

#[test]
fn parse_needs_a_path() {
    let error = dispatch("doc.parse", json!({})).unwrap_err();
    assert_eq!(error.code(), code::INVALID_PARAMS);
}

#[test]
fn text_by_lines_gives_the_first_line_with_its_terminator() {
    let path = fixture("text/crlf.txt");
    let first = std::fs::read_to_string(&path).unwrap();
    let first = &first[..first.find("\r\n").unwrap() + 2];
    let result = dispatch(
        "doc.text",
        json!({"path": path, "range": {"start": {"line": 1}, "end": {"line": 2}}}),
    );
    assert_eq!(result, Ok(json!({ "text": first })));
}

#[test]
fn text_by_offsets_and_by_line_col_agree() {
    let path = fixture("text/cjk.txt");
    let by_offset = dispatch(
        "doc.text",
        json!({"path": path, "range": {"start": {"offset": 0}, "end": {"offset": 3}}}),
    );
    let by_col = dispatch(
        "doc.text",
        json!({"path": path, "range": {"start": {"line": 1, "col": 1}, "end": {"line": 1, "col": 4}}}),
    );
    assert_eq!(by_offset, Ok(json!({"text": "CJK"})));
    assert_eq!(by_col, by_offset);
}

#[test]
fn text_without_range_is_the_whole_file() {
    let path = fixture("text/emoji.txt");
    let text = std::fs::read_to_string(&path).unwrap();
    assert_eq!(
        dispatch("doc.text", json!({ "path": path })),
        Ok(json!({ "text": text }))
    );
}

#[test]
fn a_bad_range_is_minus_32602_invalid_range() {
    let path = fixture("text/crlf.txt");
    for range in [
        json!({"start": {"line": 999}, "end": {"line": 1000}}),
        json!({"start": {"line": 2}, "end": {"line": 1}}),
        json!({"start": {}, "end": {"line": 1}}),
        json!({"start": {"offset": 1_000_000}, "end": {"offset": 1_000_001}}),
    ] {
        let error = dispatch("doc.text", json!({"path": path, "range": range})).unwrap_err();
        assert_eq!(error.code(), code::INVALID_PARAMS, "{range}");
        assert_eq!(error.kind(), "doc.invalid_range", "{range}");
    }
}

#[test]
fn text_is_sanitised() {
    for name in ["hostile/escape-sequences.txt", "hostile/c1-controls.bin"] {
        let result = dispatch("doc.text", json!({"path": fixture(name)})).unwrap();
        let text = result["text"].as_str().unwrap();
        assert!(
            !text.chars().any(|c| matches!(c,
                '\u{1b}' | '\u{7f}' | '\u{80}'..='\u{9f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')),
            "{name}"
        );
    }
    let escapes = dispatch(
        "doc.text",
        json!({"path": fixture("hostile/escape-sequences.txt")}),
    );
    assert!(escapes.unwrap()["text"].as_str().unwrap().contains("^["));
}

#[test]
fn unknown_parameters_are_rejected() {
    let error = dispatch(
        "doc.text",
        json!({"path": fixture("text/cjk.txt"), "rnage": {}}),
    )
    .unwrap_err();
    assert_eq!(error.kind(), "rpc.unknown_param");
}

#[test]
fn links_lists_every_link_of_a_markdown_file_in_document_order() {
    let result = dispatch("doc.links", json!({"path": fixture("markdown/links.md")})).unwrap();
    let links = result["links"].as_array().unwrap();
    let got: Vec<(&str, &str, &str)> = links
        .iter()
        .map(|l| {
            (
                l["id"].as_str().unwrap(),
                l["kind"].as_str().unwrap(),
                l["target"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            ("l1", "explicit", "https://example.com/a"),
            ("l2", "explicit", "docs/guide.md"),
            ("l3", "reference", "https://example.com/ref"),
            ("l4", "reference", "https://example.com/ref"),
            ("l5", "reference", "https://example.com/ref"),
            ("l6", "autolink", "https://example.com/angle"),
            ("l7", "autolink", "https://example.com/bare"),
            ("l8", "autolink", "http://www.example.com/www"),
            ("l9", "explicit", "img/pic.png"),
            ("l10", "explicit", "https://example.com/badge"),
            ("l11", "explicit", "img/badge.svg"),
            ("l12", "footnote", "note"),
            ("l13", "explicit", "item.md"),
            ("l14", "explicit", "quote.md"),
        ]
    );
}

#[test]
fn links_carry_title_and_source_range() {
    let result = dispatch("doc.links", json!({"path": fixture("markdown/links.md")})).unwrap();
    let links = result["links"].as_array().unwrap();
    assert_eq!(links[0]["title"], "A title");
    assert_eq!(links[0]["source"]["start"]["line"], 3);
    assert_eq!(links[0]["source"]["start"]["col"], 4);
    assert!(links[1].get("title").is_none());
    // The image's title is its alt text.
    assert_eq!(links[8]["title"], "the alt text");
}

#[test]
fn links_leave_out_an_undefined_reference() {
    let result = dispatch("doc.links", json!({"path": fixture("markdown/links.md")})).unwrap();
    let targets: Vec<&str> = result["links"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["target"].as_str().unwrap())
        .collect();
    assert!(!targets.contains(&"nope") && !targets.contains(&"gone"));
}

#[test]
fn links_parse_any_file_as_markdown() {
    let result = dispatch("doc.links", json!({"path": fixture("text/crlf.txt")})).unwrap();
    assert_eq!(result, json!({"links": [], "complete": true}));
}

#[test]
fn links_of_a_missing_file_is_1001_not_found() {
    let error = dispatch("doc.links", json!({"path": "/no/such/file.md"})).unwrap_err();
    assert_eq!(error.kind(), "doc.not_found");
}

#[test]
fn links_with_a_range_are_those_that_share_a_character_with_it_or_begin_where_it_does() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("ranged.md");
    std::fs::write(&path, "[a](a.md) [b](b.md)\n\n- [c](c.md)\n- [d](d.md)\n").unwrap();
    let targets = |start: Value, end: Value| -> Vec<String> {
        let params = json!({"path": path, "range": {"start": start, "end": end}});
        let result = dispatch("doc.links", params).unwrap();
        let links = result["links"].as_array().unwrap();
        links
            .iter()
            .map(|link| link["target"].as_str().unwrap().to_owned())
            .collect()
    };
    let at = |line: u64, col: u64| json!({"line": line, "col": col});
    // An empty range: the link at that place, or none.
    assert_eq!(targets(at(1, 1), at(1, 1)), ["a.md"]);
    assert_eq!(targets(at(1, 3), at(1, 3)), ["a.md"]);
    assert_eq!(targets(at(1, 10), at(1, 10)), Vec::<String>::new());
    assert_eq!(targets(at(4, 3), at(4, 3)), ["d.md"]);
    // A longer one: every link it cuts into, and no neighbour it only touches.
    assert_eq!(targets(at(1, 1), at(1, 11)), ["a.md"]);
    assert_eq!(targets(at(1, 9), at(3, 4)), ["a.md", "b.md", "c.md"]);
}

#[test]
fn links_with_a_range_reach_into_a_tables_cell_and_are_checked() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("table.md");
    let text = "| a | b |\n|---|---|\n| [c](c.md) | [d](table.md) |\n\n[e](e.md)\n";
    std::fs::write(&path, text).unwrap();
    let range = json!({"start": {"line": 3, "col": 16}, "end": {"line": 3, "col": 17}});
    let params = json!({"path": path, "range": range, "check": true});
    let result = dispatch("doc.links", params).unwrap();
    let links = result["links"].as_array().unwrap();
    assert_eq!(links.len(), 1, "{result}");
    assert_eq!(links[0]["target"], "table.md");
    assert_eq!(links[0]["broken"], false);
}

#[test]
fn links_with_a_range_are_those_of_a_results_document_too() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("lines.txt");
    std::fs::write(&path, "one\ntwo\nthree\n").unwrap();
    let mut session = Session::new();
    session
        .dispatch("search.filter_lines", json!({"path": path, "pattern": "t"}))
        .unwrap();
    let at = json!({"line": 2});
    let params = json!({"range": {"start": at, "end": at}});
    let result = session.dispatch("doc.links", params).unwrap();
    let links = result["links"].as_array().unwrap();
    assert_eq!(links.len(), 1, "{result}");
    let target = links[0]["target"].as_str().unwrap();
    assert!(target.ends_with("lines.txt:3:1"), "{target}");
}

#[test]
fn links_with_a_range_that_ends_before_it_starts_is_invalid() {
    let path = fixture("markdown/outline.md");
    let range = json!({"start": {"line": 2}, "end": {"line": 1}});
    let error = dispatch("doc.links", json!({"path": path, "range": range})).unwrap_err();
    assert_eq!(error.kind(), "doc.invalid_range");
}

#[test]
fn links_with_a_range_outside_the_text_is_invalid() {
    let path = fixture("markdown/outline.md");
    let range = json!({"start": {"line": 100_000}, "end": {"line": 100_000}});
    let error = dispatch("doc.links", json!({"path": path, "range": range})).unwrap_err();
    assert_eq!(error.kind(), "doc.invalid_range");
}

#[test]
fn outline_lists_headings_in_order_with_levels_slugs_and_locations() {
    let path = fixture("markdown/outline.md");
    let result = dispatch("doc.outline", json!({ "path": path })).unwrap();
    let headings = result["headings"].as_array().unwrap();
    assert_eq!(headings.len(), 20);
    assert_eq!(headings[0]["level"], 1);
    assert_eq!(headings[0]["slug"], "outline-fixture");
    assert_eq!(headings[0]["text"], "Outline fixture");
    assert_eq!(headings[0]["location"]["path"], path);
    assert_eq!(
        headings[0]["location"]["pos"],
        json!({"offset": 0, "line": 1, "col": 1})
    );
    let slugs: Vec<&str> = headings
        .iter()
        .map(|h| h["slug"].as_str().unwrap())
        .collect();
    assert_eq!(&slugs[11..13], ["foo", "foo-1"]);
    assert_eq!(slugs[18], "foo-3");
}

#[test]
fn outline_locations_point_at_the_heading_source() {
    let path = fixture("markdown/outline.md");
    let text = std::fs::read_to_string(&path).unwrap();
    let result = dispatch("doc.outline", json!({ "path": path })).unwrap();
    for h in result["headings"].as_array().unwrap() {
        let pos = &h["location"]["pos"];
        let offset = pos["offset"].as_u64().unwrap() as usize;
        let rest = &text[offset..];
        let text_of_h = h["text"].as_str().unwrap();
        assert!(
            rest.starts_with('#') || rest.starts_with(text_of_h),
            "{h}: {:?}",
            &rest[..20.min(rest.len())]
        );
        let line = text[..offset].matches('\n').count() + 1;
        assert_eq!(pos["line"], line);
    }
}

#[test]
fn outline_of_a_text_file_has_no_headings() {
    let result = dispatch("doc.outline", json!({"path": fixture("text/crlf.txt")})).unwrap();
    assert_eq!(result["headings"], json!([]));
    assert_eq!(result["complete"], true);
}

#[test]
fn a_text_file_with_a_line_written_as_a_heading_has_no_heading() {
    let temp = tempfile::Builder::new()
        .prefix("pathlamp-outline-txt-")
        .tempdir()
        .unwrap();
    let path = temp.path().join("notes.txt");
    std::fs::write(&path, "# Title\n\nwords\n").unwrap();
    let result = dispatch("doc.outline", json!({"path": path.to_str().unwrap()})).unwrap();
    assert_eq!(result["headings"], json!([]));
}

#[test]
fn outline_without_a_path_needs_a_current_document() {
    let error = dispatch("doc.outline", json!({})).unwrap_err();
    assert_eq!(error.code(), code::NOT_FOUND);
}

#[test]
fn outline_of_a_missing_file_is_1001_and_of_a_directory_1003() {
    let error = dispatch("doc.outline", json!({"path": fixture("nope.md")})).unwrap_err();
    assert_eq!(error.kind(), "doc.not_found");
    let error = dispatch("doc.outline", json!({"path": fixture("markdown")})).unwrap_err();
    assert_eq!(error.kind(), "doc.unreadable");
}

// Parsing on command: kind detection, doc.blocks, empty files.

fn temp_file(name: &str, bytes: &[u8]) -> (tempfile::TempDir, std::path::PathBuf) {
    let temp = tempfile::Builder::new()
        .prefix("pathlamp-parse-")
        .tempdir()
        .unwrap();
    let dir = temp.path().to_owned();
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    (temp, path)
}

fn parse_kind(path: &str) -> Value {
    dispatch("doc.parse", json!({ "path": path })).unwrap()["document"]["kind"].clone()
}

#[test]
fn parse_of_a_markdown_file_gives_kind_markdown_and_blocks() {
    let result = dispatch("doc.parse", json!({"path": fixture("markdown/prompt.md")})).unwrap();
    assert_eq!(result["document"]["kind"], "markdown");
    assert!(!result["document"]["blocks"].as_array().unwrap().is_empty());
}

#[test]
fn blocks_equal_the_blocks_of_parse() {
    for name in ["markdown/blocks.md", "markdown/gfm.md", "text/cjk.txt"] {
        let path = fixture(name);
        let parsed = dispatch("doc.parse", json!({ "path": path })).unwrap();
        let blocks = dispatch("doc.blocks", json!({ "path": path })).unwrap();
        assert_eq!(blocks["blocks"], parsed["document"]["blocks"], "{name}");
    }
}

#[test]
fn blocks_of_a_missing_file_is_1001_and_without_a_path_needs_a_current_document() {
    let error = dispatch("doc.blocks", json!({"path": fixture("nope.md")})).unwrap_err();
    assert_eq!(error.code(), code::NOT_FOUND);
    let error = dispatch("doc.blocks", json!({})).unwrap_err();
    assert_eq!(error.code(), code::NOT_FOUND);
}

#[test]
fn md_and_markdown_extensions_are_markdown_in_any_case() {
    for name in [
        "a.md",
        "a.markdown",
        "A.MD",
        "a.Markdown",
        "a.mdown",
        "a.mkd",
        "a.mkdn",
    ] {
        let (_dir, path) = temp_file(name, b"# Title\n\ntext\n");
        assert_eq!(parse_kind(path.to_str().unwrap()), "markdown", "{name}");
    }
}

#[test]
fn other_extensions_are_text_even_with_markdown_looking_content() {
    let (_dir, path) = temp_file("a.txt", b"# Title\n");
    assert_eq!(parse_kind(path.to_str().unwrap()), "text");
}

#[test]
fn extensionless_files_are_sniffed() {
    let cases: [(&[u8], &str); 6] = [
        (b"---\ntitle: x\n---\nbody\n", "markdown"),
        (b"\n\n## Heading\ntext\n", "markdown"),
        (b"###### six\n", "markdown"),
        (b"plain words\n# later heading\n", "text"),
        (b"#!/bin/sh\necho\n", "source"),
        (b"####### seven\n", "text"),
    ];
    for (bytes, expected) in cases {
        let (_dir, path) = temp_file("NOTES", bytes);
        assert_eq!(parse_kind(path.to_str().unwrap()), expected, "{bytes:?}");
    }
}

/// Release 2, front-matter-after-bom.
#[test]
fn an_extensionless_file_is_sniffed_after_a_byte_order_mark() {
    let cases = [
        ("\u{feff}---\r\ntitle: x\r\n---\r\nbody\r\n", "markdown"),
        ("\u{feff}# Heading\ntext\n", "markdown"),
        ("\u{feff}\n## Heading\n", "markdown"),
        ("\u{feff}#!/bin/sh\necho\n", "source"),
        ("\u{feff}plain words\n", "text"),
        // Only one is a mark.
        ("\u{feff}\u{feff}# Heading\n", "text"),
    ];
    for (text, expected) in cases {
        let (_dir, path) = temp_file("NOTES", text.as_bytes());
        let mut session = Session::new();
        let path = path.to_str().unwrap();
        session.dispatch("doc.open", json!({"path": path})).unwrap();
        let info = session.dispatch("doc.info", json!({})).unwrap();
        assert_eq!(info["kind"], expected, "{text:?}");
    }
}

#[test]
fn an_empty_markdown_file_has_zero_blocks_and_no_error() {
    let (_dir, path) = temp_file("empty.md", b"");
    let result = dispatch("doc.parse", json!({"path": path.to_str().unwrap()})).unwrap();
    assert_eq!(result["document"]["kind"], "markdown");
    assert_eq!(result["document"]["blocks"], json!([]));
}

#[test]
fn an_empty_text_file_has_one_empty_line_block_like_the_store() {
    let (_dir, path) = temp_file("empty.txt", b"");
    let result = dispatch("doc.parse", json!({"path": path.to_str().unwrap()})).unwrap();
    assert_eq!(result["document"]["kind"], "text");
    assert_eq!(result["document"]["blocks"].as_array().unwrap().len(), 1);
}

proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(1000))]

    #[test]
    fn parse_of_arbitrary_bytes_as_markdown_never_panics(
        bytes in proptest::collection::vec(proptest::prelude::any::<u8>(), 0..512)
    ) {
        let (_dir, path) = temp_file("fuzz.md", &bytes);
        let result = dispatch("doc.parse", json!({"path": path.to_str().unwrap()}));
        let result = result.unwrap();
        proptest::prop_assert_eq!(&result["document"]["kind"], "markdown");
    }
}

#[test]
fn events_commands_without_a_socket_are_1004() {
    for (method, params) in [
        ("events.subscribe", json!({"patterns": ["doc.*"]})),
        ("events.unsubscribe", json!({})),
    ] {
        let error = dispatch(method, params).unwrap_err();
        assert_eq!(error.code(), code::UNAVAILABLE, "{method}");
        assert_eq!(error.kind(), "events.no_connection", "{method}");
    }
}

#[test]
fn events_subscribe_requires_patterns() {
    let error = dispatch("events.subscribe", json!({})).unwrap_err();
    assert_eq!(error.code(), code::INVALID_PARAMS);
}

#[test]
fn session_list_without_a_socket_is_1004() {
    let error = dispatch("session.list", json!({})).unwrap_err();
    assert_eq!(error.code(), code::UNAVAILABLE);
    assert_eq!(error.kind(), "session.no_socket");
}

fn parse_document(name: &str, bytes: &[u8]) -> Value {
    let (_dir, path) = temp_file(name, bytes);
    let result = dispatch("doc.parse", json!({"path": path.to_str().unwrap()}));
    result.unwrap()["document"].clone()
}

#[test]
fn parse_of_a_source_file_gives_kind_source_with_its_language_and_line_blocks() {
    let document = parse_document("main.rs", b"fn main() {\n    run();\n}\n");
    assert_eq!(document["kind"], "source");
    assert_eq!(document["language"], "rust");
    let blocks = document["blocks"].as_array().unwrap();
    assert_eq!(blocks.len(), 3);
    assert_eq!(blocks[1]["kind"], "line");
    assert_eq!(blocks[1]["spans"][0]["kind"], "token");
    assert_eq!(blocks[1]["spans"][0]["text"], "    run();");
    assert!(blocks[1]["spans"][0].get("class").is_none());
}

#[test]
fn parse_detects_python_by_extension_dockerfile_by_name_and_a_script_by_shebang() {
    assert_eq!(parse_document("a.py", b"x = 1\n")["language"], "python");
    assert_eq!(
        parse_document("Dockerfile", b"FROM scratch\n")["language"],
        "dockerfile"
    );
    let script = parse_document("run", b"#!/usr/bin/env bash\necho\n");
    assert_eq!(script["kind"], "source");
    assert_eq!(script["language"], "shell");
}

#[test]
fn parse_of_an_unknown_extension_is_a_source_document_without_a_language_field() {
    let document = parse_document("data.frobnicate", b"one\ntwo\n");
    assert_eq!(document["kind"], "source");
    assert!(document.get("language").is_none(), "{document}");
    assert_eq!(document["blocks"].as_array().unwrap().len(), 2);
    assert_eq!(document["blocks"][0]["spans"][0]["text"], "one");
}

#[test]
fn parse_keeps_prose_and_extensionless_plain_files_as_text_and_markdown_as_markdown() {
    assert_eq!(parse_document("notes.txt", b"hello\n")["kind"], "text");
    assert_eq!(parse_document("build.log", b"hello\n")["kind"], "text");
    assert_eq!(parse_document("NOTES", b"hello\n")["kind"], "text");
    assert_eq!(parse_document("a.md", b"# T\n")["kind"], "markdown");
    assert!(
        parse_document("notes.txt", b"hello\n")
            .get("language")
            .is_none()
    );
}

#[test]
fn a_source_file_opens_and_its_blocks_and_text_are_those_of_a_text_file() {
    let (_dir, path) = temp_file("a.py", b"a = 1\nb = 2\n");
    let path = path.to_str().unwrap();
    let mut session = Session::new();
    session.dispatch("doc.open", json!({"path": path})).unwrap();
    let info = session.dispatch("doc.info", json!({})).unwrap();
    assert_eq!(info["kind"], "source");
    assert_eq!(info["blocks"], 2);
    let blocks = session.dispatch("doc.blocks", json!({})).unwrap();
    assert_eq!(blocks["blocks"].as_array().unwrap().len(), 2);
    let text = session.dispatch("doc.text", json!({})).unwrap();
    assert_eq!(text["text"], "a = 1\nb = 2\n");
    let links = session.dispatch("doc.links", json!({})).unwrap();
    assert_eq!(links["links"], json!([]));
}
