//! A small mark in the text of the diagram's author stays as it was
//! written, wherever that text stands and whatever role it has.

mod common;

use common::marks::{MARKS, is_small};
use common::{Grid, drawn, texts};
use pathlamp_draw::Glyphs;

/// Diagrams with `@` where a label has marks. The word before it is the
/// name of the place, in no diagram twice. A title in the front matter is
/// not here, since the library draws none.
const PLACES: [(&str, &str); 10] = [
    (
        "flowchart",
        "flowchart LR\n  a[Node@] -->|Line@| b((Round@))\n  subgraph g [Group@]\n    c{Choice@}\n  end\n  b --> c\n",
    ),
    (
        "flowchart with markup",
        "flowchart LR\n  a[\"<code>Code@</code> and <b>Bold@</b>\"] -->|\"<code>Line@</code>\"| b[\"`**Strong@**`\"]\n",
    ),
    (
        "sequence",
        "sequenceDiagram\n  box Box@\n    participant a as Person@\n  end\n  actor b as Actor@\n  a->>b: Message@\n  Note over a,b: Note@\n  loop Loop@\n    b->>b: Self@\n  end\n  alt First@\n    a->>b: one\n  else Second@\n    b-->>a: two\n  end\n",
    ),
    (
        "class",
        "classDiagram\n  class a[\"Class@\"] {\n    <<Kind@>>\n    +int Field@\n    +Method@() int\n  }\n  a \"One@\" <|-- \"Many@\" b : Line@\n  note for a \"Note@\"\n",
    ),
    (
        "state",
        "stateDiagram-v2\n  a : State@\n  a --> b : Line@\n  state \"Group@\" as c {\n    d : Inner@\n  }\n  b --> c\n  note right of a : Note@\n",
    ),
    (
        "er",
        "erDiagram\n  a[\"Entity@\"] {\n    int n \"Comment@\"\n  }\n  a ||--|| b : \"Line@\"\n",
    ),
    (
        "gantt",
        "gantt\n  title Title@\n  dateFormat YYYY-MM-DD\n  section Section@\n  Task@ :a, 2026-03-02, 3d\n  Milestone@ :milestone, after a, 0d\n",
    ),
    (
        "git graph",
        "gitGraph\n  commit id: \"Commit@\" tag: \"Tag@\"\n  branch \"Branch@\"\n  commit id: \"High@\" type: HIGHLIGHT\n",
    ),
    (
        "timeline",
        "timeline\n  title Title@\n  section Section@\n  Period@ : Event@\n",
    ),
    (
        "block",
        "block-beta\n  columns 2\n  a[\"Block@\"] b<[\"Arrow@\"]>(right)\n  c[\"Other@\"] d\n  a -- \"Line@\" --> c\n",
    ),
];

/// The words before an `@`.
fn words(source: &str) -> Vec<&str> {
    let mut parts: Vec<&str> = source.split('@').collect();
    parts.pop();
    parts
        .into_iter()
        .map(|part| {
            let start = part.rfind(|c: char| !c.is_ascii_alphabetic());
            &part[start.map_or(0, |at| at + 1)..]
        })
        .collect()
}

fn all_marks() -> String {
    MARKS.iter().map(|mark| mark.0).collect()
}

#[test]
fn a_label_keeps_its_small_marks_wherever_it_stands() {
    let each = MARKS.iter().map(|mark| mark.0.to_string());
    for marks in each.chain([all_marks()]) {
        for (name, source) in PLACES {
            for glyphs in [Glyphs::Unicode, Glyphs::Ascii] {
                let drawing = drawn(&source.replace('@', &marks), 200, glyphs);
                let grid = Grid::new(&drawing);
                for word in words(source) {
                    let label = format!("{word}{marks}");
                    assert!(grid.has(&label), "{name}: {label}\n{grid}");
                }
            }
        }
    }
}

/// Before the word, alone in the label, and beside the arrow of its line.
#[test]
fn a_mark_that_is_a_whole_label_or_beside_an_arrow_stays() {
    for (mark, _, _) in MARKS {
        let source = format!(
            "flowchart LR\n  a[{mark}] -->|{mark}| b[{mark}B]\n  subgraph g [{mark}]\n    c[C]\n  end\n"
        );
        let drawing = drawn(&source, 80, Glyphs::Ascii);
        let ascii = texts(&drawing).join("\n").matches(mark).count();
        assert_eq!(ascii, 4, "{source}");
        let grid = Grid::of(&source, 80);
        assert!(grid.has(&format!("│ {mark} ├")), "{grid}");
        assert!(grid.has(&format!("─{mark}─")), "{grid}");
        assert!(grid.has(&format!("│ {mark}B │")), "{grid}");
        assert!(grid.has(&format!("╭─ {mark} ─")), "{grid}");
    }
    let down = drawn("flowchart TD\n  a -->|▾| b\n", 80, Glyphs::Unicode);
    let rows = texts(&down);
    assert!(rows.contains(&"  ▾".to_owned()), "{rows:#?}");
}

/// A small mark that the author made of more than one character, and a
/// large one.
#[test]
fn a_mark_with_a_selector_or_an_accent_and_a_large_one_stay() {
    for label in ["a▸\u{fe0f}b", "a▾\u{301}b", "a▲▶▼◀△▷▽◁◆◇b", "a▶\u{fe0f}b"]
    {
        let grid = Grid::of(&format!("flowchart LR\n  a[\"{label}\"] --> b\n"), 80);
        assert!(grid.has(label), "{label:?}\n{grid}");
    }
}

#[test]
fn a_label_that_is_wrapped_or_cut_keeps_the_marks_that_are_shown() {
    let source = "flowchart TD\n  a[\"one ▸ two ▾ three ◃ four ⬥ five ▵ six ⬦ seven ▴ eight\"]\n";
    let grid = Grid::of(source, 24);
    assert!(grid.place("one").row < grid.place("eight").row, "{grid}");
    let shown: String = grid.to_string().chars().filter(|&c| is_small(c)).collect();
    assert_eq!(shown, "▸▾◃⬥▵⬦▴");
    let source = "gantt\n  title A ▸ long ▾ title for a window that has no room for it\n  dateFormat YYYY-MM-DD\n  Dig :a, 2026-03-02, 3d\n";
    let grid = Grid::of(source, 30);
    assert!(grid.has("A ▸ long ▾ title"), "{grid}");
    assert!(grid.has("⋯"), "{grid}");
}
