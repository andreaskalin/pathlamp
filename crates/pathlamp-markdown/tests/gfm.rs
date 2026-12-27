//! GitHub-flavoured extras: tables, task items, alerts, footnote
//! definitions and front matter.

mod common;

use common::{plain_text, verify_table};
use pathlamp_markdown::parse;
use pathlamp_model::{AlertKind, Alignment, Block, BlockKind, Document, LinkKind, SpanKind};
use pathlamp_text::TextStore;

fn parse_str(s: &str) -> Document {
    let doc = parse("t.md", TextStore::from_bytes(s.as_bytes()));
    assert!(!doc.parse_failed, "{s:?}");
    doc
}

fn fixture() -> Document {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/markdown/gfm.md"
    );
    parse(
        "gfm.md",
        TextStore::from_bytes(&std::fs::read(path).unwrap()),
    )
}

fn source<'a>(doc: &'a Document, b: &Block) -> &'a str {
    &doc.text.text()[b.source.start.offset..b.source.end.offset]
}

/// Every block of `bs`, depth first.
fn all<'a>(bs: &'a [Block], out: &mut Vec<&'a Block>) {
    for b in bs {
        out.push(b);
        all(&b.children, out);
    }
}

fn blocks_where(doc: &Document, f: impl Fn(&BlockKind) -> bool) -> Vec<&Block> {
    let mut v = Vec::new();
    all(&doc.blocks, &mut v);
    v.retain(|b| f(&b.kind));
    v
}

fn tables(doc: &Document) -> Vec<&Block> {
    blocks_where(doc, |k| matches!(k, BlockKind::Table { .. }))
}

fn cell_texts(table: &Block) -> Vec<Vec<String>> {
    table
        .rows
        .iter()
        .map(|r| r.iter().map(|c| plain_text(c)).collect())
        .collect()
}

// Tables

#[test]
fn table_alignments_come_from_the_delimiter_row() {
    let doc = fixture();
    let t = tables(&doc)[0];
    let BlockKind::Table { alignments, .. } = &t.kind else {
        unreachable!()
    };
    assert_eq!(
        alignments,
        &[
            Alignment::Left,
            Alignment::Center,
            Alignment::Right,
            Alignment::None
        ]
    );
}

#[test]
fn table_rows_are_header_first_then_body_with_inline_spans() {
    let doc = fixture();
    let t = tables(&doc)[0];
    assert_eq!(
        cell_texts(t),
        [
            ["Left", "Centre", "Right", "Plain"],
            ["a", "b", "c", "link"],
            ["x | y", "2", "p | q", "alt"],
        ]
    );
    let body = &t.rows[1];
    assert_eq!(body[1][0].kind, SpanKind::Emphasis);
    assert_eq!(body[2][0].kind, SpanKind::Code);
    assert_eq!(body[3][0].kind, SpanKind::Link);
    assert_eq!(t.rows[2][3][0].kind, SpanKind::Image);
    assert!(t.spans.is_empty() && t.children.is_empty());
}

#[test]
fn table_cell_links_are_found_and_numbered() {
    let doc = fixture();
    let links: Vec<_> = doc.links().collect();
    let l = links
        .iter()
        .find(|l| l.target == "https://example.com")
        .expect("link in a cell");
    assert_eq!(l.kind, LinkKind::Explicit);
    let ids: std::collections::HashSet<_> = links.iter().map(|l| &l.id).collect();
    assert_eq!(ids.len(), links.len());
}

#[test]
fn table_cell_ranges_are_exact() {
    let doc = fixture();
    for t in tables(&doc) {
        verify_table(&doc, t).unwrap();
    }
}

#[test]
fn table_short_row_gets_an_empty_cell_and_ranges_stay_exact() {
    let doc = parse_str("| a | b |\n|---|---|\n| only |\n");
    let t = tables(&doc)[0];
    assert_eq!(cell_texts(t), [["a", "b"], ["only", ""]]);
    verify_table(&doc, t).unwrap();
}

#[test]
fn table_in_a_quote_has_exact_cells() {
    let doc = parse_str("> | a | `b` |\n> |---|---|\n> | *c* | d |\n");
    let t = tables(&doc)[0];
    assert_eq!(cell_texts(t), [["a", "b"], ["c", "d"]]);
    verify_table(&doc, t).unwrap();
}

#[test]
fn table_natural_width_is_the_widest_cell_per_column() {
    let doc = fixture();
    let widths = |t: &Block| match &t.kind {
        BlockKind::Table { widths, .. } => widths.clone(),
        _ => unreachable!(),
    };
    // Rendered cell text: `x | y` and `p | q` are five columns.
    assert_eq!(widths(tables(&doc)[0]), [5, 6, 5, 5]);
}

#[test]
fn table_width_counts_wide_characters_as_two_columns() {
    let doc = fixture();
    let BlockKind::Table { widths, .. } = &tables(&doc)[1].kind else {
        unreachable!()
    };
    // 日本語 and テスト are six columns; 🎉 is two.
    assert_eq!(widths, &[6, 6]);
    let doc = parse_str("| 日本 | a |\n|--|--|\n| x | 日本語日本語 |\n");
    let BlockKind::Table { widths, .. } = &tables(&doc)[0].kind else {
        unreachable!()
    };
    assert_eq!(widths, &[4, 12]);
}

// Task items

#[test]
fn task_items_are_checked_or_unchecked_and_plain_items_have_none() {
    let doc = fixture();
    let items = blocks_where(&doc, |k| matches!(k, BlockKind::Item { .. }));
    let tasks: Vec<_> = items
        .iter()
        .map(|b| match b.kind {
            BlockKind::Item { task } => task,
            _ => unreachable!(),
        })
        .collect();
    assert_eq!(tasks, [Some(true), Some(true), Some(false), None]);
}

#[test]
fn task_marker_is_not_part_of_the_item_text() {
    let doc = parse_str("- [x] done\n- [ ] todo *now*\n");
    let items = blocks_where(&doc, |k| matches!(k, BlockKind::Item { .. }));
    assert_eq!(source(&doc, items[0]), "- [x] done");
    let p = &items[0].children[0];
    assert_eq!(source(&doc, p), "done");
    assert_eq!(plain_text(&p.spans), "done");
    let p = &items[1].children[0];
    assert_eq!(source(&doc, p), "todo *now*");
    assert_eq!(plain_text(&p.spans), "todo now");
}

// Alerts

#[test]
fn every_alert_kind_parses_in_any_case() {
    for (marker, kind) in [
        ("NOTE", AlertKind::Note),
        ("note", AlertKind::Note),
        ("TIP", AlertKind::Tip),
        ("Important", AlertKind::Important),
        ("WARNING", AlertKind::Warning),
        ("caution", AlertKind::Caution),
    ] {
        let doc = parse_str(&format!("> [!{marker}]\n> body\n"));
        assert_eq!(
            doc.blocks[0].kind,
            BlockKind::Alert { alert: kind },
            "{marker}"
        );
    }
}

#[test]
fn alert_title_line_is_not_paragraph_text() {
    let doc = parse_str("> [!NOTE]\n> The body.\n");
    let alert = &doc.blocks[0];
    assert_eq!(source(&doc, alert), "> [!NOTE]\n> The body.");
    assert_eq!(alert.children.len(), 1);
    assert_eq!(plain_text(&alert.children[0].spans), "The body.");
    let doc = parse_str("> [!TIP] Custom title\n> Body.\n");
    assert_eq!(plain_text(&doc.blocks[0].children[0].spans), "Body.");
}

#[test]
fn alerts_of_the_fixture_are_five_kinds_in_order() {
    let doc = fixture();
    let kinds: Vec<_> = blocks_where(&doc, |k| matches!(k, BlockKind::Alert { .. }))
        .iter()
        .map(|b| b.kind.clone())
        .collect();
    let alert = |alert| BlockKind::Alert { alert };
    assert_eq!(
        kinds,
        [
            alert(AlertKind::Note),
            alert(AlertKind::Tip),
            alert(AlertKind::Important),
            alert(AlertKind::Warning),
            alert(AlertKind::Caution),
        ]
    );
}

// Footnotes

#[test]
fn footnote_label_equals_the_reference_link_target() {
    let doc = fixture();
    let labels: Vec<_> = blocks_where(&doc, |k| matches!(k, BlockKind::Footnote { .. }))
        .iter()
        .map(|b| match &b.kind {
            BlockKind::Footnote { label } => label.clone(),
            _ => unreachable!(),
        })
        .collect();
    assert_eq!(labels, ["1", "note"]);
    let targets: Vec<_> = doc
        .links()
        .filter(|l| l.kind == LinkKind::Footnote)
        .map(|l| l.target.clone())
        .collect();
    assert_eq!(targets, ["1", "note"]);
}

#[test]
fn footnote_label_matches_the_reference_after_normalisation() {
    let doc = parse_str("a[^ab]\n\n[^AB]: text\n");
    let target = doc
        .links()
        .find(|l| l.kind == LinkKind::Footnote)
        .expect("reference")
        .target
        .clone();
    let fns = blocks_where(&doc, |k| matches!(k, BlockKind::Footnote { .. }));
    assert_eq!(fns[0].kind, BlockKind::Footnote { label: target });
}

#[test]
fn footnote_definition_keeps_its_child_blocks() {
    let doc = fixture();
    let f = blocks_where(&doc, |k| matches!(k, BlockKind::Footnote { .. }))[0];
    assert_eq!(f.children.len(), 2);
    assert_eq!(plain_text(&f.children[1].spans), "With a second paragraph.");
}

// Front matter

#[test]
fn front_matter_is_a_range_and_not_a_block() {
    let doc = fixture();
    let fm = doc.front_matter.expect("front matter");
    assert_eq!(
        &doc.text.text()[fm.start.offset..fm.end.offset],
        "---\ntitle: GFM sample\ntags: [a, b]\n---"
    );
    assert_eq!((fm.start.line, fm.start.col), (1, 1));
    assert_eq!(fm.end.line, 4);
    let h = &doc.blocks[0];
    assert_eq!(h.kind, BlockKind::Heading { level: 1 });
    assert_eq!(source(&doc, h), "# GFM extras");
    assert_eq!(h.id, "b1");
    assert!(
        doc.blocks
            .iter()
            .all(|b| b.source.start.offset >= fm.end.offset)
    );
}

#[test]
fn blocks_after_front_matter_keep_exact_ranges() {
    let doc = parse_str("---\na: 1\nb: 2\n---\n\n> quote\n\n- [x] é\n\n| a |\n|---|\n| é |\n");
    let got: Vec<_> = doc.blocks.iter().map(|b| source(&doc, b)).collect();
    assert_eq!(got, ["> quote", "- [x] é", "| a |\n|---|\n| é |"]);
    verify_table(&doc, &doc.blocks[2]).unwrap();
}

#[test]
fn front_matter_with_crlf_and_directly_following_block() {
    let doc = parse_str("---\r\na: 1\r\n---\r\n# H\r\n");
    let fm = doc.front_matter.unwrap();
    assert_eq!(
        &doc.text.text()[fm.start.offset..fm.end.offset],
        "---\r\na: 1\r\n---"
    );
    assert_eq!(source(&doc, &doc.blocks[0]), "# H");
}

#[test]
fn front_matter_ends_at_the_first_closing_line_even_with_mixed_endings() {
    let doc = parse_str("---\na: \u{e9}\n---\ntext\n---\r\n");
    let fm = doc.front_matter.unwrap();
    assert_eq!(
        &doc.text.text()[fm.start.offset..fm.end.offset],
        "---\na: \u{e9}\n---"
    );
    assert_eq!(source(&doc, &doc.blocks[0]), "text\n---");
}

#[test]
fn empty_front_matter_is_recognised() {
    let doc = parse_str("---\n---\ntext\n");
    let fm = doc.front_matter.unwrap();
    assert_eq!(&doc.text.text()[fm.start.offset..fm.end.offset], "---\n---");
    assert_eq!(source(&doc, &doc.blocks[0]), "text");
}

#[test]
fn front_matter_only_at_the_very_top_and_only_when_closed() {
    for md in [
        "\n---\na: 1\n---\n",
        "text\n\n---\na: 1\n---\n",
        "---\na: 1\n",
    ] {
        assert_eq!(parse_str(md).front_matter, None, "{md:?}");
    }
    let doc = parse_str("---\na: 1\n");
    assert!(!doc.blocks.is_empty());
}

#[test]
fn wide_table_fixture_cells_are_exact() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/markdown/wide-tables.md"
    );
    let doc = parse("w.md", TextStore::from_bytes(&std::fs::read(path).unwrap()));
    let ts = tables(&doc);
    assert_eq!(ts.len(), 4);
    for t in ts {
        verify_table(&doc, t).unwrap();
    }
}

// Properties

/// Cell spans of every table: text-carrying spans have a non-empty range,
/// and spans, cells and rows do not overlap and are in source order.
fn check_table_spans(doc: &Document) -> Result<(), String> {
    fn level(spans: &[pathlamp_model::Span], prev: &mut usize, tag: &str) -> Result<(), String> {
        for s in spans {
            let (a, e) = (s.source.start.offset, s.source.end.offset);
            if a < *prev || e < a {
                return Err(format!(
                    "{tag}: overlap or order at {a}..{e} after {prev}: {s:?}"
                ));
            }
            if !s.text.is_empty() && a == e {
                return Err(format!("{tag}: empty range with text: {s:?}"));
            }
            let mut inner = a;
            level(&s.children, &mut inner, tag)?;
            if inner > e {
                return Err(format!("{tag}: child outside parent: {s:?}"));
            }
            *prev = e;
        }
        Ok(())
    }
    let mut all_blocks = Vec::new();
    all(&doc.blocks, &mut all_blocks);
    for b in all_blocks {
        let mut prev = 0;
        for cell in b.rows.iter().flatten() {
            level(cell, &mut prev, &format!("{:?}", doc.text.text()))?;
        }
    }
    Ok(())
}

#[test]
fn table_cell_spans_never_overlap_in_a_container_with_tab_and_nul() {
    let md = "a\n\t\0    | a | b |\n|---|---|\n\\\n<b>\u{1F600}";
    check_table_spans(&parse_str(md)).unwrap();
}

#[test]
fn table_cell_spans_never_overlap_after_an_unclosed_code_fence_in_a_link() {
    let md = "[```\n    | a | b |\n|---|---|\n| a | b |\n|---|---|\n";
    check_table_spans(&parse_str(md)).unwrap();
}

#[test]
fn table_cell_spans_never_overlap_with_a_lazy_row_after_a_backslash_line_in_a_list() {
    let md = "- | a | b |\n    |---|---|\n    | a | b |\n    \\\n| a | b |\n";
    check_table_spans(&parse_str(md)).unwrap();
}

#[test]
fn a_table_block_covers_the_rows_comrak_places_past_its_own_end() {
    let md = "- | a | b |\n    |---|---|\n    | a | b |\n    \\\n| a | b |\n";
    let doc = parse_str(md);
    let mut blocks = Vec::new();
    all(&doc.blocks, &mut blocks);
    for b in blocks {
        for s in b.rows.iter().flatten().flatten() {
            assert!(
                s.source.end.offset <= b.source.end.offset,
                "{s:?} in {:?}",
                b.source
            );
        }
    }
}

mod props {
    use super::*;
    use proptest::prelude::*;

    fn lit(s: &'static str) -> BoxedStrategy<String> {
        Just(s.to_string()).boxed()
    }

    fn gfmish() -> impl Strategy<Value = String> {
        (prop::option::of(lit("---\ntitle: t\n---\n")), body())
            .prop_map(|(fm, b)| fm.unwrap_or_default() + &b)
    }

    fn body() -> impl Strategy<Value = String> {
        let piece = prop_oneof![
            3 => lit("| "),
            3 => lit(" |"),
            2 => lit("|---|"),
            2 => lit("|:-:|--:|:--|"),
            2 => lit("\\|"),
            2 => lit("`"),
            2 => lit("*"),
            1 => lit("[l](u)"),
            1 => lit("![i](s)"),
            2 => lit("- [x] "),
            2 => lit("- [ ] "),
            1 => lit("[X]"),
            2 => lit("> [!NOTE]\n> "),
            1 => lit("> [!caution] t\n"),
            1 => lit(">"),
            2 => lit("[^1]: "),
            2 => lit("[^1]"),
            1 => lit("---\n"),
            1 => lit("---"),
            4 => lit("\n"),
            1 => lit("\r\n"),
            2 => lit("\n\n"),
            1 => lit("  "),
            1 => lit("\t"),
            2 => lit("日本"),
            1 => lit("é"),
            1 => lit("\0"),
            4 => "[a-z ]{0,5}",
        ];
        prop::collection::vec(piece, 0..50).prop_map(|v| v.concat())
    }

    /// A well-formed table: `columns` columns, one header and some body
    /// rows of cells drawn from a mix of plain, marked-up and escaped text.
    fn table() -> impl Strategy<Value = String> {
        let cell = prop_oneof![
            lit("a"),
            lit("日本語"),
            lit("`c`"),
            lit("*e*"),
            lit("x \\| y"),
            lit("`p \\| q`"),
            lit("[l](u)"),
            lit("é **s** ~~t~~"),
            lit(""),
        ];
        (
            1usize..4,
            prop::collection::vec(prop::collection::vec(cell, 1..5), 1..5),
            prop::bool::ANY,
        )
            .prop_map(|(columns, rows, quoted)| {
                let line = |cells: &[String]| {
                    let body: Vec<String> = cells.iter().map(|c| format!(" {c} ")).collect();
                    format!("|{}|", body.join("|"))
                };
                let header: Vec<String> = (0..columns)
                    .map(|i| rows[0][i % rows[0].len()].clone())
                    .collect();
                let mut lines = vec![line(&header)];
                let delim: Vec<&str> = [":--", ":-:", "--:", "---"]
                    .iter()
                    .cycle()
                    .take(columns)
                    .copied()
                    .collect();
                lines.push(format!("|{}|", delim.join("|")));
                lines.extend(rows[1..].iter().map(|r| line(&r[..r.len().min(columns)])));
                let prefix = if quoted { "> " } else { "" };
                lines.iter().map(|l| format!("{prefix}{l}\n")).collect()
            })
    }

    /// Tables inside containers, with tabs, NULs and lazy lines: lines of
    /// table-ish content, each with its own random prefix (indent, quote
    /// or list markers, tab, NUL) or none, so the rows disagree on indent.
    fn container_table() -> impl Strategy<Value = String> {
        let prefix = prop_oneof![
            4 => lit(""),
            2 => lit("    "),
            1 => lit("  "),
            1 => lit("> "),
            1 => lit(">"),
            1 => lit("- "),
            1 => lit("1. "),
            1 => lit("\t"),
            1 => lit("\t\0    "),
            1 => lit("\0"),
        ];
        let body = prop_oneof![
            4 => lit("| a | b |"),
            4 => lit("|---|---|"),
            2 => lit("| `x | y` | \\| |"),
            2 => lit("a | b"),
            1 => lit("| a |"),
            1 => lit("\\"),
            1 => lit("<b>😀"),
            1 => lit("[```"),
            1 => lit("```"),
            1 => lit("`"),
            1 => lit(""),
            1 => "[a-z |]{0,6}",
        ];
        let eol = prop_oneof![5 => lit("\n"), 1 => lit("\r\n")];
        prop::collection::vec((prefix, body, eol), 1..8)
            .prop_map(|v| v.into_iter().map(|(p, b, e)| p + &b + &e).collect())
    }

    fn check_cells(doc: &Document, bs: &[Block]) -> Result<(), TestCaseError> {
        let text = doc.text.text();
        for b in bs {
            for cell in b.rows.iter().flatten() {
                let mut prev = b.source.start.offset;
                for s in cell {
                    let (a, e) = (s.source.start.offset, s.source.end.offset);
                    prop_assert!(prev <= a && a <= e && e <= b.source.end.offset);
                    prop_assert!(text.is_char_boundary(a) && text.is_char_boundary(e));
                    prev = e;
                }
            }
            check_cells(doc, &b.children)?;
        }
        Ok(())
    }

    fn flat<'a>(doc: &'a Document, out: &mut Vec<(String, &'a str)>, bs: &'a [Block]) {
        for b in bs {
            out.push((format!("{:?}", b.kind), source(doc, b)));
            flat(doc, out, &b.children);
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(512))]

        #[test]
        fn gfm_input_never_panics_and_is_valid_and_reproducible(md in gfmish()) {
            let doc = parse_str(&md);
            let text = doc.text.text();
            if let Some(fm) = doc.front_matter {
                prop_assert!(text.is_char_boundary(fm.end.offset));
                prop_assert_eq!(fm.start.offset, 0);
                prop_assert!(doc.blocks.iter().all(|b| b.source.start.offset >= fm.end.offset));
            }
            check_cells(&doc, &doc.blocks)?;
            let mut ids = Vec::new();
            let mut all_blocks = Vec::new();
            all(&doc.blocks, &mut all_blocks);
            ids.extend(all_blocks.iter().map(|b| b.id.clone()));
            let unique: std::collections::HashSet<_> = ids.iter().collect();
            prop_assert_eq!(unique.len(), ids.len());
            let links: Vec<_> = doc.links().map(|l| l.id.clone()).collect();
            let unique: std::collections::HashSet<_> = links.iter().collect();
            prop_assert_eq!(unique.len(), links.len());
            prop_assert_eq!(parse_str(&md), doc);
        }

        #[test]
        fn table_cell_spans_never_overlap_and_are_non_empty_for_text(md in container_table()) {
            check_table_spans(&parse_str(&md)).map_err(TestCaseError::fail)?;
        }

        #[test]
        fn well_formed_tables_have_exact_cells(md in table()) {
            let doc = parse_str(&md);
            let ts = tables(&doc);
            prop_assert_eq!(ts.len(), 1, "{:?}", md);
            verify_table(&doc, ts[0]).map_err(|e| TestCaseError::fail(format!("{e} in {md:?}")))?;
            if let BlockKind::Table { alignments, widths } = &ts[0].kind {
                prop_assert_eq!(alignments.len(), widths.len());
            }
        }

        #[test]
        fn front_matter_does_not_move_the_blocks_after_it(body in body()) {
            let prefix = "---\na: é\n---\n";
            let plain = parse_str(&body);
            prop_assume!(plain.front_matter.is_none());
            let with = parse_str(&format!("{prefix}{body}"));
            prop_assert_eq!(with.front_matter.map(|r| r.end.offset), Some(prefix.len() - 1));
            let (mut a, mut b) = (Vec::new(), Vec::new());
            flat(&plain, &mut a, &plain.blocks);
            flat(&with, &mut b, &with.blocks);
            prop_assert_eq!(a, b);
        }
    }
}
