//! `sym.outline` and the highlighting job's symbols beyond the outline
//! of a source file: documents that are no source code, the errors, and
//! what the job's own result carries.

use codeless_core::Session;
use serde_json::{Value, json};

fn fixture(name: &str) -> String {
    let path = format!("{}/../../fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::canonicalize(path)
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

fn write(name: &str, content: &str) -> (tempfile::TempDir, String) {
    let temp = tempfile::Builder::new()
        .prefix("codeless-sym-outline-")
        .tempdir()
        .unwrap();
    let path = temp.path().join(name);
    std::fs::write(&path, content).unwrap();
    let path = std::fs::canonicalize(path)
        .unwrap()
        .to_string_lossy()
        .into_owned();
    (temp, path)
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn no_symbols() -> Value {
    json!({"symbols": [], "source": "none", "complete": true})
}

#[test]
fn a_markdown_document_has_no_symbols_open_or_not_and_its_highlighting_upgrades_nothing() {
    let path = fixture("markdown/blocks.md");
    let mut session = Session::new();
    assert_eq!(
        call(&mut session, "sym.outline", json!({ "path": path })),
        no_symbols()
    );
    let events = session.registry().bus().subscribe("sym.upgraded");
    call(&mut session, "doc.open", json!({ "path": path }));
    assert_eq!(call(&mut session, "sym.outline", json!({})), no_symbols());
    let handle = session.highlight(None, None).unwrap();
    let result = session.wait_job(&handle.job, None).unwrap();
    assert!(result["lines"].as_u64().unwrap() > 0, "it has code blocks");
    assert_eq!(result["symbols"], 0);
    assert_eq!(call(&mut session, "sym.outline", json!({})), no_symbols());
    assert_eq!(events.try_iter().count(), 0);
}

#[test]
fn a_directory_document_has_no_symbols() {
    let mut session = Session::new();
    call(
        &mut session,
        "doc.open",
        json!({ "path": fixture("markdown") }),
    );
    assert_eq!(call(&mut session, "sym.outline", json!({})), no_symbols());
}

#[test]
fn sym_outline_without_a_path_needs_a_current_document() {
    let error = Session::new()
        .dispatch("sym.outline", json!({}))
        .unwrap_err();
    assert_eq!(error.kind(), "doc.no_current");
}

#[test]
fn sym_outline_of_a_missing_file_is_1001_and_of_a_directory_1003() {
    let mut session = Session::new();
    let error = session
        .dispatch("sym.outline", json!({"path": fixture("code") + "/nope.rs"}))
        .unwrap_err();
    assert_eq!(error.kind(), "doc.not_found");
    let error = session
        .dispatch("sym.outline", json!({"path": fixture("code")}))
        .unwrap_err();
    assert_eq!(error.kind(), "doc.unreadable");
}

#[test]
fn a_cold_outline_keeps_the_path_as_it_was_given() {
    let (_dir, path) = write("as-given.rs", "fn main() {}\n");
    let dir = std::path::Path::new(&path).parent().unwrap();
    let given = format!("{}/./as-given.rs", dir.display());
    let result = Session::new()
        .dispatch("sym.outline", json!({ "path": given }))
        .unwrap();
    assert_eq!(result["symbols"][0]["location"]["path"], given);
}

/// The Rust fixture written out end to end until it has 1200 lines,
/// three chunks of the job: its path and how many times it repeats.
fn many(name: &str) -> (tempfile::TempDir, String, usize) {
    let text = std::fs::read_to_string(fixture("code/symbols.rs")).unwrap();
    let times = 1200usize.div_ceil(text.lines().count());
    let (dir, path) = write(name, &text.repeat(times));
    (dir, path, times)
}

/// The job's result says how many symbols were extracted, definitions
/// and references together, and lists none of them: the session has
/// them, in source order whatever chunk was highlighted first.
#[test]
#[cfg_attr(
    feature = "tree-sitter",
    ignore = "the scope tier's results for Rust, which tree-sitter reads with its grammar"
)]
fn the_jobs_result_counts_the_symbols_and_the_stored_ones_are_in_source_order() {
    let (_dir, path, times) = many("many.rs");
    let mut session = Session::new();
    call(&mut session, "doc.open", json!({ "path": path }));
    let handle = session.highlight(None, Some(1100..1150)).unwrap();
    let result = session.wait_job(&handle.job, None).unwrap();
    assert_eq!(result["symbols"], (12 + 6) * times);
    let outline = call(&mut session, "sym.outline", json!({}));
    let outline = outline["symbols"].as_array().unwrap();
    assert_eq!(outline.len(), 12 * times);
    let offsets: Vec<u64> = outline
        .iter()
        .map(|s| s["location"]["pos"]["offset"].as_u64().unwrap())
        .collect();
    assert!(offsets.is_sorted(), "source order");
    assert!(outline.iter().all(|s| s["location"]["path"] == path));
    assert!(
        outline.iter().all(|s| s.get("role").is_none()),
        "an entry of the outline is a definition and says no role"
    );
}

/// The finished events go to every subscriber and `job.status` copies
/// the result, on the main thread: a file's symbols are not in them.
#[test]
#[cfg_attr(
    feature = "tree-sitter",
    ignore = "the scope tier's results for Rust, which tree-sitter reads with its grammar"
)]
fn the_finished_events_of_a_file_with_many_definitions_hold_no_symbol_list() {
    let (_dir, path, times) = many("finished.rs");
    let mut session = Session::new();
    let events = session.registry().bus().subscribe("*.finished");
    call(&mut session, "doc.open", json!({ "path": path }));
    let handle = session.highlight(None, None).unwrap();
    session.wait_job(&handle.job, None).unwrap();
    let finished: Vec<_> = events.try_iter().collect();
    let names: Vec<&str> = finished.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["job.finished", "doc.finished"]);
    for event in &finished {
        assert_eq!(
            event.data["result"]["symbols"],
            18 * times,
            "{}",
            event.name
        );
        assert!(
            event.data.to_string().len() < 1000,
            "{} is small: {}",
            event.name,
            event.data
        );
    }
    let status = call(&mut session, "job.status", json!({"job": handle.job}));
    assert_eq!(status["result"]["symbols"], 18 * times);
}

/// The fixtures of `scope-symbols`, by file name.
const FIXTURES: [&str; 12] = [
    "symbols.rs",
    "symbols.py",
    "symbols.ts",
    "symbols.js",
    "symbols.go",
    "symbols.c",
    "symbols.cpp",
    "symbols.java",
    "symbols.sh",
    "symbols.toml",
    "symbols.jl",
    "symbols.cs",
];

/// The definitions of an outline as `kind name level`.
fn outlined(outline: &Value) -> Vec<String> {
    outline["symbols"]
        .as_array()
        .unwrap_or_else(|| panic!("{outline}"))
        .iter()
        .map(|s| {
            format!(
                "{} {} {}",
                s["kind"].as_str().unwrap(),
                s["name"].as_str().unwrap(),
                s["level"]
            )
        })
        .collect()
}

#[cfg(not(feature = "tree-sitter"))]
#[test]
fn without_tree_sitter_every_fixture_is_read_by_the_scopes() {
    let mut session = Session::new();
    for file in FIXTURES {
        let path = fixture(&format!("code/{file}"));
        let outline = call(&mut session, "sym.outline", json!({ "path": path }));
        assert_eq!(outline["source"], "scopes", "{file}");
        assert!(!outlined(&outline).is_empty(), "{file}");
        let symbols = outline["symbols"].as_array().unwrap();
        assert!(
            symbols
                .iter()
                .all(|s| s["level"] == 1 && s.get("extent").is_none()),
            "{file}"
        );
    }
}

#[cfg(feature = "tree-sitter")]
mod with_tree_sitter {
    use super::*;

    /// The `kind name …` lines a fixture's header lists under `title`,
    /// each indented by three spaces.
    fn listed(text: &str, title: &str) -> Vec<String> {
        text.lines()
            .map_while(|line| line.strip_prefix("//").or_else(|| line.strip_prefix('#')))
            .skip_while(|line| line.trim() != title)
            .skip(1)
            .map_while(|line| line.strip_prefix("   "))
            .map(str::to_owned)
            .collect()
    }

    fn outline_of(file: &str) -> Value {
        let path = fixture(&format!("code/{file}"));
        call(&mut Session::new(), "sym.outline", json!({ "path": path }))
    }

    #[test]
    fn the_ten_languages_are_read_by_tree_sitter_and_julia_and_csharp_by_the_scopes() {
        for file in FIXTURES {
            let expected = if matches!(file, "symbols.jl" | "symbols.cs") {
                "scopes"
            } else {
                "tree-sitter"
            };
            assert_eq!(outline_of(file)["source"], expected, "{file}");
        }
    }

    #[test]
    fn the_methods_of_a_python_class_are_one_level_inside_it_with_extents() {
        let path = fixture("code/nested.py");
        let text = std::fs::read_to_string(&path).unwrap();
        let mut session = Session::new();
        let outline = call(&mut session, "sym.outline", json!({ "path": path }));
        assert_eq!(outline["source"], "tree-sitter");
        assert_eq!(outline["complete"], true);
        assert_eq!(outlined(&outline), listed(&text, "Definitions:"));
        for symbol in outline["symbols"].as_array().unwrap() {
            let extent = &symbol["extent"];
            let (start, end) = (
                extent["start"]["offset"].as_u64().unwrap(),
                extent["end"]["offset"].as_u64().unwrap(),
            );
            let at = symbol["location"]["pos"]["offset"].as_u64().unwrap();
            assert!(start <= at && at < end, "{symbol}");
        }

        let headings = call(&mut session, "doc.outline", json!({ "path": path }));
        let headings = headings["headings"].as_array().unwrap();
        let symbols = outline["symbols"].as_array().unwrap();
        assert_eq!(headings.len(), symbols.len());
        for (heading, symbol) in headings.iter().zip(symbols) {
            assert_eq!(heading["text"], symbol["name"]);
            assert_eq!(heading["kind"], symbol["kind"]);
            assert_eq!(heading["level"], symbol["level"], "{heading}");
            assert_eq!(heading["location"], symbol["location"]);
        }
    }

    #[test]
    fn a_julia_file_is_read_by_the_scopes_as_without_the_feature() {
        let path = fixture("code/symbols.jl");
        let text = std::fs::read_to_string(&path).unwrap();
        let outline = outline_of("symbols.jl");
        assert_eq!(outline["source"], "scopes");
        let expected: Vec<String> = listed(&text, "Definitions:")
            .into_iter()
            .map(|line| format!("{line} 1"))
            .collect();
        assert_eq!(outlined(&outline), expected);
        assert!(
            outline["symbols"]
                .as_array()
                .unwrap()
                .iter()
                .all(|s| s.get("extent").is_none())
        );
    }

    #[test]
    fn the_cpp_fixture_has_the_definitions_its_header_lists_for_tree_sitter() {
        let path = fixture("code/symbols.cpp");
        let text = std::fs::read_to_string(&path).unwrap();
        let outline = outline_of("symbols.cpp");
        assert_eq!(outlined(&outline), listed(&text, "With tree-sitter:"));
    }

    #[test]
    fn the_typescript_fixture_has_the_definitions_its_header_lists() {
        let path = fixture("code/symbols.ts");
        let text = std::fs::read_to_string(&path).unwrap();
        let outline = outline_of("symbols.ts");
        let expected: Vec<String> = listed(&text, "Definitions:")
            .into_iter()
            .map(|line| format!("{line} 1"))
            .collect();
        assert_eq!(outlined(&outline), expected);
    }

    #[test]
    fn a_generic_class_is_one_class_and_its_type_references_are_no_definitions() {
        let path = fixture("code/generic.ts");
        let text = std::fs::read_to_string(&path).unwrap();
        let outline = outline_of("generic.ts");
        assert_eq!(
            outlined(&outline),
            ["class Store 1", "method put 2", "method size 2"]
        );
        assert_eq!(listed(&text, "Definitions:").len(), 3);
        assert_eq!(listed(&text, "References:").len(), 3);
    }

    #[test]
    fn rust_impl_blocks_are_labelled_and_hold_their_methods() {
        let outline = outline_of("impls.rs");
        assert_eq!(outline["source"], "tree-sitter");
        assert_eq!(
            outlined(&outline),
            [
                "class Point 1",
                "class impl Point 1",
                "method new 2",
                "method norm 2",
                "class impl Display for Point 1",
                "method fmt 2",
                "class Wrapper 1",
                "class impl<T: Clone> From<T> for Wrapper<T> 1",
                "method from 2",
            ]
        );
    }

    #[test]
    fn an_open_python_file_is_upgraded_once_and_the_store_has_its_nested_symbols() {
        let path = fixture("code/nested.py");
        let text = std::fs::read_to_string(&path).unwrap();
        let mut session = Session::new();
        let events = session.registry().bus().subscribe("sym.upgraded");
        call(&mut session, "doc.open", json!({ "path": path }));
        let pending = call(&mut session, "sym.outline", json!({}));
        assert_eq!(pending["source"], "tree-sitter");
        let handle = session.highlight(None, None).unwrap();
        let result = session.wait_job(&handle.job, None).unwrap();
        assert!(result["symbols"].as_u64().unwrap() >= 8, "{result}");
        let upgraded: Vec<_> = events.try_iter().collect();
        assert_eq!(upgraded.len(), 1, "{upgraded:?}");
        let carried = &upgraded[0].data["result"];
        assert_eq!(carried["source"], "tree-sitter");
        assert_eq!(outlined(carried), listed(&text, "Definitions:"));

        let stored = call(&mut session, "sym.outline", json!({}));
        assert_eq!(stored["complete"], true);
        assert_eq!(&stored, carried, "from the store");
        assert_eq!(
            stored,
            call(&mut Session::new(), "sym.outline", json!({ "path": path })),
            "as a file not open has it"
        );
    }
}
