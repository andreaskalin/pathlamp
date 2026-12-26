//! `pathlamp render` draws the diagrams of a markdown file (markdown 6,
//! mermaid-diagrams), as a black box: it waits for them, and with
//! `view.draw` false it prints what it printed before there were any.

mod common;

use std::path::PathBuf;
use std::process::Output;

use serde_json::Value;

const TEXT: &str = "\
before

```mermaid
flowchart TD
    a[Alpha] --> b[Beta]
```

- item

  ```mermaid
  flowchart TD
      c[Gamma]
  ```

> ```mermaid
> pie title Pets
>     \"Dogs\" : 3
> ```

after
";

const DRAWN: &str = "\
before

┌ mermaid ───────────────────┐
│ ┌───────┐                  │
│ │ Alpha │                  │
│ └───┬───┘                  │
│     │                      │
│     │                      │
│     ▾                      │
│  ┌──────┐                  │
│  │ Beta │                  │
│  └──────┘                  │
└────────────────────────────┘
";

/// What `pathlamp render --width 30` gave for [`TEXT`] before this story.
const AS_WRITTEN: &str = "\
before

┌ mermaid ───────────────────┐
│ flowchart TD               │
│     a[Alpha] --> b[Beta]   │
└────────────────────────────┘

• item

  ┌ mermaid ─────────────────┐
  │ flowchart TD             │
  │     c[Gamma]             │
  └──────────────────────────┘

│ ┌ mermaid ─────────────────┐
│ │ pie title Pets           │
│ │     \"Dogs\" : 3           │
│ └──────────────────────────┘

after
";

fn file(text: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-render-diagrams-")
        .tempdir()
        .unwrap();
    let path = dir.path().join("doc.md");
    std::fs::write(&path, text).unwrap();
    (dir, path)
}

/// `pathlamp ARGS FILE` with `text` in the file: a success that says
/// nothing on standard error.
fn output(args: &[&str], text: &str) -> String {
    let (_dir, path) = file(text);
    let output: Output = common::pathlamp()
        .args(args)
        .arg(&path)
        .env("LANG", "C.UTF-8")
        .env_remove("COLUMNS")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(String::from_utf8_lossy(&output.stderr), "", "{args:?}");
    String::from_utf8(output.stdout).unwrap()
}

/// `text` without its SGR sequences; any other escape sequence stays.
fn without_colour(text: &str) -> String {
    let mut parts = text.split("\u{1b}[");
    let mut out = parts.next().unwrap().to_owned();
    for part in parts {
        let end = part.find(|c: char| !c.is_ascii_digit() && !";:".contains(c));
        match end.filter(|&at| part[at..].starts_with('m')) {
            Some(at) => out.push_str(&part[at + 1..]),
            None => panic!("not a colour: {part:?}"),
        }
    }
    out
}

/// The diagrams stand in their frames; the one that cannot be drawn is
/// its source.
#[test]
fn render_waits_for_the_drawings() {
    let shown = output(&["render", "--width", "30"], TEXT);
    assert!(shown.starts_with(DRAWN), "{shown}");
    let rest = &shown[DRAWN.len()..];
    assert!(rest.contains("│ │ Gamma │ "), "{shown}");
    assert!(rest.contains("│ pie title Pets "), "{shown}");
    assert!(!shown.contains("flowchart"), "{shown}");
}

#[test]
fn render_in_colour_is_the_same_drawing_with_colours() {
    let plain = output(&["render", "--width", "30"], TEXT);
    let coloured = output(&["--color", "always", "render", "--width", "30"], TEXT);
    assert_eq!(without_colour(&coloured), plain);
    assert!(plain.contains("│ Alpha │"), "{plain}");
    let node = coloured.lines().find(|l| l.contains("Alpha")).unwrap();
    assert!(
        !node.contains("│ Alpha │"),
        "the label is as the box: {node:?}"
    );
}

#[test]
fn render_with_ascii_glyphs_is_ascii() {
    let shown = output(&["--glyphs", "ascii", "render", "--width", "30"], TEXT);
    assert!(shown.is_ascii(), "{shown}");
    assert!(shown.contains("| | Alpha | "), "{shown}");
}

#[test]
fn render_without_view_draw_is_byte_for_byte_as_before() {
    let off = ["--set", "view.draw=false", "render", "--width", "30"];
    assert_eq!(output(&off, TEXT), AS_WRITTEN);
    let coloured = [&["--color", "always"], &off[..]].concat();
    assert_eq!(without_colour(&output(&coloured, TEXT)), AS_WRITTEN);
    assert_ne!(output(&["render", "--width", "30"], TEXT), AS_WRITTEN);
}

/// There is no scrolling on paper: the frame is as wide as the drawing
/// needs, as a table's lines are, and nothing of it is cut.
#[test]
fn render_draws_a_diagram_wider_than_the_width_whole() {
    let text = "\
```mermaid
sequenceDiagram
    participant a as Reader
    participant b as Viewer
    participant c as Keeper
    a->>b: open
    b->>c: read
```
";
    let shown = output(&["render", "--width", "16"], text);
    let widths: Vec<usize> = shown.lines().map(|l| l.chars().count()).collect();
    assert!(widths[0] > 16, "{shown}");
    assert!(widths.iter().all(|w| *w == widths[0]), "{shown}");
    assert!(
        shown.lines().all(|l| l.ends_with(['┐', '│', '┘'])),
        "{shown}"
    );
    assert!(
        shown.contains("▸") && !shown.contains("participant"),
        "{shown}"
    );
}

#[test]
fn a_label_never_writes_an_escape_sequence() {
    let text =
        "```mermaid\nflowchart TD\n    a[\"Al\u{1b}[31mpha\"] --> b[\"Be\u{202e}ta\"]\n```\n";
    let shown = output(&["render"], text);
    assert!(shown.contains("│ Al^[[31mpha │"), "{shown}");
    assert!(!shown.contains(['\u{1b}', '\u{202e}']), "{shown:?}");
    let coloured = output(&["--color", "always", "render"], text);
    assert_eq!(without_colour(&coloured), shown);
}

/// `doc.draw` from a script, which waits for the job.
#[test]
fn run_wait_prints_the_rows() {
    let (_dir, path) = file(TEXT);
    let output = common::pathlamp()
        .args(["run", "--wait", "doc.draw", "block=b2", "width=30"])
        .arg(format!("path={}", path.display()))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["block"], "b2");
    assert_eq!(result["width"], 9);
    assert_eq!(result["rows"].as_array().unwrap().len(), 9);
}
