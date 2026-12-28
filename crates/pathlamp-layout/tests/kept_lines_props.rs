//! A layout made with the window before it is the one made without (release
//! 5, kept-lines-are-moved): lines, position map, tables and blocks of code,
//! however the two windows lie to each other. Over random markdown of blocks
//! of every kind, whole and cut; `pieces_props` has it for source lines that
//! are cut, and `table_pieces_props` the lines and tables of long tables of
//! every stage.

mod common;
mod picture_common;

use common::doc;
use pathlamp_layout::{
    BlockMode, Glyphs, Layout, LayoutOptions, Pieces, layout_pieces, pieces_with_tables,
};
use pathlamp_model::{BlockKind, Document};
use picture_common::{sized, spans};
use proptest::prelude::*;
use proptest::sample::Index;
use proptest::strategy::ValueTree;
use proptest::test_runner::{Config, RngAlgorithm, TestRng, TestRunner};
use std::collections::BTreeMap;
use std::ops::Range;

/// Blocks as they are written, some with others inside, and some that show
/// nothing or are laid out as their source.
const BLOCKS: [&str; 16] = [
    "# A *heading* with $x$\n",
    "Some words with a [link *in* it](u), `code`, $x^2$ and **bold** text, long enough to wrap.\n",
    "above\n$$a$$\nbelow $y$ 日本 smörgås\n",
    "$$\nx^2\n= y\n$$\n",
    "```rust\nfn a() {\n\tlet long = \"a line that is wider than a narrow window is\";\n}\n```\n",
    "```\none\n```\n",
    "    indented code\n",
    "- item\n  ```\n  code in a list\n  ```\n- | a | b |\n  |---|---|\n  | c | d |\n",
    "1. one\n   - [ ] a task\n\n     second paragraph\n2. two\n",
    "> quoted\n>\n> ```sh\n> ls\n> ```\n>\n> | q |\n> |---|\n> | [r](s) |\n",
    "> [!NOTE]\n> an alert\n",
    "| a | b |\n|---|--:|\n| `c` | [d](e) |\n| more words in a cell | $z$ |\n",
    "| first column | second column | third column | fourth | fifth |\n|---|---|---|---|---|\n\
     | wide words here | others over there | and yet some more | x | y |\n",
    "---\n",
    "<div>\nhtml\n</div>\n",
    "[unused]: http://a.b\n",
];

/// A table that is cut: its rows are more than two pieces hold.
fn long_table() -> String {
    let row = |i| format!("| r{i} | some | [l{i}](u) | `x` |\n");
    let rows: String = (0..300).map(row).collect();
    format!("| a | b | c | d |\n|---|---|---|---|\n{rows}")
}

#[derive(Debug, Clone)]
struct Case {
    md: String,
    width: usize,
    glyphs: Glyphs,
    numbers: bool,
    pictures: bool,
    /// The mode of every table and block of code at the top level.
    mode: Option<BlockMode>,
}

fn any_case() -> impl Strategy<Value = Case> {
    let block = prop_oneof![
        12 => prop::sample::select(BLOCKS.to_vec()).prop_map(str::to_owned),
        1 => Just(long_table()),
    ];
    let glyphs = prop::sample::select(vec![Glyphs::Unicode, Glyphs::Basic, Glyphs::Ascii]);
    let mode = prop::sample::select(vec![None, Some(BlockMode::Wrap), Some(BlockMode::Scroll)]);
    let switches = (any::<bool>(), any::<bool>(), mode);
    let blocks = prop::collection::vec(block, 1..16);
    (blocks, 12usize..90, glyphs, switches).prop_map(
        |(blocks, width, glyphs, (numbers, pictures, mode))| Case {
            md: blocks.join("\n"),
            width,
            glyphs,
            numbers,
            pictures,
            mode,
        },
    )
}

/// A case ready to be laid out.
struct Ready {
    document: Document,
    options: LayoutOptions,
    pieces: Pieces,
    width: usize,
    glyphs: Glyphs,
}

impl Ready {
    fn new(case: &Case) -> Ready {
        let document = doc(&case.md);
        let mut options = LayoutOptions {
            code_line_numbers: case.numbers,
            ..LayoutOptions::default()
        };
        if case.pictures {
            let formulas = spans(&document).into_iter();
            options.drawings = formulas.map(|(id, _)| (id, sized(3, 1))).collect();
        }
        if let Some(mode) = case.mode {
            let fitted = document.blocks.iter().filter(|block| {
                let kind = &block.kind;
                matches!(kind, BlockKind::Table { .. } | BlockKind::Code { .. })
            });
            options.block_modes = fitted.map(|block| (block.id.clone(), mode)).collect();
        }
        let (width, glyphs) = (case.width, case.glyphs);
        let pieces = pieces_with_tables(&document, width, &options, glyphs);
        Ready {
            document,
            options,
            pieces,
            width,
            glyphs,
        }
    }

    fn lay(&self, window: Range<usize>, previous: Option<(Layout, Range<usize>)>) -> Layout {
        let (d, w, g) = (&self.document, self.width, self.glyphs);
        layout_pieces(d, &self.pieces, w, &self.options, g, window, previous)
    }
}

/// How a window of `count` pieces lies to the one before it, for each way
/// there is; the places in it come from `at`.
fn overlaps(count: usize, at: &[Index; 4]) -> Vec<(&'static str, Range<usize>, Range<usize>)> {
    let mut at = at.map(|at| at.index(count + 1));
    at.sort_unstable();
    let [a, b, c, d] = at;
    vec![
        ("none, further on", a..b, c..d),
        ("none, further back", c..d, a..b),
        ("side by side", a..b, b..d),
        ("all", a..d, a..d),
        ("at the start", b..d, a..c),
        ("at the end", a..c, b..d),
        ("in the middle", b..c, a..d),
        ("a range within the old one", a..d, b..c),
        ("the start of the old one", a..d, a..c),
        ("the end of the old one", a..d, b..d),
        ("nothing asked for", a..d, b..b),
        ("nothing held", b..b, a..d),
        // Both are cut at the last piece.
        ("past the last piece", a..count + 2, b..count + 3),
    ]
}

/// The parts of a layout, so that a failure says which differs.
fn assert_same(got: &Layout, want: &Layout, what: &str) -> Result<(), TestCaseError> {
    prop_assert_eq!(&got.lines, &want.lines, "the lines, {}", what);
    prop_assert_eq!(&got.tables, &want.tables, "the tables, {}", what);
    prop_assert_eq!(&got.code_blocks, &want.code_blocks, "the code, {}", what);
    prop_assert!(got.map == want.map, "the position map, {}", what);
    prop_assert!(got == want, "the layout, {}", what);
    Ok(())
}

/// 64 cases, unless `PROPTEST_CASES` says otherwise.
fn config() -> ProptestConfig {
    let set = std::env::var("PROPTEST_CASES").ok();
    ProptestConfig::with_cases(set.and_then(|set| set.parse().ok()).unwrap_or(64))
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn a_layout_with_the_window_before_is_the_one_without(
        case in any_case(),
        at in any::<[Index; 4]>(),
    ) {
        let ready = Ready::new(&case);
        for (how, before, after) in overlaps(ready.pieces.len(), &at) {
            let what = format!("{how}: {after:?} after {before:?}");
            let previous = ready.lay(before.clone(), None);
            let laid = ready.lay(after.clone(), Some((previous, before)));
            assert_same(&laid, &ready.lay(after, None), &what)?;
        }
    }

    /// Each window has lines that came through some windows before it.
    #[test]
    fn a_walk_of_windows_ends_in_the_layout_without_them(
        case in any_case(),
        windows in prop::collection::vec(any::<(Index, Index)>(), 2..12),
    ) {
        let ready = Ready::new(&case);
        let count = ready.pieces.len();
        let mut held: Option<(Layout, Range<usize>)> = None;
        for (a, b) in windows {
            let (a, b) = (a.index(count + 1), b.index(count + 1));
            let window = a.min(b)..a.max(b);
            let before = held.as_ref().map(|(_, window)| window.clone());
            let laid = ready.lay(window.clone(), held.take());
            let what = format!("{window:?} after {before:?}");
            assert_same(&laid, &ready.lay(window.clone(), None), &what)?;
            held = Some((laid, window));
        }
    }
}

/// Over cases of a fixed seed, drawn as the properties draw theirs: a window
/// in the middle keeps what is hard to keep.
#[test]
fn the_random_documents_have_what_is_kept() {
    const CASES: usize = 100;
    let rng = TestRng::deterministic_rng(RngAlgorithm::ChaCha);
    let mut runner = TestRunner::new_with_rng(Config::default(), rng);
    let mut reached: BTreeMap<&str, usize> = BTreeMap::new();
    for _ in 0..CASES {
        let ready = Ready::new(&any_case().new_tree(&mut runner).unwrap().current());
        let count = ready.pieces.len();
        let laid = ready.lay(count / 4..count - count / 4, None);
        let nested = |id: &String| id.contains('.');
        let runs = || laid.lines.iter().flat_map(|line| &line.runs);
        let kinds = [
            ("a cut table", count > ready.document.blocks.len()),
            ("a table", !laid.tables.is_empty()),
            ("tables", laid.tables.len() > 1),
            (
                "a table in another block",
                laid.tables.iter().any(|t| nested(&t.block)),
            ),
            (
                "a frozen table",
                laid.tables.iter().any(|t| t.frozen.is_some()),
            ),
            ("numbered code", !laid.code_blocks.is_empty()),
            (
                "code in another block",
                laid.code_blocks.iter().any(|c| nested(&c.block)),
            ),
            ("a link", runs().any(|run| run.link.is_some())),
            ("a formula", runs().any(|run| run.class.contains("math"))),
            (
                "a picture in a line",
                laid.lines.iter().any(|line| !line.inline.is_empty()),
            ),
            (
                "a picture's room",
                laid.lines.iter().any(|line| line.picture.is_some()),
            ),
        ];
        for (kind, is) in kinds {
            *reached.entry(kind).or_default() += usize::from(is);
        }
    }
    println!("of {CASES} documents: {reached:?}");
    assert!(reached.values().all(|&times| times >= 5), "{reached:?}");
}
