//! Guard (release 5, rows-share-their-prefixes): where one block ends and
//! another begins, in or out of the one before, each row has what its own
//! blocks draw before it, and nothing of the block above.

mod common;

use common::doc;
use pathlamp_layout::{
    Cell, Glyphs, Layout, LayoutOptions, layout, layout_blocks, layout_pieces, line_width,
    pieces_with_tables,
};

const WIDTHS: [usize; 4] = [10, 14, 24, 60];

/// A row: its text between bars, the class of each run, those beside each other
/// that are alike once, and the column of its first cell with a source.
fn row(laid: &Layout, index: usize) -> String {
    let line = &laid.lines[index];
    let text: String = line.runs.iter().map(|run| run.text.as_str()).collect();
    let mut classes: Vec<&str> = line.runs.iter().map(|run| run.class.as_str()).collect();
    classes.dedup();
    let width = line_width(line, &LayoutOptions::default());
    let at = |col: &usize| {
        laid.map
            .to_source(Cell {
                line: index,
                col: *col,
            })
            .is_some()
    };
    let first = (0..width).find(at);
    let first = first.map_or("none".to_owned(), |col| col.to_string());
    format!("|{text}| {} @{first}", classes.join(" "))
}

fn rows(md: &str, width: usize) -> Vec<String> {
    let laid = layout(&doc(md), width, &LayoutOptions::default(), Glyphs::Unicode);
    (0..laid.lines.len()).map(|i| row(&laid, i)).collect()
}

#[track_caller]
fn assert_rows(md: &str, width: usize, pinned: &str) {
    let found = rows(md, width).join("\n");
    println!("{found}");
    assert_eq!(found, pinned.trim_end());
}

const SIBLINGS: &str = "\
- a\\
  a2
  - b\\
    b2
    - c\\
      c2
  - d\\
    d2

  e\\
  e2
- f\\
  f2

out\\
out2
";

const LIST_AFTER_QUOTE: &str = "\
> q\\
> q2
>
> > r\\
> > r2
>
> s\\
> s2

- a\\
  a2
  > t\\
  > t2

  b\\
  b2
";

const TASKS_AND_NUMBERS: &str = "\
- [ ] a\\
  a2

  b\\
  b2
- [x] c\\
  c2

  9. d\\
     d2
  10. e\\
      e2
- # Head of many words here

  after\\
  it
";

const FOOTNOTE: &str = "\
> x[^1]\\
> x2

[^1]: t\\
    t2

    - u\\
      u2

y\\
y2
";

const TABLE_AND_FENCE: &str = "\
- a\\
  a2

  | h | i |
  |---|---|
  | 1 | 2 |

  > ```
  > code
  >
  > more
  > ```

  <!--

  x -->

  z\\
  z2

  > [!NOTE]
  > n\\
  > n2
";

#[test]
fn siblings_at_different_depths() {
    assert_rows(SIBLINGS, 60, PINNED_SIBLINGS);
}

#[test]
fn a_list_after_a_quote_and_a_quote_in_an_item() {
    assert_rows(LIST_AFTER_QUOTE, 60, PINNED_LIST_AFTER_QUOTE);
}

/// The first row of an item has its marker or its box alone, the next item
/// has its own, and a heading its `#`.
#[test]
fn an_item_after_an_item_with_a_box_a_number_or_a_heading() {
    assert_rows(TASKS_AND_NUMBERS, 24, PINNED_TASKS_AND_NUMBERS);
}

#[test]
fn a_footnote_after_a_quote_with_a_list_in_it() {
    assert_rows(FOOTNOTE, 60, PINNED_FOOTNOTE);
}

#[test]
fn a_table_a_fence_a_comment_and_an_alert_in_an_item() {
    assert_rows(TABLE_AND_FENCE, 60, PINNED_TABLE_AND_FENCE);
}

/// The rows kept from a layout before, whichever blocks they are of, are those
/// of a new one, also after a layout at another width.
#[test]
fn blocks_that_are_kept_beside_those_laid_out_again_at_any_width() {
    let options = LayoutOptions::default();
    let all = [
        SIBLINGS,
        LIST_AFTER_QUOTE,
        TASKS_AND_NUMBERS,
        FOOTNOTE,
        TABLE_AND_FENCE,
    ];
    let md = all.join("\n\n<!-- -->\n\n");
    let document = doc(&md);
    let count = document.blocks.len();
    assert!(count > 9, "{count} blocks");
    for width in WIDTHS.into_iter().chain(WIDTHS) {
        let fresh = layout(&document, width, &options, Glyphs::Unicode);
        for parity in 0..2 {
            let again = document.blocks.iter().skip(parity).step_by(2);
            let again: Vec<_> = again.map(|block| block.id.clone()).collect();
            let kept = layout_blocks(
                &document,
                width,
                &options,
                Glyphs::Unicode,
                Some(&fresh),
                &again,
            );
            assert_eq!(kept, fresh, "at {width}");
        }
        let pieces = pieces_with_tables(&document, width, &options, Glyphs::Unicode);
        let laid = |range, previous| {
            let glyphs = Glyphs::Unicode;
            layout_pieces(&document, &pieces, width, &options, glyphs, range, previous)
        };
        let half = 0..pieces.len() / 2;
        let slid = laid(0..pieces.len(), Some((laid(half.clone(), None), half)));
        assert_eq!(slid, fresh, "at {width}");
    }
}

const PINNED_SIBLINGS: &str = r"|• a| list.marker text @2
|  a2| prefix text @2
||  @none
|  ◦ b| prefix list.marker text @4
|    b2| prefix text @4
|    ▪ c| prefix list.marker text @6
|      c2| prefix text @6
|  ◦ d| prefix list.marker text @4
|    d2| prefix text @4
||  @none
|  e| prefix text @2
|  e2| prefix text @2
||  @none
|• f| list.marker text @2
|  f2| prefix text @2
||  @none
|out| text @0
|out2| text @0
";
const PINNED_LIST_AFTER_QUOTE: &str = r"|│ q| quote.bar text @2
|│ q2| quote.bar text @2
|│ | quote.bar @none
|│ │ r| quote.bar text @4
|│ │ r2| quote.bar text @4
|│ | quote.bar @none
|│ s| quote.bar text @2
|│ s2| quote.bar text @2
||  @none
|• a| list.marker text @2
|  a2| prefix text @2
||  @none
|  │ t| prefix quote.bar text @4
|  │ t2| prefix quote.bar text @4
||  @none
|  b| prefix text @2
|  b2| prefix text @2
";
const PINNED_TASKS_AND_NUMBERS: &str = r"|• ☐ a| list.marker list.task.todo text @4
|    a2| prefix text @4
||  @none
|  b| prefix text @2
|  b2| prefix text @2
||  @none
|• ☑ c| list.marker list.task.done text @4
|    c2| prefix text @4
||  @none
|   9. d| prefix list.marker text @6
|      d2| prefix text @6
|  10. e| prefix list.marker text @6
|      e2| prefix text @6
||  @none
|• # Head of many words| list.marker heading.1.prefix heading.1 @4
|    here| prefix heading.1 @4
||  @none
|  after| prefix text @2
|  it| prefix text @2
";
const PINNED_FOOTNOTE: &str = r"|│ x[^1]| quote.bar text footnote.ref @2
|│ x2| quote.bar text @2
||  @none
|t| text @0
|t2| text @0
|• u| list.marker text @2
|  u2| prefix text @2
||  @none
|y| text @0
|y2| text @0
";
const PINNED_TABLE_AND_FENCE: &str = r"|• a| list.marker text @2
|  a2| prefix text @2
||  @none
|   h │ i | prefix text table.border text @3
|  ───┼───| prefix table.border @none
|   1 │ 2 | prefix text table.border text @3
||  @none
|  │ ┌──────────────────────────────────────────────────────┐| prefix quote.bar code.frame @4
|  │ │ code                                                 │| prefix quote.bar code.frame code.block code.frame @6
|  │ │                                                      │| prefix quote.bar code.frame code.block code.frame @none
|  │ │ more                                                 │| prefix quote.bar code.frame code.block code.frame @6
|  │ └──────────────────────────────────────────────────────┘| prefix quote.bar code.frame @4
||  @none
|  <!--| prefix html.block @2
|  | prefix @none
|    x -->| prefix html.block @2
||  @none
|  z| prefix text @2
|  z2| prefix text @2
||  @none
|  │ Note| prefix alert.note alert.note.title @4
|  │ n| prefix alert.note text @4
|  │ n2| prefix alert.note text @4
";
