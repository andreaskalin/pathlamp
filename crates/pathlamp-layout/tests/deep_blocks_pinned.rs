//! Guard (release 5, rows-share-their-prefixes): every kind of block within
//! quotes and items has the rows it had, cell by cell: what is in it, its
//! class and link, and its place in the source. Runs beside each other that are
//! alike count as one, so how a row holds them is not compared.

mod common;

use common::doc;
use pathlamp_layout::{BlockMode, Cell, Glyphs, Layout, LayoutOptions, layout};
use pathlamp_model::{Block, BlockKind};
use pathlamp_text::{WidthOptions, grapheme_width, graphemes};

/// A row: its text between bars; the class, link and number of cells of each
/// stretch; and the column, offset and number of cells of each stretch of
/// places, one offset after another (`+`) or all of one (`*`).
fn row(laid: &Layout, index: usize) -> String {
    let mut text = String::new();
    let mut classes: Vec<(String, usize)> = Vec::new();
    let mut col = 0;
    for run in &laid.lines[index].runs {
        let mut class = run.class.clone();
        if let Some(link) = &run.link {
            class += &format!("#{link}");
        }
        assert!(run.style.is_none(), "{run:?}");
        let width: usize = graphemes(&run.text)
            .map(|g| grapheme_width(g, WidthOptions::default()))
            .sum();
        text += &run.text;
        match classes.last_mut() {
            Some((last, cells)) if *last == class => *cells += width,
            _ if width > 0 => classes.push((class, width)),
            _ => {}
        }
        col += width;
    }
    // The column and offset where a stretch begins, its cells, and how many
    // bytes on the offset is from one cell to the next: one, or none.
    let mut places: Vec<(usize, usize, usize, usize)> = Vec::new();
    for at in 0..col {
        let cell = Cell {
            line: index,
            col: at,
        };
        let Some(offset) = laid.map.to_source(cell) else {
            continue;
        };
        match places.last_mut() {
            Some((from, start, len, step))
                if *from + *len == at
                    && (*len == 1 && (*start..=*start + 1).contains(&offset)
                        || *start + *len * *step == offset) =>
            {
                if *len == 1 {
                    *step = offset - *start;
                }
                *len += 1;
            }
            _ => places.push((at, offset, 1, 1)),
        }
    }
    let classes: Vec<String> = classes
        .iter()
        .map(|(class, cells)| format!("{class}:{cells}"))
        .collect();
    let places: Vec<String> = places
        .iter()
        .map(|&(col, offset, len, step)| {
            let kind = if step == 0 { '*' } else { '+' };
            format!("{col}@{offset}{kind}{len}")
        })
        .collect();
    format!("|{text}| {} [{}]", classes.join(" "), places.join(" "))
}

/// Where each offset of the source is shown, as one number (FNV-1a).
fn cells_of_offsets(laid: &Layout, bytes: usize) -> u64 {
    (0..=bytes).fold(0xcbf2_9ce4_8422_2325, |sum, offset| {
        let cell = laid.map.to_cell(offset).expect("a cell");
        format!("{}:{};", cell.line, cell.col)
            .bytes()
            .fold(sum, |sum, byte| {
                (sum ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
            })
    })
}

/// Blocks within a quote, an item, a quote and two items.
const DOCUMENT: &str = "\
> - > - - [ ] a task of *some* words and [a link](x.md) that wraps at thirty\\
>     > and a second line
>   >
>   >   ```rust
>   >   let a = 1; // and words that go past a window
>   >
>   >   ```
>   >
>   >   | one | two |
>   >   |-----|-----|
>   >   | 1   | 2   |
>   >
>   >   ## Heading
>   >
>   >   > [!NOTE]
>   >   > noted
>   >
>   >   ---
>   >
>   >   1. first
>   >   2. second\\
>   >      \\
>   >      after
";

fn found(width: usize, glyphs: Glyphs, options: &LayoutOptions) -> Vec<String> {
    let laid = layout(&doc(DOCUMENT), width, options, glyphs);
    let mut rows: Vec<String> = (0..laid.lines.len()).map(|i| row(&laid, i)).collect();
    rows.push(format!("{:x}", cells_of_offsets(&laid, DOCUMENT.len())));
    rows
}

#[track_caller]
fn assert_rows(found: &[String], pinned: &str) {
    let found = found.join("\n");
    println!("{found}");
    assert_eq!(found, pinned.trim_end());
}

#[test]
fn every_kind_of_block_in_a_window_of_30_columns() {
    let options = LayoutOptions::default();
    assert_rows(&found(30, Glyphs::Unicode, &options), PINNED_30);
}

#[test]
fn every_kind_of_block_with_numbers_in_ascii() {
    let options = LayoutOptions {
        code_line_numbers: true,
        ..LayoutOptions::default()
    };
    assert_rows(&found(80, Glyphs::Ascii, &options), PINNED_80);
}

/// Code and a table that are not wrapped, their rows wider than the window.
#[test]
fn every_kind_of_block_with_code_and_table_unwrapped_in_30_columns() {
    let mut options = LayoutOptions {
        code_line_numbers: true,
        ..LayoutOptions::default()
    };
    scrolling(&doc(DOCUMENT).blocks, &mut options);
    assert_eq!(options.block_modes.len(), 2, "the code and the table");
    assert_rows(&found(30, Glyphs::Unicode, &options), PINNED_UNWRAPPED);
}

/// Sets every code block and table of `blocks` to be scrolled.
fn scrolling(blocks: &[Block], options: &mut LayoutOptions) {
    for block in blocks {
        if matches!(block.kind, BlockKind::Code { .. } | BlockKind::Table { .. }) {
            options
                .block_modes
                .insert(block.id.clone(), BlockMode::Scroll);
        }
        scrolling(&block.children, options);
    }
}

/// Where only the innermost blocks have room.
#[test]
fn every_kind_of_block_in_a_window_of_14_columns() {
    let options = LayoutOptions::default();
    assert_rows(&found(14, Glyphs::Unicode, &options), PINNED_14);
}

const PINNED_30: &str = r"|│ • │ ◦ ▪ ☐ a task of some| quote.bar:2 list.marker:2 quote.bar:2 list.marker:4 list.task.todo:2 text:10 emphasis:4 [12@14+10 22@25+4]
|│   │       words and a link| quote.bar:2 prefix:2 quote.bar:2 prefix:6 text:10 link#l1:6 [12@31+10 22@42+6]
|│   │       that wraps at| quote.bar:2 prefix:2 quote.bar:2 prefix:6 text:13 [12@56+13]
|│   │       thirty| quote.bar:2 prefix:2 quote.bar:2 prefix:6 text:6 [12@70+6]
|│   │       and a second line| quote.bar:2 prefix:2 quote.bar:2 prefix:6 text:17 [12@86+17]
|│   │ | quote.bar:2 prefix:2 quote.bar:2 []
|│   │   ┌ rust ──────────────┐| quote.bar:2 prefix:2 quote.bar:2 prefix:2 code.frame:1 code.lang:6 code.frame:15 [8@118*22]
|│   │   │ let a = 1; // and  │| quote.bar:2 prefix:2 quote.bar:2 prefix:2 code.frame:1 code.block:20 code.frame:1 [10@134+18]
|│   │   │ words that go past │| quote.bar:2 prefix:2 quote.bar:2 prefix:2 code.frame:1 code.block:20 code.frame:1 [10@152+18]
|│   │   │  a window          │| quote.bar:2 prefix:2 quote.bar:2 prefix:2 code.frame:1 code.block:20 code.frame:1 [10@170+9]
|│   │   │                    │| quote.bar:2 prefix:2 quote.bar:2 prefix:2 code.frame:1 code.block:20 code.frame:1 []
|│   │   └────────────────────┘| quote.bar:2 prefix:2 quote.bar:2 prefix:2 code.frame:22 [8@194*22]
|│   │ | quote.bar:2 prefix:2 quote.bar:2 []
|│   │    one │ two | quote.bar:2 prefix:2 quote.bar:2 prefix:2 text:5 table.border:1 text:5 [9@214+3 15@220+3]
|│   │   ─────┼─────| quote.bar:2 prefix:2 quote.bar:2 prefix:2 table.border:11 []
|│   │    1   │ 2   | quote.bar:2 prefix:2 quote.bar:2 prefix:2 text:5 table.border:1 text:5 [9@258+1 15@264+1]
|│   │ | quote.bar:2 prefix:2 quote.bar:2 []
|│   │   ## Heading| quote.bar:2 prefix:2 quote.bar:2 prefix:2 heading.2.prefix:3 heading.2:7 [11@287+7]
|│   │ | quote.bar:2 prefix:2 quote.bar:2 []
|│   │   │ Note| quote.bar:2 prefix:2 quote.bar:2 prefix:2 alert.note:2 alert.note.title:4 [10@313+4]
|│   │   │ noted| quote.bar:2 prefix:2 quote.bar:2 prefix:2 alert.note:2 text:5 [10@329+5]
|│   │ | quote.bar:2 prefix:2 quote.bar:2 []
|│   │   ─────| quote.bar:2 prefix:2 quote.bar:2 prefix:2 rule:5 [8@349*5]
|│   │ | quote.bar:2 prefix:2 quote.bar:2 []
|│   │   1. first| quote.bar:2 prefix:2 quote.bar:2 prefix:2 list.marker:3 text:5 [11@370+5]
|│   │   2. second| quote.bar:2 prefix:2 quote.bar:2 prefix:2 list.marker:3 text:6 [11@387+6]
|│   │      | quote.bar:2 prefix:2 quote.bar:2 prefix:5 []
|│   │      after| quote.bar:2 prefix:2 quote.bar:2 prefix:5 text:5 [11@419+5]
8e5fac5b589ad1ab
";
const PINNED_80: &str = r"|| * | - + [ ] a task of some words and a link that wraps at thirty| quote.bar:2 list.marker:2 quote.bar:2 list.marker:4 list.task.todo:4 text:10 emphasis:4 text:11 link#l1:6 text:21 [14@14+10 24@25+4 28@30+11 39@42+6 45@55+21]
||   |         and a second line| quote.bar:2 prefix:2 quote.bar:2 prefix:8 text:17 [14@86+17]
||   | | quote.bar:2 prefix:2 quote.bar:2 []
||   |   + rust ----------------------------------------------------------------+| quote.bar:2 prefix:2 quote.bar:2 prefix:2 code.frame:1 code.lang:6 code.frame:65 [8@118*72]
||   |   | 1 let a = 1; // and words that go past a window                      || quote.bar:2 prefix:2 quote.bar:2 prefix:2 code.frame:1 code.block:1 rule:2 code.block:67 code.frame:1 [12@134+45]
||   |   | 2                                                                    || quote.bar:2 prefix:2 quote.bar:2 prefix:2 code.frame:1 code.block:1 rule:2 code.block:67 code.frame:1 []
||   |   +----------------------------------------------------------------------+| quote.bar:2 prefix:2 quote.bar:2 prefix:2 code.frame:72 [8@194*72]
||   | | quote.bar:2 prefix:2 quote.bar:2 []
||   |    one | two | quote.bar:2 prefix:2 quote.bar:2 prefix:2 text:5 table.border:1 text:5 [9@214+3 15@220+3]
||   |   -----+-----| quote.bar:2 prefix:2 quote.bar:2 prefix:2 table.border:11 []
||   |    1   | 2   | quote.bar:2 prefix:2 quote.bar:2 prefix:2 text:5 table.border:1 text:5 [9@258+1 15@264+1]
||   | | quote.bar:2 prefix:2 quote.bar:2 []
||   |   ## Heading| quote.bar:2 prefix:2 quote.bar:2 prefix:2 heading.2.prefix:3 heading.2:7 [11@287+7]
||   | | quote.bar:2 prefix:2 quote.bar:2 []
||   |   | Note| quote.bar:2 prefix:2 quote.bar:2 prefix:2 alert.note:2 alert.note.title:4 [10@313+4]
||   |   | noted| quote.bar:2 prefix:2 quote.bar:2 prefix:2 alert.note:2 text:5 [10@329+5]
||   | | quote.bar:2 prefix:2 quote.bar:2 []
||   |   -----| quote.bar:2 prefix:2 quote.bar:2 prefix:2 rule:5 [8@349*5]
||   | | quote.bar:2 prefix:2 quote.bar:2 []
||   |   1. first| quote.bar:2 prefix:2 quote.bar:2 prefix:2 list.marker:3 text:5 [11@370+5]
||   |   2. second| quote.bar:2 prefix:2 quote.bar:2 prefix:2 list.marker:3 text:6 [11@387+6]
||   |      | quote.bar:2 prefix:2 quote.bar:2 prefix:5 []
||   |      after| quote.bar:2 prefix:2 quote.bar:2 prefix:5 text:5 [11@419+5]
822b43c61c8c533a
";
const PINNED_14: &str = r"|◦ ▪ ☐ a task| list.marker:4 list.task.todo:2 text:6 [6@14+6]
|      of some| prefix:6 text:3 emphasis:4 [6@21+3 9@25+4]
|      words| prefix:6 text:5 [6@31+5]
|      and a| prefix:6 text:4 link#l1:1 [6@37+4 10@42+1]
|      link| prefix:6 link#l1:4 [6@44+4]
|      that| prefix:6 text:4 [6@56+4]
|      wraps at| prefix:6 text:8 [6@61+8]
|      thirty| prefix:6 text:6 [6@70+6]
|      and a| prefix:6 text:5 [6@86+5]
|      second| prefix:6 text:6 [6@92+6]
|      line| prefix:6 text:4 [6@99+4]
|  │ | prefix:2 quote.bar:2 []
|  │   ┌ rust ┐| prefix:2 quote.bar:2 prefix:2 code.frame:1 code.lang:6 code.frame:1 [6@118*8]
|  │   │ let  │| prefix:2 quote.bar:2 prefix:2 code.frame:1 code.block:6 code.frame:1 [8@134+4]
|  │   │ a =  │| prefix:2 quote.bar:2 prefix:2 code.frame:1 code.block:6 code.frame:1 [8@138+4]
|  │   │ 1; / │| prefix:2 quote.bar:2 prefix:2 code.frame:1 code.block:6 code.frame:1 [8@142+4]
|  │   │ / an │| prefix:2 quote.bar:2 prefix:2 code.frame:1 code.block:6 code.frame:1 [8@146+4]
|  │   │ d wo │| prefix:2 quote.bar:2 prefix:2 code.frame:1 code.block:6 code.frame:1 [8@150+4]
|  │   │ rds  │| prefix:2 quote.bar:2 prefix:2 code.frame:1 code.block:6 code.frame:1 [8@154+4]
|  │   │ that │| prefix:2 quote.bar:2 prefix:2 code.frame:1 code.block:6 code.frame:1 [8@158+4]
|  │   │  go  │| prefix:2 quote.bar:2 prefix:2 code.frame:1 code.block:6 code.frame:1 [8@162+4]
|  │   │ past │| prefix:2 quote.bar:2 prefix:2 code.frame:1 code.block:6 code.frame:1 [8@166+4]
|  │   │  a w │| prefix:2 quote.bar:2 prefix:2 code.frame:1 code.block:6 code.frame:1 [8@170+4]
|  │   │ indo │| prefix:2 quote.bar:2 prefix:2 code.frame:1 code.block:6 code.frame:1 [8@174+4]
|  │   │ w    │| prefix:2 quote.bar:2 prefix:2 code.frame:1 code.block:6 code.frame:1 [8@178+1]
|  │   │      │| prefix:2 quote.bar:2 prefix:2 code.frame:1 code.block:6 code.frame:1 []
|  │   └──────┘| prefix:2 quote.bar:2 prefix:2 code.frame:8 [6@194*8]
|  │ | prefix:2 quote.bar:2 []
|  │    one │ two | prefix:2 quote.bar:2 prefix:2 text:5 table.border:1 text:5 [7@214+3 13@220+3]
|  │   ─────┼─────| prefix:2 quote.bar:2 prefix:2 table.border:11 []
|  │    1   │ 2   | prefix:2 quote.bar:2 prefix:2 text:5 table.border:1 text:5 [7@258+1 13@264+1]
|  │ | prefix:2 quote.bar:2 []
|  │   ## Headi| prefix:2 quote.bar:2 prefix:2 heading.2.prefix:3 heading.2:5 [9@287+5]
|  │      ng| prefix:2 quote.bar:2 prefix:5 heading.2:2 [9@292+2]
|  │ | prefix:2 quote.bar:2 []
|│   │ Note| quote.bar:2 prefix:2 alert.note:2 alert.note.title:4 [6@313+4]
|│   │ noted| quote.bar:2 prefix:2 alert.note:2 text:5 [6@329+5]
|  │ | prefix:2 quote.bar:2 []
|  │   ─────| prefix:2 quote.bar:2 prefix:2 rule:5 [6@349*5]
|  │ | prefix:2 quote.bar:2 []
|│   1. first| quote.bar:2 prefix:2 list.marker:3 text:5 [7@370+5]
|│   2. second| quote.bar:2 prefix:2 list.marker:3 text:6 [7@387+6]
|│      | quote.bar:2 prefix:5 []
|│      after| quote.bar:2 prefix:5 text:5 [7@419+5]
ac383ac2ac6bb8f
";
const PINNED_UNWRAPPED: &str = r"|│ • │ ◦ ▪ ☐ a task of some| quote.bar:2 list.marker:2 quote.bar:2 list.marker:4 list.task.todo:2 text:10 emphasis:4 [12@14+10 22@25+4]
|│   │       words and a link| quote.bar:2 prefix:2 quote.bar:2 prefix:6 text:10 link#l1:6 [12@31+10 22@42+6]
|│   │       that wraps at| quote.bar:2 prefix:2 quote.bar:2 prefix:6 text:13 [12@56+13]
|│   │       thirty| quote.bar:2 prefix:2 quote.bar:2 prefix:6 text:6 [12@70+6]
|│   │       and a second line| quote.bar:2 prefix:2 quote.bar:2 prefix:6 text:17 [12@86+17]
|│   │ | quote.bar:2 prefix:2 quote.bar:2 []
|│   │   ┌ rust ───────────────────────────────────────────┐| quote.bar:2 prefix:2 quote.bar:2 prefix:2 code.frame:1 code.lang:6 code.frame:44 [8@118*51]
|│   │   │ 1 let a = 1; // and words that go past a window │| quote.bar:2 prefix:2 quote.bar:2 prefix:2 code.frame:1 code.block:1 rule:2 code.block:46 code.frame:1 [12@134+45]
|│   │   │ 2                                               │| quote.bar:2 prefix:2 quote.bar:2 prefix:2 code.frame:1 code.block:1 rule:2 code.block:46 code.frame:1 []
|│   │   └─────────────────────────────────────────────────┘| quote.bar:2 prefix:2 quote.bar:2 prefix:2 code.frame:51 [8@194*51]
|│   │ | quote.bar:2 prefix:2 quote.bar:2 []
|│   │    one │ two | quote.bar:2 prefix:2 quote.bar:2 prefix:2 text:5 table.border:1 text:5 [9@214+3 15@220+3]
|│   │   ─────┼─────| quote.bar:2 prefix:2 quote.bar:2 prefix:2 table.border:11 []
|│   │    1   │ 2   | quote.bar:2 prefix:2 quote.bar:2 prefix:2 text:5 table.border:1 text:5 [9@258+1 15@264+1]
|│   │ | quote.bar:2 prefix:2 quote.bar:2 []
|│   │   ## Heading| quote.bar:2 prefix:2 quote.bar:2 prefix:2 heading.2.prefix:3 heading.2:7 [11@287+7]
|│   │ | quote.bar:2 prefix:2 quote.bar:2 []
|│   │   │ Note| quote.bar:2 prefix:2 quote.bar:2 prefix:2 alert.note:2 alert.note.title:4 [10@313+4]
|│   │   │ noted| quote.bar:2 prefix:2 quote.bar:2 prefix:2 alert.note:2 text:5 [10@329+5]
|│   │ | quote.bar:2 prefix:2 quote.bar:2 []
|│   │   ─────| quote.bar:2 prefix:2 quote.bar:2 prefix:2 rule:5 [8@349*5]
|│   │ | quote.bar:2 prefix:2 quote.bar:2 []
|│   │   1. first| quote.bar:2 prefix:2 quote.bar:2 prefix:2 list.marker:3 text:5 [11@370+5]
|│   │   2. second| quote.bar:2 prefix:2 quote.bar:2 prefix:2 list.marker:3 text:6 [11@387+6]
|│   │      | quote.bar:2 prefix:2 quote.bar:2 prefix:5 []
|│   │      after| quote.bar:2 prefix:2 quote.bar:2 prefix:5 text:5 [11@419+5]
73b4a6b97b27cb66
";
