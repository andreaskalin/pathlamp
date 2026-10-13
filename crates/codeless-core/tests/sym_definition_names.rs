//! `sym.definition`: which name a position gives, what a session with
//! no document does with the answer, and that a name from a
//! hand-written cache is nowhere as it was written.

mod sym_support;

use std::fs;

use codeless_core::Session;
use serde_json::{Value, json};

use sym_support::{Scratch, call, index_root, project, write};

/// A session over `scratch`'s cache with no document open, after
/// another session indexed the project.
fn without_a_document(scratch: &Scratch) -> Session {
    let root = project(scratch);
    write(&root, "lib/unique.rs", "// one\n\nfn unique_fn() {}\n");
    write(&root, "src/wide.rs", "fn größe() {}\n");
    index_root(&mut scratch.session(), &root);
    let mut session = Session::new();
    session.set_cache_dir(Some(scratch.cache()));
    session
}

/// The name `sym.definition` looked up for `params`, found or not.
fn name(session: &mut Session, params: Value) -> String {
    match session.dispatch("sym.definition", params) {
        Ok(result) => result["name"].as_str().unwrap().to_owned(),
        Err(error) => {
            assert_eq!(error.kind(), "sym.not_found", "{error:?}");
            error.data("name").unwrap().as_str().unwrap().to_owned()
        }
    }
}

fn kind(session: &mut Session, params: Value) -> (i32, String) {
    let error = session.dispatch("sym.definition", params).unwrap_err();
    (error.code(), error.kind().to_owned())
}

fn open_documents(session: &mut Session) -> usize {
    call(session, "doc.list", json!({}))["documents"]
        .as_array()
        .unwrap()
        .len()
}

#[test]
fn with_no_document_open_several_candidates_are_the_answer_and_nothing_is_opened() {
    let scratch = Scratch::new("def-none-open");
    let mut session = without_a_document(&scratch);
    let main = scratch.path("src/main.rs");
    let result = call(
        &mut session,
        "sym.definition",
        json!({"path": main, "line": 10, "col": 6}),
    );
    assert_eq!(result["name"], "dispatch");
    assert_eq!(result["followed"], false);
    assert_eq!(result["complete"], true);
    assert_eq!(result["candidates"][0]["location"]["path"], main);
    assert_eq!(result["candidates"].as_array().unwrap().len(), 2);
    assert_eq!(open_documents(&mut session), 0);
}

#[test]
fn with_no_document_open_one_candidate_is_not_followed() {
    let scratch = Scratch::new("def-none-open-one");
    let mut session = without_a_document(&scratch);
    let result = call(
        &mut session,
        "sym.definition",
        json!({"name": "unique_fn", "path": scratch.path("src/main.rs")}),
    );
    assert_eq!(result["followed"], false);
    assert_eq!(result["candidates"].as_array().unwrap().len(), 1);
    assert_eq!(open_documents(&mut session), 0);
}

#[test]
fn with_neither_a_name_nor_a_path_nor_a_document_it_is_1001() {
    let scratch = Scratch::new("def-nothing");
    let mut session = without_a_document(&scratch);
    assert_eq!(
        kind(&mut session, json!({})),
        (1001, "doc.no_current".to_owned())
    );
}

#[test]
fn the_identifier_ends_with_its_last_character() {
    let scratch = Scratch::new("def-ends");
    let mut session = without_a_document(&scratch);
    let main = scratch.path("src/main.rs");
    // Line 10 is `    dispatch("open");`.
    for col in [5, 12] {
        assert_eq!(
            name(&mut session, json!({"path": main, "line": 10, "col": col})),
            "dispatch"
        );
    }
    for col in [4, 13] {
        assert_eq!(
            kind(&mut session, json!({"path": main, "line": 10, "col": col})),
            (1002, "sym.no_identifier".to_owned())
        );
    }
}

#[test]
fn an_identifier_may_have_letters_of_several_bytes() {
    let scratch = Scratch::new("def-wide");
    let mut session = without_a_document(&scratch);
    let wide = scratch.path("src/wide.rs");
    for col in [4, 6, 8] {
        assert_eq!(
            name(&mut session, json!({"path": wide, "line": 1, "col": col})),
            "größe"
        );
    }
}

#[test]
fn a_path_without_a_line_is_the_start_of_the_file_and_the_end_of_a_file_has_no_identifier() {
    let scratch = Scratch::new("def-start");
    let mut session = without_a_document(&scratch);
    let main = scratch.path("src/main.rs");
    assert_eq!(name(&mut session, json!({"path": main})), "fn");
    assert_eq!(
        kind(&mut session, json!({"path": main, "line": 12})),
        (1002, "sym.no_identifier".to_owned())
    );
}

#[test]
fn a_position_the_file_does_not_have_is_invalid_parameters() {
    let scratch = Scratch::new("def-beyond");
    let mut session = without_a_document(&scratch);
    let main = scratch.path("src/main.rs");
    assert_eq!(
        kind(&mut session, json!({"path": main, "line": 99})),
        (-32602, "nav.invalid_position".to_owned())
    );
    assert_eq!(
        kind(
            &mut session,
            json!({"path": scratch.path("src/none.rs"), "line": 1})
        ),
        (1001, "doc.not_found".to_owned())
    );
}

const HOSTILE: &str = "evil\u{1b}[31m\u{202e}name";

/// No control or bidi character in any string of `value`, but the line
/// feeds between the lines of a text.
fn assert_clean(what: &str, value: &Value) {
    match value {
        Value::String(text) => {
            for c in text.chars().filter(|c| *c != '\n') {
                assert!(
                    !c.is_control()
                        && !matches!(c, '\u{200e}' | '\u{200f}' | '\u{061c}')
                        && !('\u{202a}'..='\u{202e}').contains(&c)
                        && !('\u{2066}'..='\u{2069}').contains(&c),
                    "{what}: U+{:04X} in {text:?}",
                    u32::from(c)
                );
            }
        }
        Value::Array(items) => items.iter().for_each(|v| assert_clean(what, v)),
        Value::Object(map) => map.values().for_each(|v| assert_clean(what, v)),
        _ => {}
    }
}

#[test]
fn a_name_with_an_escape_and_a_bidi_control_is_listed_under_a_name_without_them() {
    let scratch = Scratch::new("def-hostile-listed");
    let root = project(&scratch);
    index_root(&mut scratch.session(), &root);
    let file = scratch.cache_files_in(&scratch.cache()).remove(0);
    let mut cache = scratch.cached();
    for (name, at) in [("src/main.rs", (3, 1, 4)), ("tools/run.py", (4, 1, 5))] {
        cache["files"][scratch.path(name)]["symbols"]
            .as_array_mut()
            .unwrap()
            .push(json!({
                "name": HOSTILE, "kind": "function", "role": "definition",
                "pos": {"offset": at.0, "line": at.1, "col": at.2}, "level": 1,
            }));
    }
    fs::write(&file, serde_json::to_vec(&cache).unwrap()).unwrap();

    let mut session = scratch.session();
    let result = call(&mut session, "sym.definition", json!({"name": HOSTILE}));
    assert_clean("result", &result);
    assert_eq!(result["candidates"].as_array().unwrap().len(), 2);
    assert_eq!(result["name"], result["candidates"][0]["name"]);
    let info = call(&mut session, "doc.info", json!({}));
    assert_eq!(
        info["path"],
        format!(
            "results:sym.definition:{}",
            result["name"].as_str().unwrap()
        )
    );
    for method in ["doc.info", "doc.text", "session.info", "nav.history"] {
        assert_clean(method, &call(&mut session, method, json!({})));
    }

    let error = session
        .dispatch("sym.definition", json!({"name": format!("{HOSTILE}2")}))
        .unwrap_err();
    assert_eq!(error.kind(), "sym.not_found");
    assert_clean("message", &json!(error.message()));
    assert_clean("data", error.data("name").unwrap());
}

#[test]
fn a_name_not_found_says_whether_the_project_was_indexed() {
    let scratch = Scratch::new("def-message");
    let root = project(&scratch);
    let mut session = scratch.session();
    let before = session
        .dispatch("sym.definition", json!({"name": "zzz"}))
        .unwrap_err();
    assert_eq!(
        before.message(),
        "no definition of `zzz` in the open documents, and the project is not indexed yet"
    );
    index_root(&mut session, &root);
    let after = session
        .dispatch("sym.definition", json!({"name": "zzz"}))
        .unwrap_err();
    assert_eq!(after.message(), "no definition of `zzz`");
}
