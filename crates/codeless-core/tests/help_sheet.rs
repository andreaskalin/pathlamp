//! The key sheet of the help, as a pure function of the bindings in
//! effect (`docs/decisions.md`, P43): grouping, the first key, the
//! columns, the budget and what a table cell shows.

use codeless_core::help::sheet::{
    BUDGET, Block, Bound, Labelled, MORE_BELOW, OTHER, Row, Sheet, Text, keys_of, profiles, sheet,
    table, title_line,
};
use codeless_model::{Block as DocBlock, BlockKind, Span, SpanKind};
use codeless_text::TextStore;

/// The label table of these tests: `(command, group, label)` in order.
const LABELS: [(&str, &str, &str); 9] = [
    ("scroll down", "move", "line down"),
    ("scroll up", "move", "line up"),
    ("page down", "move", "page down"),
    ("search", "search", "search forward"),
    ("next", "search", "next match"),
    ("toc", "panes", "table of contents"),
    ("heading next", "move", "next heading"),
    ("quit", "session", "quit"),
    ("filter", "search", "filter list"),
];

fn groups() -> Vec<(String, String)> {
    [
        ("move", "Move"),
        ("search", "Search"),
        ("links", "Links & history"),
        ("panes", "Panes"),
        ("session", "Session"),
    ]
    .map(|(name, title)| (name.to_owned(), title.to_owned()))
    .to_vec()
}

/// A binding of `context`, labelled as [`LABELS`] has its command.
fn held(context: &str, keys: &str, command: &str, origin: &str) -> Bound {
    Bound {
        keys: keys.into(),
        command: command.into(),
        origin: origin.into(),
        context: context.into(),
        labelled: LABELS
            .iter()
            .position(|(c, _, _)| *c == command)
            .map(|rank| Labelled {
                group: LABELS[rank].1.into(),
                label: LABELS[rank].2.into(),
                rank,
            }),
        summary: None,
    }
}

fn bound(keys: &str, command: &str, origin: &str) -> Bound {
    held("document", keys, command, origin)
}

/// The blocks of a sheet as `(title, [(key, text)])`.
fn shape(sheet: &Sheet) -> Vec<(String, Vec<(String, String)>)> {
    sheet
        .blocks
        .iter()
        .map(|block| {
            let rows = block
                .rows
                .iter()
                .map(|row| {
                    let text = match &row.text {
                        Text::Label(text) | Text::Summary(text) | Text::Command(text) => text,
                    };
                    (row.key.clone(), text.clone())
                })
                .collect();
            (block.title.clone(), rows)
        })
        .collect()
}

fn block(title: &str, rows: &[(&str, &str)]) -> (String, Vec<(String, String)>) {
    (
        title.to_owned(),
        rows.iter()
            .map(|(key, text)| ((*key).to_owned(), (*text).to_owned()))
            .collect(),
    )
}

#[test]
fn a_command_string_has_one_row_under_its_group_in_the_order_of_the_tables() {
    let bound = [
        bound("q", "quit", "base"),
        bound("t", "toc", "profile:vi"),
        bound("n", "next", "profile:vi"),
        bound("space", "page down", "profile:vi"),
        bound("k", "scroll up", "profile:vi"),
        bound("j", "scroll down", "profile:vi"),
        bound("/", "search", "profile:vi"),
    ];
    let sheet = sheet("document", &bound, &groups());
    assert_eq!(
        shape(&sheet),
        [
            block(
                "Move",
                &[("j", "line down"), ("k", "line up"), ("space", "page down")]
            ),
            block("Search", &[("/", "search forward"), ("n", "next match")]),
            block("Panes", &[("t", "table of contents")]),
            block("Session", &[("q", "quit")]),
        ],
        "no row for an alias, no block for a group without an entry"
    );
    assert!(!sheet.cut);
    assert!(matches!(sheet.blocks[0].rows[0].text, Text::Label(_)));
}

/// The key the sheet shows for a command with these bindings.
fn first(bindings: &[(&str, &str)]) -> String {
    let bound: Vec<Bound> = bindings
        .iter()
        .map(|(keys, origin)| bound(keys, "scroll down", origin))
        .collect();
    let sheet = sheet("document", &bound, &groups());
    assert_eq!(sheet.blocks[0].rows.len(), 1, "{sheet:?}");
    sheet.blocks[0].rows[0].key.clone()
}

#[test]
fn the_first_key_is_the_profiles_own_before_an_alias_of_the_base_layer() {
    assert_eq!(first(&[("down", "base"), ("j", "profile:vi")]), "j");
    assert_eq!(first(&[("j", "profile:vi"), ("down", "base")]), "j");
}

#[test]
fn the_first_key_is_the_users_whatever_else_runs_the_command() {
    assert_eq!(
        first(&[("j", "profile:vi"), ("ctrl-x j", "user"), ("down", "base")]),
        "ctrl-x j"
    );
}

#[test]
fn the_first_key_is_the_one_with_fewest_keys_then_one_without_a_modifier() {
    assert_eq!(first(&[("Z Z", "profile:vi"), ("q", "base")]), "q");
    assert_eq!(first(&[("ctrl-d", "profile:vi"), ("d", "profile:vi")]), "d");
    assert_eq!(first(&[("shift-left", "base"), (",", "base")]), ",");
    assert_eq!(
        first(&[("alt-v", "profile:emacs"), ("pgup", "base")]),
        "pgup"
    );
}

#[test]
fn among_equals_the_first_key_is_the_shorter_then_the_one_listed_first() {
    assert_eq!(
        first(&[("enter", "profile:less"), ("e", "profile:less")]),
        "e"
    );
    assert_eq!(first(&[("j", "profile:less"), ("e", "profile:less")]), "j");
}

#[test]
fn every_key_of_a_command_is_ranked_by_the_same_rule() {
    let bound = [
        held("document", "H", "back", "profile:vi"),
        held("help", "g ?", "back", "profile:vi"),
        held("help", "f1", "back", "base"),
        held("help", "q", "back", "base"),
        held("document", "j", "scroll down", "profile:vi"),
    ];
    assert_eq!(
        keys_of("help", &bound, "back"),
        ["q", "f1", "g ?", "H"],
        "the context's own keys before the ones it falls through to"
    );
    assert_eq!(keys_of("help", &bound, "nothing"), Vec::<String>::new());
}

#[test]
fn a_row_of_a_user_binding_says_so() {
    let bound = [
        bound("j", "scroll down", "profile:vi"),
        bound("z", "scroll down", "user"),
        bound("k", "scroll up", "profile:vi"),
    ];
    let rows = &sheet("document", &bound, &groups()).blocks[0].rows;
    assert_eq!(
        rows.iter().map(|r| r.user).collect::<Vec<_>>(),
        [true, false]
    );
}

#[test]
fn a_command_string_without_a_label_goes_under_other_with_its_summary_or_itself() {
    let mut described = bound("z", "config.get name=x", "user");
    described.summary = Some("Returns an option.".into());
    let bound = [
        bound("y", "no.such a=1", "user"),
        described,
        bound("j", "scroll down", "profile:vi"),
    ];
    let sheet = sheet("document", &bound, &groups());
    assert_eq!(
        shape(&sheet),
        [
            block("Move", &[("j", "line down")]),
            block(OTHER, &[("y", "no.such a=1"), ("z", "Returns an option.")]),
        ]
    );
    assert_eq!(
        sheet.blocks[1].rows[0].text,
        Text::Command("no.such a=1".into())
    );
    assert_eq!(
        sheet.blocks[1].rows[1].text,
        Text::Summary("Returns an option.".into())
    );
}

#[test]
fn the_keys_a_context_holds_itself_come_first_as_their_own_block() {
    let mut unlabelled = held("toc", "x", "toc.thing", "user");
    unlabelled.summary = Some("Does a thing.".into());
    let bound = [
        held("document", "] ]", "heading next", "profile:vi"),
        held("toc", "j", "heading next", "profile:vi"),
        held("toc", "f", "filter", "profile:vi"),
        unlabelled,
        held("document", "k", "scroll up", "profile:vi"),
        held("document", "q", "quit", "base"),
    ];
    assert_eq!(
        shape(&sheet("toc", &bound, &groups())),
        [
            block(
                "toc keys",
                &[
                    ("j", "next heading"),
                    ("f", "filter list"),
                    ("x", "Does a thing.")
                ]
            ),
            block("Move", &[("k", "line up")]),
            block("Session", &[("q", "quit")]),
        ],
        "a command the context binds itself is not listed again below"
    );
}

#[test]
fn the_document_context_has_no_block_of_its_own() {
    let bound = [bound("j", "scroll down", "profile:vi")];
    assert_eq!(
        shape(&sheet("document", &bound, &groups())),
        [block("Move", &[("j", "line down")])]
    );
}

/// `count` bindings of group `group`, each its own command string.
fn many(group: &str, count: usize, origin: &str) -> Vec<Bound> {
    (0..count)
        .map(|i| Bound {
            keys: format!("{group}{i}"),
            command: format!("{group}.command n={i}"),
            origin: origin.into(),
            context: "document".into(),
            labelled: Some(Labelled {
                group: group.into(),
                label: format!("{group} {i}"),
                rank: i,
            }),
            summary: None,
        })
        .collect()
}

fn sizes(sheet: &Sheet) -> Vec<(&str, usize)> {
    sheet
        .blocks
        .iter()
        .map(|b| (b.title.as_str(), b.rows.len()))
        .collect()
}

#[test]
fn a_sheet_of_the_budget_or_less_is_whole() {
    let bound = [
        many("move", BUDGET - 10, "base"),
        many("search", 6, "base"),
        many("session", 4, "base"),
    ]
    .concat();
    let sheet = sheet("document", &bound, &groups());
    assert_eq!(
        sizes(&sheet),
        [("Move", BUDGET - 10), ("Search", 6), ("Session", 4)]
    );
    assert!(!sheet.cut);
}

#[test]
fn a_sheet_over_the_budget_shows_whole_groups_in_order_up_to_it() {
    let bound = [
        many("session", 4, "base"),
        many("move", BUDGET - 10, "base"),
        many("search", 6, "base"),
        many("panes", 5, "base"),
    ]
    .concat();
    let sheet = sheet("document", &bound, &groups());
    assert_eq!(
        sizes(&sheet),
        [("Move", BUDGET - 10), ("Search", 6)],
        "no part of a group, and no later group that would have fitted"
    );
    assert!(sheet.cut);
}

#[test]
fn the_rows_of_user_bindings_are_never_cut() {
    let mut bound = [
        many("move", BUDGET, "base"),
        many("search", 6, "base"),
        many("session", 4, "base"),
    ]
    .concat();
    bound[BUDGET + 2].origin = "user".into();
    let mut other = held("document", "z", "no.such", "user");
    other.summary = None;
    bound.push(other);
    let sheet = sheet("document", &bound, &groups());
    assert_eq!(sizes(&sheet), [("Move", BUDGET), ("Search", 1), (OTHER, 1)]);
    assert_eq!(sheet.blocks[1].rows[0].key, "search2");
    assert!(sheet.cut);
}

#[test]
fn a_sheet_over_the_budget_that_loses_no_row_is_not_cut() {
    let bound = [many("move", BUDGET, "base"), many("search", 3, "user")].concat();
    let sheet = sheet("document", &bound, &groups());
    assert_eq!(sizes(&sheet), [("Move", BUDGET), ("Search", 3)]);
    assert!(!sheet.cut);
}

#[test]
fn the_keys_of_the_context_count_towards_the_budget_and_are_kept() {
    let mut own = many("panes", 7, "base");
    for b in &mut own {
        b.context = "toc".into();
    }
    let bound = [
        own,
        many("move", BUDGET - 10, "base"),
        many("search", 6, "base"),
    ]
    .concat();
    let sheet = sheet("toc", &bound, &groups());
    assert_eq!(sizes(&sheet), [("toc keys", 7), ("Move", BUDGET - 10)]);
    assert!(sheet.cut);
}

#[test]
fn the_profiles_are_the_ones_the_bindings_come_from() {
    let bound = [
        bound("j", "scroll down", "profile:vi"),
        bound("q", "quit", "base"),
        bound("z", "next", "user"),
        bound("k", "scroll up", "profile:vi"),
    ];
    assert_eq!(profiles(&bound), ["vi"]);
    assert_eq!(profiles(&bound[1..3]), Vec::<String>::new());
}

#[test]
fn the_title_line_names_the_context_the_profiles_and_the_keys_to_leave_and_to_read_on() {
    assert_eq!(
        title_line(
            "toc",
            &["vi".to_owned()],
            &["q", "f1", "g ?", "H"].map(str::to_owned),
            Some("space")
        ),
        "**Keys: toc, vi** · `q`, `f1` or `g ?`: back · `space`: all keys"
    );
    assert_eq!(
        title_line("dir", &[], &["q", "f1"].map(str::to_owned), None),
        "**Keys: dir** · `q` or `f1`: back"
    );
    assert_eq!(
        title_line("document", &[], &["q".to_owned()], None),
        "**Keys: document** · `q`: back"
    );
    assert_eq!(
        title_line("document", &["less".to_owned()], &[], Some("`")),
        "**Keys: document, less** · `` ` ``: all keys"
    );
}

fn rows(title: &str, keys: &[&str]) -> Block {
    Block {
        title: title.into(),
        rows: keys
            .iter()
            .map(|key| Row {
                key: (*key).into(),
                text: Text::Label(format!("does {key}")),
                user: false,
                context: "document".into(),
                command: format!("do {key}"),
            })
            .collect(),
    }
}

fn three_blocks() -> Sheet {
    Sheet {
        blocks: vec![
            rows("Move", &["j", "k", "d"]),
            rows("Search", &["/"]),
            rows("Panes", &["t", "w"]),
        ],
        cut: false,
    }
}

#[test]
fn one_column_is_a_table_of_two_columns_with_the_titles_as_strong_cells() {
    assert_eq!(
        table(&three_blocks(), 1, &|_| None),
        "| | **Move** |\n\
         |---|---|\n\
         | `j` | does j |\n\
         | `k` | does k |\n\
         | `d` | does d |\n\
         | | **Search** |\n\
         | `/` | does / |\n\
         | | **Panes** |\n\
         | `t` | does t |\n\
         | `w` | does w |\n"
    );
}

#[test]
fn columns_stand_side_by_side_filled_top_to_bottom_with_no_block_split() {
    assert_eq!(
        table(&three_blocks(), 2, &|_| None),
        "| | **Move** | | **Search** |\n\
         |---|---|---|---|\n\
         | `j` | does j | `/` | does / |\n\
         | `k` | does k | | **Panes** |\n\
         | `d` | does d | `t` | does t |\n\
         | | | `w` | does w |\n"
    );
    assert_eq!(
        table(&three_blocks(), 3, &|_| None),
        "| | **Move** | | **Search** | | **Panes** |\n\
         |---|---|---|---|---|---|\n\
         | `j` | does j | `/` | does / | `t` | does t |\n\
         | `k` | does k | | | `w` | does w |\n\
         | `d` | does d | | | | |\n"
    );
    assert_eq!(
        table(&three_blocks(), 4, &|_| None),
        table(&three_blocks(), 3, &|_| None),
        "no more columns than there are blocks"
    );
}

#[test]
fn the_columns_are_as_low_as_whole_blocks_allow() {
    let sheet = Sheet {
        blocks: vec![
            rows("A", &["1", "2", "3", "4", "5"]),
            rows("B", &["6"]),
            rows("C", &["7", "8"]),
            rows("D", &["9"]),
            rows("E", &["10", "11"]),
        ],
        cut: false,
    };
    // 16 cells in 3 columns: 6, 5 and 5.
    assert_eq!(table(&sheet, 3, &|_| None).lines().count(), 6 + 1);
    assert_eq!(table(&sheet, 2, &|_| None).lines().count(), 8 + 1);
}

/// The cells of the table `markdown` is, read down each pair of columns
/// in turn, empty pairs left out: `(key cell, text cell)` as text.
fn column_major(markdown: &str) -> Vec<(String, String)> {
    let document = codeless_markdown::parse("t", TextStore::from_bytes(markdown.as_bytes()));
    let table = tables(&document.blocks).remove(0);
    let pairs = table.rows[0].len() / 2;
    let mut out = Vec::new();
    for pair in 0..pairs {
        for row in &table.rows {
            let cell = |i: usize| row.get(i).map(|spans| plain(spans)).unwrap_or_default();
            let (key, text) = (cell(2 * pair), cell(2 * pair + 1));
            if !(key.is_empty() && text.is_empty()) {
                out.push((key, text));
            }
        }
    }
    out
}

fn tables(blocks: &[DocBlock]) -> Vec<&DocBlock> {
    blocks
        .iter()
        .filter(|b| matches!(b.kind, BlockKind::Table { .. }))
        .collect()
}

fn plain(spans: &[Span]) -> String {
    spans
        .iter()
        .map(|span| {
            if span.children.is_empty() {
                span.text.clone()
            } else {
                plain(&span.children)
            }
        })
        .collect()
}

#[test]
fn every_number_of_columns_holds_the_same_entries_in_the_same_order() {
    let bound = [
        many("move", 17, "base"),
        many("search", 5, "base"),
        many("links", 6, "base"),
        many("panes", 5, "base"),
        many("session", 4, "base"),
    ]
    .concat();
    let sheet = sheet("document", &bound, &groups());
    let one = column_major(&table(&sheet, 1, &|_| None));
    assert_eq!(one.len(), 37 + 5);
    assert_eq!(one[0], (String::new(), "Move".to_owned()));
    assert_eq!(one[1], ("move0".to_owned(), "move 0".to_owned()));
    assert_eq!(one[18], (String::new(), "Search".to_owned()));
    for columns in 2..=4 {
        let markdown = table(&sheet, columns, &|_| None);
        assert_eq!(column_major(&markdown), one, "{columns} columns");
        let pairs = markdown.lines().next().unwrap().matches('|').count() / 2;
        assert!((2..=columns).contains(&pairs), "{columns} columns: {pairs}");
    }
}

#[test]
fn a_cut_sheet_says_under_the_table_that_the_rest_is_below() {
    let mut sheet = three_blocks();
    assert!(!table(&sheet, 2, &|_| None).contains(MORE_BELOW));
    sheet.cut = true;
    let markdown = table(&sheet, 2, &|_| None);
    assert!(
        markdown.ends_with(&format!("| | | `w` | does w |\n\n{MORE_BELOW}\n")),
        "{markdown}"
    );
}

#[test]
fn a_sheet_without_a_row_is_no_table() {
    assert_eq!(table(&Sheet::default(), 3, &|_| None), "");
}

/// Every span of `kind` in the cells of the table `markdown` is.
fn cell_spans(markdown: &str, kind: SpanKind) -> Vec<String> {
    fn of(spans: &[Span], kind: SpanKind, out: &mut Vec<String>) {
        for span in spans {
            if span.kind == kind {
                out.push(plain(std::slice::from_ref(span)));
            }
            of(&span.children, kind, out);
        }
    }
    let document = codeless_markdown::parse("t", TextStore::from_bytes(markdown.as_bytes()));
    let mut out = Vec::new();
    for table in tables(&document.blocks) {
        for cell in table.rows.iter().flatten() {
            of(cell, kind, &mut out);
        }
    }
    out
}

/// How many cells the table row `line` has: its pipes that no
/// backslash escapes, less one.
fn cells_of(line: &str) -> usize {
    let mut pipes = 0;
    let mut escaped = false;
    for c in line.chars() {
        match c {
            '|' if !escaped => pipes += 1,
            '\\' => {
                escaped = !escaped;
                continue;
            }
            _ => {}
        }
        escaped = false;
    }
    pipes - 1
}

#[test]
fn markdown_in_a_key_or_a_command_string_shows_literally_in_its_cell() {
    let keys = [
        "|", "`", "| |", "` `", "*", "_", "[", "<", "\\", "\\|", "a|b`c",
    ];
    let commands = ["x.y a=|b|", "x.y a=`b` *c* _d_ [e](f) <g>", "|", "\\|"];
    let mut bound: Vec<Bound> = keys
        .iter()
        .enumerate()
        .map(|(i, key)| bound(key, &format!("k.{i}"), "user"))
        .collect();
    for (i, command) in commands.iter().enumerate() {
        bound.push(self::bound(&format!("f{i}"), command, "user"));
    }
    let sheet = sheet("document", &bound, &groups());
    for columns in [1, 3] {
        let markdown = table(&sheet, columns, &|_| None);
        let code = cell_spans(&markdown, SpanKind::Code);
        let cells = column_major(&markdown);
        for shown in keys.iter().chain(&commands) {
            // A backslash before a pipe cannot stand in a code span in
            // a cell: that text is shown as plain text.
            let found = if shown.contains("\\|") {
                cells
                    .iter()
                    .any(|(key, text)| key == shown || text == shown)
            } else {
                code.iter().any(|c| c == shown)
            };
            assert!(found, "{shown:?} in {code:?} of {cells:?}\n{markdown}");
        }
        for kind in [SpanKind::Emphasis, SpanKind::Link, SpanKind::Image] {
            assert_eq!(cell_spans(&markdown, kind), Vec::<String>::new());
        }
        assert_eq!(cell_spans(&markdown, SpanKind::Strong), [OTHER]);
        assert_eq!(
            markdown.lines().count(),
            2 + 15,
            "one block, a row per binding: {markdown}"
        );
        for line in markdown.lines() {
            assert_eq!(cells_of(line), 2, "a pipe starts no cell: {line}");
        }
    }
}

#[test]
fn a_pipe_in_a_summary_stays_in_its_cell() {
    let mut described = bound("z", "x.y", "user");
    described.summary = Some("Reads `a|b` or c | d.".into());
    let markdown = table(&sheet("document", &[described], &groups()), 1, &|_| None);
    let cells = column_major(&markdown);
    assert_eq!(
        cells,
        [
            (String::new(), OTHER.to_owned()),
            ("z".to_owned(), "Reads a|b or c | d.".to_owned())
        ]
    );
}

#[test]
fn a_control_or_bidi_character_of_a_binding_never_reaches_the_table() {
    let bound = [bound(
        "z",
        "x.y a=\u{1b}[31mred\nline\u{202e}two\u{7}",
        "user",
    )];
    let markdown = table(&sheet("document", &bound, &groups()), 2, &|_| None);
    for bad in ['\u{1b}', '\u{202e}', '\u{7}', '\u{9b}'] {
        assert!(!markdown.contains(bad), "{bad:?}");
    }
    assert_eq!(markdown.lines().count(), 3, "one row: {markdown}");
}

#[test]
fn a_key_with_a_line_is_a_link_to_it_whose_text_is_the_key_as_a_code_span() {
    let markdown = table(&three_blocks(), 1, &|row| {
        (row.key != "k").then(|| 10 + row.key.len() + usize::from(row.key == "d"))
    });
    assert!(
        markdown.contains("| [`j`](#L11) | does j |\n"),
        "{markdown}"
    );
    assert!(markdown.contains("| `k` | does k |\n"), "{markdown}");
    assert!(
        markdown.contains("| [`d`](#L12) | does d |\n"),
        "{markdown}"
    );
    assert!(
        markdown.contains("| | **Move** |\n"),
        "titles are not links"
    );
}

#[test]
fn the_line_is_asked_for_by_the_command_string_and_the_context_of_the_row() {
    let bound = [
        held("toc", "t", "toc", "base"),
        bound("j", "scroll down", "profile:vi"),
    ];
    let sheet = sheet("toc", &bound, &groups());
    let asked = std::cell::RefCell::new(Vec::new());
    table(&sheet, 1, &|row| {
        asked
            .borrow_mut()
            .push((row.context.clone(), row.command.clone()));
        None
    });
    let mut asked = asked.into_inner();
    asked.sort();
    assert_eq!(
        asked,
        [
            ("document".to_owned(), "scroll down".to_owned()),
            ("toc".to_owned(), "toc".to_owned())
        ]
    );
}

#[test]
fn a_link_does_not_change_the_number_of_lines_of_the_table() {
    let plain = table(&three_blocks(), 2, &|_| None);
    let linked = table(&three_blocks(), 2, &|_| Some(99));
    assert_eq!(plain.lines().count(), linked.lines().count());
}

#[test]
fn markdown_in_a_linked_key_still_shows_literally() {
    let bound = [
        bound("|", "scroll down", "base"),
        bound("\\|", "scroll up", "base"),
    ];
    let markdown = table(&sheet("document", &bound, &groups()), 1, &|_| Some(5));
    let keys = cell_spans(&markdown, SpanKind::Link);
    assert_eq!(keys, ["|", "\\|"], "{markdown}");
}
