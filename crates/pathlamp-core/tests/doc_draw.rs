//! `doc.draw` through `Session::dispatch` (markdown 6, mermaid-diagrams):
//! a job whose result is the rows of a diagram, or the reason why there
//! are none.

use pathlamp_core::Session;
use pathlamp_core::command::code;
use pathlamp_core::jobs::handle_job;
use pathlamp_text::{WidthOptions, width_of};
use proptest::prelude::*;
use serde_json::{Value, json};

const FLOWCHART: &str = "\
flowchart TD
    subgraph garden [Garden]
        a[Alpha] -->|then| b[Beta]
    end
    b --> c[Gamma]
";

const SEQUENCE: &str = "\
sequenceDiagram
    participant r as Reader
    participant v as Viewer
    r->>v: open
    v-->>r: page
";

const CLASS: &str = "\
classDiagram
    class Shape {
        +int sides
        +area() int
    }
    Shape <|-- Square : extends
";

const STATE: &str = "\
stateDiagram-v2
    [*] --> Idle
    Idle --> Busy : begin
    Busy --> Idle : finish
";

const ER: &str = "\
erDiagram
    AUTHOR ||--o{ BOOK : writes
    AUTHOR {
        int number PK
        string name
    }
";

const GANTT: &str = "\
gantt
    title Garden
    dateFormat YYYY-MM-DD
    section Spring
    Dig   :done, g1, 2026-03-02, 4d
    Sow   :active, g2, after g1, 6d
";

const DIAGRAMS: [&str; 6] = [FLOWCHART, SEQUENCE, CLASS, STATE, ER, GANTT];

/// Three participants whose names cannot be told in a narrow view.
const WIDE: &str = "\
sequenceDiagram
    participant a as Reader of documents
    participant b as Viewer of documents
    participant c as Keeper of documents
    a->>b: open
    b->>c: read
";

fn file(text: &str) -> (tempfile::TempDir, String) {
    let temp = tempfile::Builder::new()
        .prefix("pathlamp-doc-draw-")
        .tempdir()
        .unwrap();
    let path = temp.path().join("notes.md");
    std::fs::write(&path, text).unwrap();
    let path = path.to_string_lossy().into_owned();
    (temp, path)
}

fn fenced(source: &str) -> String {
    format!("```mermaid\n{source}```\n")
}

/// A session with `text` open as the current document.
fn opened(text: &str) -> (Session, tempfile::TempDir) {
    let (temp, path) = file(text);
    let mut session = Session::new();
    session.dispatch("doc.open", json!({"path": path})).unwrap();
    (session, temp)
}

/// The result of the job `doc.draw` starts.
fn draw(session: &mut Session, params: Value) -> Value {
    let handle = session
        .dispatch("doc.draw", params.clone())
        .unwrap_or_else(|e| panic!("doc.draw {params}: {e:?}"));
    assert_eq!(handle["state"], "running", "{handle}");
    let job = handle_job(&handle).expect("a job's handle").to_owned();
    session.wait_job(&job, None).unwrap()
}

/// The rows of a result as text.
fn rows(result: &Value) -> Vec<String> {
    result["rows"]
        .as_array()
        .unwrap_or_else(|| panic!("no rows: {result}"))
        .iter()
        .map(|row| {
            row.as_array()
                .unwrap()
                .iter()
                .map(|run| run["text"].as_str().unwrap())
                .collect()
        })
        .collect()
}

fn cells(text: &str) -> usize {
    width_of(text, WidthOptions::default())
}

#[test]
fn a_flowchart_is_rows_of_runs_with_their_roles() {
    let (mut session, _dir) = opened("```mermaid\nflowchart TD\n    a[Alpha] --> b[Beta]\n```\n");
    let result = draw(&mut session, json!({"block": "b1"}));
    assert_eq!(result["block"], "b1");
    assert_eq!(result["width"], 9);
    assert_eq!(result.get("reason"), None, "{result}");
    let shown = rows(&result);
    let shown: Vec<&str> = shown.iter().map(|row| row.trim_end()).collect();
    assert_eq!(
        shown,
        [
            "┌───────┐",
            "│ Alpha │",
            "└───┬───┘",
            "    │",
            "    │",
            "    ▼",
            " ┌──────┐",
            " │ Beta │",
            " └──────┘",
        ]
    );
    assert_eq!(
        result["rows"][0],
        json!([{"text": "┌───────┐", "role": "node"}])
    );
    assert_eq!(
        result["rows"][1],
        json!([
            {"text": "│", "role": "node"},
            {"text": " ", "role": "blank"},
            {"text": "Alpha", "role": "label"},
            {"text": " ", "role": "blank"},
            {"text": "│", "role": "node"},
        ])
    );
    assert_eq!(result["rows"][5][1], json!({"text": "▼", "role": "edge"}));
}

/// The width is what the widest row takes, no more than was asked for.
/// Without `width` it is 80, and the glyphs are Unicode.
#[test]
fn every_type_is_drawn_no_wider_than_asked_for() {
    for source in DIAGRAMS {
        let (mut session, _dir) = opened(&fenced(source));
        for width in [40, 80] {
            let result = draw(&mut session, json!({"block": "b1", "width": width}));
            let widest = rows(&result).iter().map(|row| cells(row)).max();
            assert_eq!(result["width"].as_u64(), widest.map(|w| w as u64));
            assert!(widest <= Some(width), "{widest:?} in {width}: {source}");
            if width == 80 {
                let params = json!({"block": "b1"});
                assert_eq!(draw(&mut session, params), result, "the defaults");
                let params = json!({"block": "b1", "glyphs": "unicode"});
                assert_eq!(draw(&mut session, params), result, "the defaults");
            }
        }
    }
}

#[test]
fn with_ascii_glyphs_only_a_label_has_other_characters() {
    for source in DIAGRAMS {
        let source = source.replace("Alpha", "Kök").replace("Reader", "Läsare");
        let (mut session, _dir) = opened(&fenced(&source));
        let result = draw(&mut session, json!({"block": "b1", "glyphs": "ascii"}));
        for run in result["rows"]
            .as_array()
            .unwrap_or_else(|| panic!("no rows: {result}"))
            .iter()
            .flat_map(|row| row.as_array().unwrap())
        {
            let text = run["text"].as_str().unwrap();
            assert!(run["role"] == "label" || text.is_ascii(), "{run}: {source}");
        }
        let all = rows(&result).concat();
        assert_eq!(all.contains("Kök"), source.contains("Kök"));
    }
}

/// A block in a list or a quote is drawn without what those put before
/// its lines, and `path` names a file that need not be open.
#[test]
fn a_block_in_a_quote_in_another_file_is_drawn() {
    let (_dir, path) =
        file("text\n\n> - ```mermaid\n>   flowchart TD\n>       a[Alpha]\n>   ```\n");
    let mut session = Session::new();
    let blocks = session
        .dispatch("doc.blocks", json!({"path": path}))
        .unwrap();
    let block = &blocks["blocks"][1]["children"][0]["children"][0]["children"][0];
    assert_eq!(block["lang"], "mermaid", "{blocks}");
    let result = draw(&mut session, json!({"path": path, "block": block["id"]}));
    let shown = rows(&result);
    assert_eq!(shown.len(), 3, "{shown:#?}");
    assert_eq!(shown[1], "│ Alpha │");
}

#[test]
fn a_diagram_that_is_not_drawn_has_its_reason_and_no_rows() {
    let many: String = (0..300).map(|n| format!("    n{n}[Node]\n")).collect();
    for (source, reason) in [
        ("pie title Pets\n  \"Dogs\" : 3\n".to_owned(), "unsupported"),
        (
            "mindmap\n  root((Home))\n    Kitchen\n".to_owned(),
            "unsupported",
        ),
        (
            "flowchart LR\n  a[Open --> b]]\n  ((c\n".to_owned(),
            "invalid",
        ),
        (String::new(), "invalid"),
        (format!("flowchart TD\n{many}"), "too_large"),
    ] {
        let (mut session, _dir) = opened(&fenced(&source));
        let result = draw(&mut session, json!({"block": "b1"}));
        assert_eq!(result, json!({"block": "b1", "reason": reason}), "{source}");
    }
}

#[test]
fn too_narrow_says_a_width_that_is_enough() {
    let (mut session, _dir) = opened(&fenced(WIDE));
    let result = draw(&mut session, json!({"block": "b1", "width": 20}));
    assert_eq!(result["reason"], "too_narrow", "{result}");
    assert_eq!(result.get("rows"), None, "{result}");
    let needs = result["needs"].as_u64().expect("a width");
    assert!(needs > 20, "{needs}");
    let result = draw(&mut session, json!({"block": "b1", "width": needs}));
    assert!(rows(&result).iter().all(|row| cells(row) as u64 <= needs));
}

/// Said at once, before any job: 1001 for no such block, 1002 for one
/// that is no diagram.
#[test]
fn a_block_that_is_no_diagram_is_an_error() {
    let text = "a paragraph\n\n```rust\nflowchart TD\n```\n\n```\nflowchart TD\n```\n";
    let (mut session, _dir) = opened(text);
    for block in ["b1", "b2", "b3"] {
        let error = session
            .dispatch("doc.draw", json!({"block": block}))
            .unwrap_err();
        assert_eq!(error.code(), 1002, "{block}: {error:?}");
        assert_eq!(error.kind(), "doc.not_a_diagram", "{block}");
    }
    for block in ["b4", "b1.1", ""] {
        let error = session
            .dispatch("doc.draw", json!({"block": block}))
            .unwrap_err();
        assert_eq!(error.code(), 1001, "{block}: {error:?}");
        assert_eq!(error.kind(), "doc.block_not_found", "{block}");
    }
    let error = session.dispatch("doc.draw", json!({})).unwrap_err();
    assert_eq!(error.code(), code::INVALID_PARAMS, "{error:?}");
    let jobs = session.dispatch("job.list", json!({})).unwrap();
    assert_eq!(jobs["jobs"], json!([]));
}

/// The kinds a source may start with, a real one more often than not,
/// so that what follows is read as a diagram.
fn source() -> impl Strategy<Value = String> {
    let start = prop::sample::select(vec![
        "",
        "flowchart LR\n",
        "sequenceDiagram\n",
        "classDiagram\n",
        "stateDiagram-v2\n",
        "erDiagram\n",
        "gantt\n",
        "pie\n",
    ]);
    let piece = prop_oneof![
        prop::sample::select(vec![
            " ",
            "\n",
            "-->",
            "->>",
            "[",
            "]",
            "((",
            "))",
            "|",
            ":",
            "subgraph ",
            "end\n",
            "a",
            "b",
            "\"",
            "%%",
            "loop",
            "\u{1b}[31m",
            "\u{202e}",
            "\u{9b}",
            "日本",
            "o\u{308}",
        ])
        .prop_map(str::to_owned),
        any::<String>(),
    ];
    (start, prop::collection::vec(piece, 0..12)).prop_map(|(start, pieces)| {
        // A fence of the source's own would end the block.
        format!("{start}{}", pieces.concat()).replace(['`', '~', '\0'], "")
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(192))]

    /// Whatever the text, the job ends with rows that are no wider than
    /// asked for and hold nothing a terminal acts on, or with a reason.
    #[test]
    fn any_text_gives_rows_or_a_reason(
        source in source(),
        width in 0usize..100,
        ascii in any::<bool>(),
    ) {
        let (mut session, _dir) = opened(&fenced(&format!("{source}\n")));
        let glyphs = if ascii { "ascii" } else { "unicode" };
        let result = draw(
            &mut session,
            json!({"block": "b1", "width": width, "glyphs": glyphs}),
        );
        prop_assert_eq!(&result["block"], "b1");
        if result.get("reason").is_some() {
            prop_assert!(result.get("rows").is_none(), "{}", result);
            let narrow = result["reason"] == "too_narrow";
            prop_assert_eq!(result.get("needs").is_some(), narrow, "{}", result);
        } else {
            for row in rows(&result) {
                prop_assert!(cells(&row) <= width, "{:?}", row);
                prop_assert!(!row.chars().any(pathlamp_text::is_unsafe), "{:?}", row);
            }
        }
    }
}
