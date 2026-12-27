//! The code in markdown shown as it is written has the colours of its
//! tokens, those of the rendered view, by the same job (markdown 6,
//! markdown-source-colours): after switches while the job runs, after a
//! reload in either view and when links are found, one job colours a
//! revision of the file and a switch starts none. The job is held at a gate
//! where the order matters.

mod source_colours_common;

use pathlamp_term::ColorDepth;
use pathlamp_tui::Size;
use serde_json::json;
use source_colours_common::gate::Gate;
use source_colours_common::*;

const TEXT: &str = "\
# Head

```rust
// a comment
fn main() { let s = \"text\"; }
```

> ```rust
> fn quoted() {}
> ```

end
";

const TOKENS: [(&str, &str); 4] = [
    ("// a comment", "token.comment"),
    ("let", "token.keyword"),
    ("\"text\"", "token.string"),
    ("quoted", "token.function"),
];

/// A viewer on `text` whose colouring jobs wait at the gate, which is
/// closed, and the first of them is there.
fn held(text: &str) -> (Viewer, Gate) {
    let gate = Gate::default();
    gate.close();
    let hook = gate.hook();
    let color = caps(ColorDepth::Rgb);
    let v = viewer_prepared(&[("doc.md", text)], color, TALL, |session| {
        session.hold_highlighting(hook);
    });
    gate.wait_arrived(1);
    (v, gate)
}

#[track_caller]
fn assert_classes(v: &mut Viewer, text: &str, pieces: &[(&str, &str)]) {
    // Off the code, whose rows are bold on the cursor's.
    v.ok("view.goto", json!({"target": "bottom"}));
    for &(needle, class) in pieces {
        let styles = v.styles_of(text, needle);
        let expected = look("dark", class);
        assert!(
            styles.iter().all(|style| *style == expected),
            "{needle:?} should be {class}: {styles:?}"
        );
    }
}

/// `text` is painted alike in both views, `v` ending in the one it is in,
/// with no other job.
#[track_caller]
fn assert_alike(v: &mut Viewer, text: &str) {
    let jobs = v.colourings();
    let mut rendered = viewer(text, TALL);
    rendered.settle();
    for v in [&mut *v, &mut rendered] {
        v.ok("view.goto", json!({"target": "bottom"}));
    }
    v.write_out();
    let (compared, different) = differences(&mut rendered, v);
    assert!(compared > 40, "{compared}");
    assert!(different.is_empty(), "{different:#?}");
    assert_eq!(v.colourings(), jobs, "a switch started a job");
}

#[test]
fn the_tokens_are_painted_in_both_views_by_one_job() {
    let mut v = viewer(TEXT, TALL);
    v.settle();
    for _ in 0..3 {
        v.write_out();
        assert_classes(&mut v, TEXT, &TOKENS);
        v.render();
        assert_classes(&mut v, TEXT, &TOKENS);
    }
    v.settle();
    assert_eq!(v.colourings(), 1);
    assert_alike(&mut v, TEXT);
}

#[test]
fn switches_while_the_job_runs_lose_nothing_and_start_no_other() {
    for ends_written in [true, false] {
        let (mut v, gate) = held(TEXT);
        let uncoloured = TOKENS.map(|(needle, _)| (needle, "code.block"));
        for _ in 0..2 {
            v.write_out();
            assert_classes(&mut v, TEXT, &uncoloured);
            v.render();
            assert_classes(&mut v, TEXT, &uncoloured);
        }
        if ends_written {
            v.write_out();
        }
        gate.open();
        v.settle();
        assert_classes(&mut v, TEXT, &TOKENS);
        v.ok("view.format", json!({}));
        assert_classes(&mut v, TEXT, &TOKENS);
        assert_eq!((v.colourings(), gate.arrived()), (1, 1));
        assert_alike(&mut v, TEXT);
    }
}

/// The text of a reload: the code is elsewhere, and other.
const AFTER: &str = "\
# Another head, which is longer

A paragraph *more*.

```rust
let first = 1; // later
fn main() { let s = \"other text\"; }
```

end
";

const TOKENS_AFTER: [(&str, &str); 4] = [
    ("// later", "token.comment"),
    ("fn", "token.keyword"),
    ("\"other text\"", "token.string"),
    ("*more*", "emphasis"),
];

#[test]
fn a_reload_in_the_source_view_colours_the_new_text() {
    let mut v = written(TEXT, TALL);
    v.settle();
    v.save(AFTER);
    v.ok("doc.reload", json!({}));
    v.settle();
    assert_eq!(v.colourings(), 2, "one for each text");
    assert_classes(&mut v, AFTER, &TOKENS_AFTER);
    assert_alike(&mut v, AFTER);
    v.render();
    assert_classes(&mut v, AFTER, &TOKENS_AFTER[..3]);
    assert_eq!(v.colourings(), 2, "a switch started a job");
}

/// The job of the text before the reload brings nothing to the one after.
#[test]
fn a_reload_while_the_job_runs_colours_the_new_text_only() {
    let (mut v, gate) = held(TEXT);
    v.write_out();
    v.save(AFTER);
    v.ok("doc.reload", json!({}));
    gate.wait_arrived(2);
    assert_classes(
        &mut v,
        AFTER,
        &[("fn", "code.block"), ("*more*", "emphasis")],
    );
    v.render();
    v.write_out();
    gate.open();
    v.settle();
    assert_eq!((v.colourings(), gate.arrived()), (2, 2));
    assert_classes(&mut v, AFTER, &TOKENS_AFTER);
    assert_alike(&mut v, AFTER);
}

/// Links that are found give the document anew, of the same text.
#[test]
fn new_implicit_links_keep_the_colours_and_start_no_job() {
    let text = format!("See docs/found.md for *it*.\n\n{TEXT}");
    let files = [
        ("doc.md", text.as_str()),
        ("docs/found.md", "# Found\n"),
        (".git/HEAD", "ref: refs/heads/main\n"),
    ];
    for in_source in [true, false] {
        let gate = Gate::default();
        gate.close();
        let hook = gate.hook();
        let color = caps(ColorDepth::Rgb);
        let mut v = viewer_prepared(&files, color, TALL, |session| {
            session.hold_implicit_links(hook);
        });
        gate.wait_arrived(1);
        gate::settle(&mut v.view, "doc.highlight");
        if in_source {
            v.write_out();
        }
        assert_classes(&mut v, &text, &TOKENS);
        assert_classes(&mut v, &text, &[("docs/found.md", "plain")]);
        gate.open();
        v.settle();
        v.write_out();
        assert_classes(&mut v, &text, &[("docs/found.md", "plain+link")]);
        assert_classes(&mut v, &text, &TOKENS);
        assert_classes(
            &mut v,
            &text,
            &[("*it*", "emphasis"), ("# Head", "heading.1")],
        );
        assert_eq!(v.colourings(), 1);
    }
}

/// What is read is coloured first, as in the rendered view: a jump far down
/// while the job runs has it start again there, by the lines of the file.
#[test]
fn a_jump_far_down_in_the_source_view_has_the_job_start_there() {
    let code: String = (0..1500).map(|n| format!("let v{n} = {n};\n")).collect();
    let text = format!("Long.\n\n```rust\n{code}```\n");
    let gate = Gate::default();
    gate.close();
    let hook = gate.hook();
    let size = Size {
        width: 60,
        height: 14,
    };
    let color = caps(ColorDepth::Rgb);
    let mut v = viewer_prepared(&[("doc.md", &text)], color, size, |session| {
        session.hold_highlighting(hook);
    });
    v.write_out();
    v.ok("view.goto", json!({"target": "line", "value": 1200}));
    gate.wait_arrived(2);
    gate.open();
    v.settle();
    let jobs = v.jobs(Some("doc.highlight"));
    assert_eq!(jobs.len(), 2);
    let events = v.events();
    let mut chunks = events.iter().filter(|event| event.name == "doc.progressed");
    let first = &chunks.next().expect("a chunk").data;
    assert_eq!(first["job"], jobs[1]["job"], "the first job was cancelled");
    let line = |end: &str| first["progress"][end].as_u64().unwrap();
    let lines = line("first_line")..=line("last_line");
    assert!(lines.contains(&1200), "{lines:?}");
    // Line 1202 of the file: three before the first of the code.
    let styles = v.styles_of(&text, "let v1198 ");
    assert_eq!(styles[..3], [look("dark", "token.keyword"); 3]);
    v.render();
    assert_eq!(v.colourings(), 2, "a switch started a job");
}

/// The code of a drawn diagram is not on the screen rendered. Here it is.
#[test]
fn the_code_of_a_diagram_is_coloured_as_code() {
    let text = "end\n\n```mermaid\nflowchart TD\n    a[Alpha] --> b[Beta]\n```\n";
    let mut v = viewer(text, TALL);
    v.settle();
    let drawn = v.screen();
    assert!(!drawn.iter().any(|row| row.contains("-->")), "the premise");
    v.write_out();
    let pieces = [
        ("```mermaid", "code.frame"),
        ("mermaid", "code.lang"),
        ("flowchart TD\n    a[Alpha] --> b[Beta]\n", "code.block"),
        ("```\n", "code.frame"),
    ];
    assert_painted(&mut v, "dark", text, &pieces);
}

/// The job is of the markdown document, which has no symbols: the view of a
/// `source` document would have them extracted.
#[test]
fn no_symbols_are_extracted_for_the_source_view() {
    let mut v = written(TEXT, TALL);
    v.settle();
    v.save(AFTER);
    v.ok("doc.reload", json!({}));
    v.ok("pane.open", json!({"name": "toc", "focus": false}));
    v.settle();
    let outline = v.ok("doc.outline", json!({}));
    assert_eq!(outline["headings"].as_array().unwrap().len(), 1);
    v.settle();
    assert_eq!(v.colourings(), 2, "the source view asked for the tokens");
    for job in v.jobs(Some("doc.highlight")) {
        assert_eq!(job["state"], "done", "{job}");
        let symbols = &job["result"]["symbols"];
        assert!(symbols.is_null() || symbols == 0, "{job}");
    }
    let events = v.events();
    assert!(events.iter().any(|event| event.name == "doc.progressed"));
    let upgraded = events.iter().filter(|event| event.name == "sym.upgraded");
    assert_eq!(upgraded.count(), 0);
}
