//! A code block with a finished drawing ([`LayoutOptions::drawings`]) is
//! laid out as the rows of the drawing in its own frame (markdown 6,
//! mermaid-diagrams). Layout draws nothing itself: the tests hand it the
//! drawings, small ones made by hand and ones of `pathlamp-draw`.

mod common;

use std::sync::Arc;

use common::{block, doc, text, texts, width};
use pathlamp_draw::{Role, Run, TextDrawing, mermaid_text};
use pathlamp_layout::{
    BlockHeight, BlockMode, Cell, Glyphs, Layout, LayoutOptions, code_lines, heights,
    heights_pieces, layout, layout_blocks, layout_pieces, line_width, pieces_with_tables,
};
use pathlamp_model::Document;
use proptest::prelude::*;

fn run(role: Role, text: &str) -> Run {
    Run {
        text: text.to_owned(),
        role,
    }
}

/// A node `Ab` with a line down to the title of a group: a run of every
/// role, and rows of several widths.
fn small() -> Arc<TextDrawing> {
    use Role::{Blank, Edge, Group, Label, Node};
    Arc::new(TextDrawing {
        rows: vec![
            vec![run(Node, "┌────┐")],
            vec![
                run(Node, "│"),
                run(Blank, " "),
                run(Label, "Ab"),
                run(Blank, " "),
                run(Node, "│"),
            ],
            vec![run(Node, "└─┬──┘")],
            vec![run(Blank, "  "), run(Edge, "▾")],
            vec![run(Group, "─ Cd ─")],
        ],
        width: 6,
    })
}

/// The rows of [`small`], without the spaces at their ends.
const SMALL: [&str; 5] = ["┌────┐", "│ Ab │", "└─┬──┘", "  ▾", "─ Cd ─"];

fn drawing(rows: &[&str]) -> Arc<TextDrawing> {
    Arc::new(TextDrawing {
        rows: rows.iter().map(|r| vec![run(Role::Node, r)]).collect(),
        width: rows.iter().map(|r| r.chars().count()).max().unwrap(),
    })
}

fn with(drawings: &[(&str, &Arc<TextDrawing>)]) -> LayoutOptions {
    let mut options = LayoutOptions::default();
    for (id, drawing) in drawings {
        options
            .drawings
            .insert((*id).into(), Arc::clone(drawing).into());
    }
    options
}

fn lay(d: &Document, w: usize, options: &LayoutOptions) -> Layout {
    layout(d, w, options, Glyphs::Unicode)
}

const DIAGRAM: &str = "```mermaid\nflowchart TD\n    a --> b\n```\n";

#[test]
fn the_rows_of_the_drawing_stand_in_the_blocks_own_frame() {
    let l = lay(&doc(DIAGRAM), 20, &with(&[("b1", &small())]));
    assert_eq!(
        texts(&l),
        [
            "┌ mermaid ─────────┐",
            "│ ┌────┐           │",
            "│ │ Ab │           │",
            "│ └─┬──┘           │",
            "│   ▾              │",
            "│ ─ Cd ─           │",
            "└──────────────────┘",
        ]
    );
}

#[test]
fn a_run_has_the_class_of_its_role() {
    let l = lay(&doc(DIAGRAM), 20, &with(&[("b1", &small())]));
    let mut classes: Vec<(String, String)> = Vec::new();
    for run in l.lines[1..6].iter().flat_map(|line| &line.runs) {
        for c in run.text.chars().filter(|c| *c != ' ') {
            classes.push((run.class.clone(), c.to_string()));
        }
    }
    let of = |class: &str| -> String {
        classes
            .iter()
            .filter(|(c, _)| c == class)
            .map(|(_, text)| text.as_str())
            .collect()
    };
    assert_eq!(of("diagram.node"), "┌────┐││└─┬──┘");
    assert_eq!(of("diagram.label"), "Ab");
    assert_eq!(of("diagram.edge"), "▾");
    assert_eq!(of("diagram.group"), "─Cd─");
    assert_eq!(of("code.frame"), "││".repeat(5));
}

/// The containers' prefixes and the borders are those the block has
/// without its drawing.
#[test]
fn in_a_list_and_a_quote_the_drawing_is_in_the_frame_there() {
    for (md, id) in [
        (
            "- item\n\n  ```mermaid\n  flowchart TD\n      a --> b\n  ```\n",
            "b1.1.2",
        ),
        (
            "> said\n>\n> ```mermaid\n> flowchart TD\n>     a --> b\n> ```\n",
            "b1.2",
        ),
        (
            "- > ```mermaid\n  > flowchart TD\n  >     a --> b\n  > ```\n",
            "b1.1.1.1",
        ),
    ] {
        let d = doc(md);
        assert!(block(&d.blocks, id).is_some(), "no {id} in {md}");
        let of_block = |l: &Layout| -> Vec<String> {
            l.lines
                .iter()
                .filter(|line| line.block == id && !text(line).trim().is_empty())
                .map(text)
                .collect()
        };
        let source = of_block(&lay(&d, 30, &LayoutOptions::default()));
        let drawn = of_block(&lay(&d, 30, &with(&[(id, &small())])));
        let source = &source[source.len() - 4..];
        let drawn = &drawn[drawn.len().saturating_sub(7)..];
        assert_eq!(drawn.first(), source.first(), "{md}");
        assert_eq!(drawn.last(), source.last(), "{md}");
        assert_eq!(drawn.len(), 7, "{drawn:#?}");
        // What the containers put on a line that is not the block's first.
        let prefix = &source[1][..source[1].find("│ flowchart").unwrap()];
        for (row, want) in drawn[1..6].iter().zip(SMALL) {
            let inside = row
                .strip_prefix(prefix)
                .and_then(|r| r.strip_prefix("│ "))
                .and_then(|r| r.strip_suffix("│"));
            assert_eq!(inside.map(str::trim_end), Some(want), "{drawn:#?}");
            assert_eq!(
                row.chars().count(),
                source[0].chars().count(),
                "the borders are straight: {drawn:#?}"
            );
        }
    }
}

/// Every row of the drawing shows the whole code of the block, a cell of
/// it leads to the code, and a place in the code leads to a row of it.
#[test]
fn every_row_maps_to_the_code_of_the_block() {
    let md = format!("before\n\n{DIAGRAM}\nafter\n");
    let d = doc(&md);
    let code = code_lines(d.text.text(), &d.blocks[1]);
    let (start, end) = (code.first().unwrap().start, code.last().unwrap().end);
    let l = lay(&d, 20, &with(&[("b2", &small())]));
    let rows: Vec<usize> = (0..l.lines.len())
        .filter(|&i| l.lines[i].block == "b2" && text(&l.lines[i]).starts_with("│ "))
        .collect();
    assert_eq!(rows.len(), 5, "{:#?}", texts(&l));
    for &i in &rows {
        let source = l.lines[i].source;
        assert_eq!((source.start.offset, source.end.offset), (start, end));
        let shown: Vec<usize> = (2..8)
            .filter_map(|col| l.map.to_source(Cell { line: i, col }))
            .collect();
        assert!(!shown.is_empty(), "row {i} leads nowhere");
        assert!(shown.iter().all(|at| (start..=end).contains(at)));
    }
    for at in [start, start + 5, end - 1] {
        let cell = l.map.to_cell(at).expect("the code is shown");
        assert!(rows.contains(&cell.line), "offset {at} is at {cell:?}");
    }
    // The lines round it lead where they did.
    let plain = lay(&d, 20, &LayoutOptions::default());
    assert_eq!(l.lines[0], plain.lines[0]);
    assert_eq!(l.lines.last(), plain.lines.last());
}

#[test]
fn a_drawing_wider_than_the_frame_widens_the_frame() {
    let wide = drawing(&["aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "b"]);
    let l = lay(&doc(DIAGRAM), 20, &with(&[("b1", &wide)]));
    let t = texts(&l);
    assert_eq!(t.len(), 4, "{t:#?}");
    assert_eq!(t[1], "│ aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa │");
    assert!(l.lines.iter().all(|line| width(line) == 34), "{t:#?}");
    // As without room for any frame.
    let l = lay(&doc(DIAGRAM), 3, &with(&[("b1", &wide)]));
    assert_eq!(texts(&l)[1], "│ aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa │");
}

/// A drawing cannot wrap, and its rows are not lines of the code: how
/// the block's lines are fitted and numbered says nothing of it.
#[test]
fn the_mode_and_the_line_numbers_of_a_block_do_not_change_its_drawing() {
    let d = doc(DIAGRAM);
    let wide = drawing(&["aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "b"]);
    for drawing in [&small(), &wide] {
        let options = with(&[("b1", drawing)]);
        let plain = lay(&d, 20, &options);
        assert_eq!(plain.lines.len(), drawing.rows.len() + 2);
        for mode in [BlockMode::Wrap, BlockMode::Scroll] {
            let mut options = options.clone();
            options.block_modes.insert("b1".into(), mode);
            assert_eq!(texts(&lay(&d, 20, &options)), texts(&plain), "{mode:?}");
        }
        let mut options = options.clone();
        options.code_line_numbers = true;
        assert_eq!(texts(&lay(&d, 20, &options)), texts(&plain), "numbered");
    }
}

#[test]
fn the_frame_is_ascii_when_the_glyphs_are() {
    let ascii = drawing(&["+----+", "| Ab |", "+----+"]);
    let l = layout(&doc(DIAGRAM), 14, &with(&[("b1", &ascii)]), Glyphs::Ascii);
    assert_eq!(
        texts(&l),
        [
            "+ mermaid ---+",
            "| +----+     |",
            "| | Ab |     |",
            "| +----+     |",
            "+------------+",
        ]
    );
}

/// What the full layout gives each top-level block: its lines are
/// consecutive.
fn expected(d: &Document, l: &Layout, options: &LayoutOptions) -> Vec<BlockHeight> {
    let of = |id: &str| -> Vec<&pathlamp_layout::Line> {
        l.lines
            .iter()
            .filter(|line| line.block.split('.').next() == Some(id))
            .collect()
    };
    d.blocks
        .iter()
        .map(|block| {
            let lines = of(&block.id);
            let has_text =
                |line: &&pathlamp_layout::Line| line.runs.iter().any(|run| !run.text.is_empty());
            let shown: Vec<usize> = (0..lines.len()).filter(|&i| has_text(&lines[i])).collect();
            let starts = shown.iter().enumerate().filter(|&(n, &i)| {
                let of_heading = |run: &pathlamp_layout::Run| run.class.starts_with("heading.");
                let is_first = n == 0 || lines[shown[n - 1]].block != lines[i].block;
                is_first && lines[i].runs.iter().any(of_heading)
            });
            BlockHeight {
                height: lines.len(),
                first_text: shown.first().copied(),
                heading_starts: starts.map(|(_, &i)| i).collect(),
                widest: lines
                    .iter()
                    .map(|line| line_width(line, options))
                    .max()
                    .unwrap_or(0),
            }
        })
        .collect()
}

const PARTS: [&str; 6] = [
    "A paragraph that is long enough to wrap where the view is narrow.\n",
    "```mermaid\nflowchart TD\n    a[Alpha] --> b[Beta]\n```\n",
    "- item\n\n  ```mermaid\n  flowchart TD\n      a[Alpha] --> b[Beta]\n  ```\n",
    "> ```mermaid\n> flowchart TD\n>     a[Alpha] --> b[Beta]\n> ```\n",
    "```rust\nfn main() {}\n```\n",
    "> # Before\n>\n> - ```mermaid\n>   a\n>   ```\n>\n>   ## Between\n>\n>   ```mermaid\n>   b\n>   ```\n>\n> # After\n",
];

/// The ids of the mermaid blocks of `d`, at any depth.
fn diagrams(blocks: &[pathlamp_model::Block], out: &mut Vec<String>) {
    for b in blocks {
        if matches!(&b.kind, pathlamp_model::BlockKind::Code { lang: Some(l), .. } if l == "mermaid")
        {
            out.push(b.id.clone());
        }
        diagrams(&b.children, out);
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    /// The heights, a window of the document and a layout that keeps
    /// what is not named agree with the full layout, whichever of the
    /// diagrams have their drawings and however wide those are.
    #[test]
    fn heights_and_windows_agree_with_the_full_layout(
        parts in prop::collection::vec(0usize..PARTS.len(), 1..6),
        have in prop::collection::vec(0usize..4, 6),
        width in prop_oneof![1usize..50, Just(80usize)],
        numbered in any::<bool>(),
        cut in (0usize..64, 0usize..64),
    ) {
        let md: Vec<&str> = parts.iter().map(|&p| PARTS[p]).collect();
        let d = doc(&md.join("\nBetween.\n\n"));
        let real = Arc::new(
            mermaid_text(
                "flowchart TD\n    a[Alpha] --> b[Beta]\n",
                80,
                pathlamp_draw::Glyphs::Unicode,
            )
            .unwrap(),
        );
        let wide = drawing(&["a-row-of-more-than-fifty-cells-that-no-narrow-view-can-show"]);
        let mut ids = Vec::new();
        diagrams(&d.blocks, &mut ids);
        let mut options = LayoutOptions { code_line_numbers: numbered, ..LayoutOptions::default() };
        let mut drawn = 0;
        for (id, have) in ids.iter().zip(have) {
            let drawing = match have {
                0 => continue,
                1 => &real,
                2 => &wide,
                _ => &small(),
            };
            options.drawings.insert(id.clone().into(), Arc::clone(drawing).into());
            drawn += drawing.rows.len();
        }
        let l = lay(&d, width, &options);
        let rows = l
            .lines
            .iter()
            .filter(|line| line.runs.iter().any(|r| r.class.starts_with("diagram.")))
            .count();
        prop_assert_eq!(rows, drawn, "every row of every drawing is there");

        let want = expected(&d, &l, &options);
        prop_assert_eq!(&heights(&d, width, &options, Glyphs::Unicode).blocks, &want);

        let table = pieces_with_tables(&d, width, &options, Glyphs::Unicode);
        let n = d.blocks.len();
        prop_assert_eq!(table.len(), n);
        let (a, b) = (cut.0 % (n + 1), cut.1 % (n + 1));
        let range = a.min(b)..a.max(b);
        let part = heights_pieces(&d, &table, width, &options, Glyphs::Unicode, range.clone());
        prop_assert_eq!(&part, &want[range.clone()]);
        let window =
            layout_pieces(&d, &table, width, &options, Glyphs::Unicode, range.clone(), None);
        let first: usize = want[..range.start].iter().map(|b| b.height).sum();
        let count: usize = want[range.clone()].iter().map(|b| b.height).sum();
        prop_assert_eq!(&window.lines, &l.lines[first..first + count]);
        for i in 0..count {
            let got: Vec<_> = window.map.units(i).collect();
            let full: Vec<_> = l.map.units(first + i).collect();
            prop_assert_eq!(got, full);
        }

        let some: Vec<_> = d.blocks[range].iter().map(|b| b.id.clone()).collect();
        let again = layout_blocks(&d, width, &options, Glyphs::Unicode, Some(&l), &some);
        prop_assert_eq!(again, l);
    }
}
