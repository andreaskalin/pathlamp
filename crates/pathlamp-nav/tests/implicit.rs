//! Paths in prose: the scan of a markdown document for candidates and
//! the weave of verified links into it.

use pathlamp_model::{Block, Document, LinkKind, Span, SpanKind};
use pathlamp_nav::{Candidate, Found, candidates, weave};
use pathlamp_text::TextStore;
use proptest::prelude::*;

fn parse(markdown: &str) -> Document {
    pathlamp_markdown::parse("/p/notes.md", TextStore::from_bytes(markdown.as_bytes()))
}

fn paths(markdown: &str) -> Vec<String> {
    candidates(&parse(markdown))
        .into_iter()
        .map(|c| c.path)
        .collect()
}

fn found(candidate: Candidate) -> Found {
    Found {
        start: candidate.start,
        end: candidate.end,
        target: candidate.path,
        candidates: Vec::new(),
        kind: LinkKind::ImplicitPath,
    }
}

fn all_found(document: &Document) -> Vec<Found> {
    candidates(document).into_iter().map(found).collect()
}

// The scan.

#[test]
fn a_path_in_a_paragraph_is_a_candidate_with_its_byte_range() {
    let markdown = "See docs/architecture.md for more.\n";
    let document = parse(markdown);
    let found = candidates(&document);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].path, "docs/architecture.md");
    assert_eq!(
        &markdown[found[0].start..found[0].end],
        "docs/architecture.md"
    );
}

#[test]
fn surrounding_punctuation_is_stripped_and_left_out_of_the_range() {
    let markdown = "Read (docs/architecture.md), then \"src/lib.rs\"; also <a/b.c>!\n";
    let document = parse(markdown);
    let found = candidates(&document);
    let ranges: Vec<&str> = found.iter().map(|c| &markdown[c.start..c.end]).collect();
    assert_eq!(ranges, ["docs/architecture.md", "src/lib.rs", "a/b.c"]);
    let targets: Vec<&str> = found.iter().map(|c| c.path.as_str()).collect();
    assert_eq!(targets, ranges);
}

#[test]
fn a_whole_inline_code_span_is_one_candidate_and_its_range_is_the_span() {
    let markdown = "Look at `README.md` first.\n";
    let document = parse(markdown);
    let found = candidates(&document);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].path, "README.md");
    assert_eq!(&markdown[found[0].start..found[0].end], "`README.md`");
}

#[test]
fn a_code_span_with_more_than_one_token_is_never_a_candidate() {
    assert!(paths("Run `cat docs/a.md` now.\n").is_empty());
}

#[test]
fn a_candidate_has_a_slash_or_ends_in_a_short_extension() {
    assert_eq!(
        paths("notes.md src/ e.g v1.2 Makefile plain words a.verylongext x.b/c\n"),
        ["notes.md", "src/", "e.g", "v1.2", "x.b/c"]
    );
}

#[test]
fn a_token_of_punctuation_only_is_not_a_candidate() {
    assert!(paths("a / b ./ ../ // and\n").is_empty());
}

#[test]
fn a_line_suffix_stays_with_the_token_and_hash_l_is_normalised() {
    assert_eq!(
        paths("At src/main.rs:12:5, and tests/a.rs:7. and src/b.rs#L9.\n"),
        ["src/main.rs:12:5", "tests/a.rs:7", "src/b.rs:9"]
    );
}

#[test]
fn a_url_is_never_a_candidate() {
    assert!(
        paths("Go to https://example.com/a/b.md or mailto:x@y.z or http://h/p.rs\n").is_empty()
    );
}

#[test]
fn text_inside_a_link_or_an_image_and_a_code_block_are_not_scanned() {
    let markdown = "[docs/a.md](x.md) and ![img/b.png](c.png)\n\n```\nq/r.rs\n```\n\n    s/t.rs\n";
    assert!(paths(markdown).is_empty());
}

#[test]
fn headings_items_quotes_and_table_cells_are_scanned() {
    let markdown = "# On docs/a.md\n\n- item b/c.rs\n\n> quoted d/e.rs\n\n| h | i |\n|---|---|\n| f/g.rs | x |\n";
    assert_eq!(paths(markdown), ["docs/a.md", "b/c.rs", "d/e.rs", "f/g.rs"]);
}

#[test]
fn a_path_in_emphasis_is_a_candidate() {
    assert_eq!(
        paths("**docs/a.md** and *b/c.rs*\n"),
        ["docs/a.md", "b/c.rs"]
    );
}

#[test]
fn a_fragment_cut_by_an_escape_or_an_entity_is_not_a_candidate() {
    assert!(paths("docs/a\\_b.md\n").is_empty());
    assert!(paths("docs/a&amp;b.md\n").is_empty());
}

#[test]
fn a_document_that_is_not_markdown_has_none() {
    let mut document = parse("docs/a.md\n");
    document.kind = pathlamp_model::DocumentKind::Source;
    assert!(candidates(&document).is_empty());
}

#[test]
fn an_inline_html_tag_and_a_span_of_another_kind_are_not_scanned() {
    assert!(paths("<a href=\"x/y.md\">t</a>\n").is_empty());
    let mut document = parse("docs/a.md\n");
    document.blocks[0].spans[0].kind = SpanKind::Token;
    assert!(candidates(&document).is_empty());
}

#[test]
fn a_token_right_after_a_link_or_an_image_is_not_a_candidate() {
    assert!(paths("[a](b.md)docs/x.md more\n").is_empty());
    assert!(paths("![a](b.png)docs/x.md more\n").is_empty());
    assert_eq!(paths("[a](b.md) docs/x.md\n"), ["docs/x.md"]);
}

#[test]
fn a_line_suffix_makes_an_extension_only_as_digits() {
    assert_eq!(
        paths("main.rs:12 and lib.rs:3:4 and a.md:abc\n"),
        ["main.rs:12", "lib.rs:3:4"]
    );
}

// The weave.

fn first_paragraph(document: &Document) -> &Block {
    &document.blocks[0]
}

fn weave_all(markdown: &str) -> Document {
    let mut document = parse(markdown);
    let found = all_found(&document);
    weave(&mut document, &found);
    document
}

#[test]
fn a_text_span_is_cut_in_three_around_the_link() {
    let markdown = "See (docs/a.md), ok\n";
    let document = weave_all(markdown);
    let spans = &first_paragraph(&document).spans;
    let shown: Vec<(&str, bool)> = spans
        .iter()
        .map(|s| (s.text.as_str(), s.link.is_some()))
        .collect();
    assert_eq!(
        shown,
        [("See (", false), ("docs/a.md", true), ("), ok", false)]
    );
    for s in spans {
        assert_eq!(s.kind, SpanKind::Text);
        assert_eq!(
            &markdown[s.source.start.offset..s.source.end.offset],
            s.text,
            "source and text agree"
        );
    }
    let link = spans[1].link.as_ref().unwrap();
    assert_eq!(link.kind, LinkKind::ImplicitPath);
    assert_eq!(link.target, "docs/a.md");
    assert_eq!(link.id, "l1");
}

#[test]
fn a_span_that_is_only_the_path_is_not_cut() {
    let document = weave_all("docs/a.md\n");
    assert_eq!(first_paragraph(&document).spans.len(), 1);
    assert!(first_paragraph(&document).spans[0].link.is_some());
}

#[test]
fn a_code_span_keeps_its_class_and_gets_the_link() {
    let document = weave_all("Look at `docs/a.md`.\n");
    let spans = &first_paragraph(&document).spans;
    let code = spans.iter().find(|s| s.kind == SpanKind::Code).unwrap();
    assert_eq!(code.class.as_deref(), Some("code.inline"));
    let link = code.link.as_ref().unwrap();
    assert_eq!(
        (link.kind, link.target.as_str()),
        (LinkKind::ImplicitPath, "docs/a.md")
    );
}

#[test]
fn implicit_links_are_numbered_after_the_written_ones_in_document_order() {
    let document = weave_all("see a/b.md and [w](w.md) then c/d.md and [x](x.md)\n");
    let ids: Vec<(String, LinkKind)> = document.links().map(|l| (l.id.clone(), l.kind)).collect();
    assert_eq!(
        ids,
        [
            ("l3".to_string(), LinkKind::ImplicitPath),
            ("l1".to_string(), LinkKind::Explicit),
            ("l4".to_string(), LinkKind::ImplicitPath),
            ("l2".to_string(), LinkKind::Explicit),
        ]
    );
}

#[test]
fn a_found_inside_a_link_or_across_spans_is_not_woven() {
    let markdown = "[docs/a.md](x.md) and docs/b.md\n";
    let mut document = parse(markdown);
    let before = document.clone();
    let inside = markdown.find("docs/a.md").unwrap();
    let across = markdown.find("md) and").unwrap();
    weave(
        &mut document,
        &[
            Found {
                start: inside,
                end: inside + 9,
                target: "docs/a.md".into(),
                candidates: Vec::new(),
                kind: LinkKind::ImplicitPath,
            },
            Found {
                start: across,
                end: across + 10,
                target: "md) and".into(),
                candidates: Vec::new(),
                kind: LinkKind::ImplicitPath,
            },
        ],
    );
    assert_eq!(document, before);
}

#[test]
fn weaving_nothing_changes_nothing() {
    let mut document = parse("see docs/a.md `b/c.rs` [w](w.md)\n");
    let before = document.clone();
    weave(&mut document, &[]);
    assert_eq!(document, before);
}

#[test]
fn a_found_inside_an_inline_tag_or_a_span_that_is_not_as_written_is_not_woven() {
    for markdown in [
        "<a href=\"x/y.md\">t</a>\n",
        "docs/a\\_b.md and docs/c.md\n",
    ] {
        let mut document = parse(markdown);
        let before = document.clone();
        let target = if markdown.starts_with('<') {
            "x/y.md"
        } else {
            "docs/c.md"
        };
        let start = markdown.find(target).unwrap();
        weave(
            &mut document,
            &[Found {
                start,
                end: start + target.len(),
                target: target.into(),
                candidates: Vec::new(),
                kind: LinkKind::ImplicitPath,
            }],
        );
        assert_eq!(document, before, "{markdown:?}");
    }
}

#[test]
fn an_empty_found_is_not_woven() {
    let mut document = parse("see docs/a.md ok\n");
    let before = document.clone();
    weave(
        &mut document,
        &[Found {
            start: 4,
            end: 4,
            target: String::new(),
            candidates: Vec::new(),
            kind: LinkKind::ImplicitPath,
        }],
    );
    assert_eq!(document, before);
}

#[test]
fn a_found_that_is_not_exactly_a_code_span_is_not_woven() {
    let markdown = "Look `docs/a.md` now\n";
    let (start, end) = (5, 5 + "`docs/a.md`".len());
    let mut document = parse(markdown);
    let before = document.clone();
    let found = |start, end| Found {
        start,
        end,
        target: "docs/a.md".into(),
        candidates: Vec::new(),
        kind: LinkKind::ImplicitPath,
    };
    weave(
        &mut document,
        &[found(start, end - 1), found(start + 1, end)],
    );
    assert_eq!(document, before);
}

#[test]
fn a_found_across_the_end_of_a_span_a_found_inside_a_char_and_an_overlap_are_not_woven() {
    let markdown = "see a/b.md `c/d.md` ok\n";
    let mut document = parse(markdown);
    let before = document.clone();
    let start = markdown.find("b.md").unwrap();
    let end = markdown.find("d.md").unwrap();
    weave(
        &mut document,
        &[Found {
            start,
            end,
            target: "b.md `c/d".into(),
            candidates: Vec::new(),
            kind: LinkKind::ImplicitPath,
        }],
    );
    assert_eq!(document, before, "across");

    let markdown = "x \u{e9}b.md y\n";
    let mut document = parse(markdown);
    let before = document.clone();
    let found = |start, end| Found {
        start,
        end,
        target: "t".into(),
        candidates: Vec::new(),
        kind: LinkKind::ImplicitPath,
    };
    weave(&mut document, &[found(3, 8), found(2, 3)]);
    assert_eq!(document, before, "inside a char");

    let markdown = "x docs/a.md y\n";
    let mut document = parse(markdown);
    let found = |start, end| Found {
        start,
        end,
        target: markdown[start..end].into(),
        candidates: Vec::new(),
        kind: LinkKind::ImplicitPath,
    };
    weave(&mut document, &[found(2, 11), found(7, 11)]);
    let linked: Vec<&str> = document.links().map(|l| l.target.as_str()).collect();
    assert_eq!(linked, ["docs/a.md"], "the first of two that overlap");
}

// The property.

fn markdown() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        3 => Just("word".to_string()),
        3 => Just(" ".to_string()),
        2 => Just("\n".to_string()),
        1 => Just("\n\n".to_string()),
        2 => Just("a.md".to_string()),
        2 => Just("docs/x.rs".to_string()),
        2 => Just("(x/y.md),".to_string()),
        2 => Just("`code/z.md`".to_string()),
        2 => Just("`dispatch`".to_string()),
        1 => Just("`Point::new`".to_string()),
        1 => Just("`a.b` ".to_string()),
        1 => Just("`two words/z.md`".to_string()),
        2 => Just("[l](u.md)".to_string()),
        1 => Just("[a/b.md](u.md)".to_string()),
        1 => Just("![i](p.png)".to_string()),
        2 => Just("*em a/b.c*".to_string()),
        1 => Just("**s/t.md**".to_string()),
        1 => Just("# H ".to_string()),
        1 => Just("- ".to_string()),
        1 => Just("> ".to_string()),
        1 => Just("| a/b.c | d |\n|---|---|\n| e/f.g | h |\n".to_string()),
        1 => Just("```\nq/r.rs\n```\n".to_string()),
        1 => Just("\\_".to_string()),
        1 => Just("&amp;".to_string()),
        1 => Just("https://x.y/z.md".to_string()),
        1 => Just("src/m.rs:12:5.".to_string()),
        1 => Just("<b>".to_string()),
        1 => Just("\u{e9}/\u{e9}.md".to_string()),
    ];
    prop::collection::vec(piece, 0..24).prop_map(|pieces| pieces.concat())
}

fn walk_blocks<'a>(blocks: &'a [Block], out: &mut Vec<&'a Block>) {
    for b in blocks {
        out.push(b);
        walk_blocks(&b.children, out);
    }
}

fn walk_spans<'a>(spans: &'a [Span], out: &mut Vec<&'a Span>) {
    for s in spans {
        out.push(s);
        walk_spans(&s.children, out);
    }
}

fn block_shape(document: &Document) -> Vec<(String, pathlamp_text::Range)> {
    let mut blocks = Vec::new();
    walk_blocks(&document.blocks, &mut blocks);
    blocks.iter().map(|b| (b.id.clone(), b.source)).collect()
}

proptest! {
    #[test]
    fn weaving_found_links_keeps_the_text_the_blocks_and_the_written_links(
        source in markdown(),
        keep in prop::collection::vec(any::<bool>(), 0..40),
    ) {
        let original = parse(&source);
        let all = all_found(&original);
        let chosen: Vec<Found> = all
            .iter()
            .enumerate()
            .filter(|(i, _)| keep.get(*i).copied().unwrap_or(true))
            .map(|(_, f)| f.clone())
            .collect();
        let mut woven = original.clone();
        weave(&mut woven, &chosen);

        prop_assert_eq!(&woven.text, &original.text);
        prop_assert_eq!(block_shape(&woven), block_shape(&original));

        let written: Vec<(String, String)> = original
            .links()
            .map(|l| (l.id.clone(), l.target.clone()))
            .collect();
        let kept: Vec<(String, String)> = woven
            .links()
            .filter(|l| l.kind != LinkKind::ImplicitPath)
            .map(|l| (l.id.clone(), l.target.clone()))
            .collect();
        prop_assert_eq!(&kept, &written);

        let implicit: Vec<(String, String)> = woven
            .links()
            .filter(|l| l.kind == LinkKind::ImplicitPath)
            .map(|l| (l.id.clone(), l.target.clone()))
            .collect();
        let expected: Vec<(String, String)> = chosen
            .iter()
            .enumerate()
            .map(|(i, f)| (format!("l{}", written.len() + 1 + i), f.target.clone()))
            .collect();
        prop_assert_eq!(implicit, expected, "numbered after the written ones, in document order");

        let mut blocks = Vec::new();
        walk_blocks(&woven.blocks, &mut blocks);
        for block in blocks {
            let mut spans = Vec::new();
            walk_spans(&block.spans, &mut spans);
            for cell in block.rows.iter().flatten() {
                walk_spans(cell, &mut spans);
            }
            for span in spans {
                prop_assert!(
                    block.source.start.offset <= span.source.start.offset
                        && span.source.end.offset <= block.source.end.offset,
                    "a span inside its block"
                );
                if span.link.as_ref().is_some_and(|l| l.kind == LinkKind::ImplicitPath) {
                    prop_assert!(span.children.is_empty());
                }
            }
        }
    }
}

// The line suffixes.

/// The candidates as (target, written source) pairs.
fn targets(markdown: &str) -> Vec<(String, String)> {
    candidates(&parse(markdown))
        .into_iter()
        .map(|c| (c.path, markdown[c.start..c.end].to_string()))
        .collect()
}

fn one(markdown: &str) -> (String, String) {
    let mut all = targets(markdown);
    assert_eq!(all.len(), 1, "{markdown:?}: {all:?}");
    all.remove(0)
}

#[test]
fn a_line_and_a_column_after_a_colon_are_the_target() {
    assert_eq!(
        one("See docs/architecture.md:40 here.\n"),
        (
            "docs/architecture.md:40".into(),
            "docs/architecture.md:40".into()
        )
    );
    assert_eq!(
        one("See docs/architecture.md:40:5 here.\n"),
        (
            "docs/architecture.md:40:5".into(),
            "docs/architecture.md:40:5".into()
        )
    );
}

#[test]
fn a_hash_l_suffix_is_written_as_a_colon_line_in_the_target() {
    assert_eq!(
        one("See docs/architecture.md#L40 here.\n"),
        (
            "docs/architecture.md:40".into(),
            "docs/architecture.md#L40".into()
        )
    );
}

#[test]
fn punctuation_after_a_suffix_is_stripped() {
    assert_eq!(one("At docs/a.md:40, and\n").0, "docs/a.md:40");
    assert_eq!(one("At docs/a.md:40: and\n").0, "docs/a.md:40");
    assert_eq!(one("At (docs/a.md:40:5).\n").0, "docs/a.md:40:5");
}

#[test]
fn a_line_and_a_column_in_parentheses_after_the_path_are_the_target_and_in_the_source() {
    for written in ["(40,5)", "(40, 5)", "( 40 , 5 )"] {
        let markdown = format!("See docs/architecture.md {written} here.\n");
        assert_eq!(
            one(&markdown),
            (
                "docs/architecture.md:40:5".into(),
                format!("docs/architecture.md {written}")
            ),
            "{written}"
        );
    }
    assert_eq!(
        one("See docs/a.md (40,5).\n"),
        ("docs/a.md:40:5".into(), "docs/a.md (40,5)".into())
    );
}

#[test]
fn the_word_line_and_a_number_after_the_path_are_the_target_and_in_the_source() {
    assert_eq!(
        one("See docs/architecture.md line 40 here.\n"),
        (
            "docs/architecture.md:40".into(),
            "docs/architecture.md line 40".into()
        )
    );
    assert_eq!(
        one("See docs/a.md line 40.\n"),
        ("docs/a.md:40".into(), "docs/a.md line 40".into())
    );
}

#[test]
fn other_wordings_are_not_suffixes() {
    for rest in [
        ", line 40",
        " on line 40",
        " [40, 5]",
        " (40)",
        " (x,5)",
        " (40,5",
        " lines 40",
        " line x",
        " line 40x",
        " (40,5)x",
        " line",
    ] {
        let markdown = format!("See docs/a.md{rest} here.\n");
        assert_eq!(one(&markdown).0, "docs/a.md", "{rest:?}");
    }
}

#[test]
fn a_colon_without_a_number_leaves_the_path_alone() {
    assert_eq!(
        one("See docs/architecture.md: here.\n"),
        ("docs/architecture.md".into(), "docs/architecture.md".into())
    );
    assert_eq!(
        one("See docs/architecture.md:x here.\n"),
        ("docs/architecture.md".into(), "docs/architecture.md".into())
    );
}

#[test]
fn a_signed_number_or_more_than_a_line_and_a_column_is_no_position() {
    assert_eq!(
        one("See docs/architecture.md:+5 here.\n"),
        ("docs/architecture.md".into(), "docs/architecture.md".into())
    );
    assert_eq!(
        one("See docs/architecture.md:1:2:3 here.\n"),
        ("docs/architecture.md".into(), "docs/architecture.md".into())
    );
}

#[test]
fn a_suffix_in_inline_code_is_normalised_and_the_span_is_the_source() {
    assert_eq!(
        one("See `docs/a.md#L40` here.\n"),
        ("docs/a.md:40".into(), "`docs/a.md#L40`".into())
    );
    assert_eq!(one("See `docs/a.md:40:5` here.\n").0, "docs/a.md:40:5");
}

#[test]
fn a_link_with_a_suffix_is_woven_over_the_suffix_too() {
    let document = weave_all("See docs/a.md (40, 5) now\n");
    let spans = &first_paragraph(&document).spans;
    let shown: Vec<(&str, bool)> = spans
        .iter()
        .map(|s| (s.text.as_str(), s.link.is_some()))
        .collect();
    assert_eq!(
        shown,
        [
            ("See ", false),
            ("docs/a.md (40, 5)", true),
            (" now", false)
        ]
    );
    assert_eq!(spans[1].link.as_ref().unwrap().target, "docs/a.md:40:5");
}

#[test]
fn a_second_path_after_a_suffix_is_its_own_candidate() {
    let found = targets("docs/a.md line 4 and docs/b.md (1,2) and c/d.rs#L3\n");
    let targets: Vec<&str> = found.iter().map(|(t, _)| t.as_str()).collect();
    assert_eq!(targets, ["docs/a.md:4", "docs/b.md:1:2", "c/d.rs:3"]);
}

proptest! {
    #[test]
    fn every_written_form_of_a_position_gives_one_target(
        line in 1usize..100_000,
        col in 1usize..1000,
        lead in prop_oneof![Just(""), Just("("), Just("\"")],
        tail in prop_oneof![Just(""), Just("."), Just(","), Just(")")],
    ) {
        let forms = [
            (format!("{line}"), format!(":{line}"), format!("docs/a.md:{line}")),
            (format!("{line}:{col}"), format!(":{line}:{col}"), format!("docs/a.md:{line}:{col}")),
            (format!("{line}"), format!("#L{line}"), format!("docs/a.md:{line}")),
            (format!("{line}:{col}"), format!(" ({line},{col})"), format!("docs/a.md:{line}:{col}")),
            (format!("{line}:{col}"), format!(" ({line}, {col})"), format!("docs/a.md:{line}:{col}")),
            (format!("{line}"), format!(" line {line}"), format!("docs/a.md:{line}")),
        ];
        for (_, suffix, expected) in forms {
            let markdown = format!("see {lead}docs/a.md{suffix}{tail} ok\n");
            let found = candidates(&parse(&markdown));
            prop_assert_eq!(found.len(), 1, "{}", markdown);
            prop_assert_eq!(&found[0].path, &expected, "{}", markdown);
            let source = &markdown[found[0].start..found[0].end];
            prop_assert!(source.starts_with("docs/a.md"), "{}", source);
            prop_assert!(source.ends_with(suffix.as_str()), "{} {}", source, suffix);
        }
    }

    #[test]
    fn the_target_of_a_candidate_is_its_path_and_at_most_a_position(
        source in markdown(),
    ) {
        let text = parse(&source);
        for c in candidates(&text) {
            prop_assert!(c.start < c.end && c.end <= source.len());
            let rest = c.path.rsplit_once(':').map_or(c.path.as_str(), |(r, n)| {
                if n.bytes().all(|b| b.is_ascii_digit()) && !n.is_empty() { r } else { c.path.as_str() }
            });
            prop_assert!(!rest.is_empty());
        }
    }
}

// Symbols in prose.

use pathlamp_nav::identifiers;

fn names(markdown: &str) -> Vec<(String, String)> {
    identifiers(&parse(markdown))
        .into_iter()
        .map(|i| (i.text, i.name))
        .collect()
}

fn one_name(markdown: &str) -> (String, String) {
    let found = names(markdown);
    assert_eq!(found.len(), 1, "{markdown:?}: {found:?}");
    found.into_iter().next().unwrap()
}

#[test]
fn an_identifier_in_backticks_is_one_with_the_last_segment_as_its_name() {
    let markdown = "Call `dispatch` or `Point::new` or `self.run` here.\n";
    let document = parse(markdown);
    let found = identifiers(&document);
    let shown: Vec<(&str, &str, &str)> = found
        .iter()
        .map(|i| (&markdown[i.start..i.end], i.text.as_str(), i.name.as_str()))
        .collect();
    assert_eq!(
        shown,
        [
            ("`dispatch`", "dispatch", "dispatch"),
            ("`Point::new`", "Point::new", "new"),
            ("`self.run`", "self.run", "run"),
        ]
    );
}

#[test]
fn what_is_no_identifier_in_backticks_is_none() {
    for text in [
        "a b",
        "fn()",
        "Vec<T>",
        "--set",
        "42",
        "3.14",
        "",
        "a..b",
        "::a",
        "a::",
        ".a",
        "a.",
        "a:b",
        "a-b",
        "9a",
        "\u{2163}x",
        "a.9b",
        "a::9",
        " a",
        "a ",
        "a\tb",
        "a\u{202e}b",
    ] {
        let markdown = format!("see `{text}` here\n");
        assert_eq!(names(&markdown), [], "{text:?}");
    }
}

#[test]
fn a_name_with_underscores_digits_and_unicode_letters_is_an_identifier() {
    assert_eq!(one_name("`_x1`\n").1, "_x1");
    assert_eq!(one_name("`a_b::C9`\n").1, "C9");
    assert_eq!(one_name("`größe`\n").1, "größe");
    assert_eq!(one_name("`a::b.c`\n").1, "c");
}

#[test]
fn nothing_in_an_alt_text_is_a_path_or_an_identifier() {
    let markdown = "![docs/a.md `b/c.rs` `main` [d/e.rs `run`](u) *f/g.rs*](y)\n";
    let mut document = parse(markdown);
    assert!(candidates(&document).is_empty());
    assert!(identifiers(&document).is_empty());
    let before = document.clone();
    let start = markdown.find("docs").unwrap();
    let inside = Found {
        start,
        end: start + "docs/a.md".len(),
        target: "docs/a.md".to_owned(),
        candidates: Vec::new(),
        kind: LinkKind::ImplicitPath,
    };
    weave(&mut document, &[inside]);
    assert_eq!(document, before);
}

#[test]
fn only_inline_code_is_scanned_for_identifiers() {
    assert_eq!(names("a bare dispatch here\n"), []);
    assert_eq!(names("```\ndispatch\n```\n"), []);
    assert_eq!(names("[`dispatch`](x.md)\n"), []);
    assert_eq!(names("![`dispatch`](x.png)\n"), []);
    assert_eq!(names("*`dispatch`*\n").len(), 1);
    assert_eq!(names("# `dispatch`\n").len(), 1);
    assert_eq!(names("- `dispatch`\n").len(), 1);
    assert_eq!(
        names("| `dispatch` | b |\n|---|---|\n| `x` | y |\n").len(),
        2
    );
    assert_eq!(names("`a` and `a`\n").len(), 2, "each occurrence");
}

#[test]
fn a_document_that_is_not_markdown_has_no_identifiers() {
    let mut document = parse("`dispatch`\n");
    document.kind = pathlamp_model::DocumentKind::Source;
    assert_eq!(identifiers(&document), []);
}

#[test]
fn an_identifier_is_woven_as_a_symbol_link_on_its_code_span() {
    let markdown = "Call `Point::new` now.\n";
    let mut document = parse(markdown);
    let found: Vec<Found> = identifiers(&document)
        .into_iter()
        .map(|i| i.found())
        .collect();
    weave(&mut document, &found);
    let code = first_paragraph(&document)
        .spans
        .iter()
        .find(|s| s.kind == SpanKind::Code)
        .unwrap();
    assert_eq!(code.class.as_deref(), Some("code.inline"));
    let link = code.link.as_ref().unwrap();
    assert_eq!(
        (link.kind, link.target.as_str(), link.id.as_str()),
        (LinkKind::ImplicitSymbol, "sym:Point::new", "l1")
    );
}

#[test]
fn both_kinds_are_numbered_together_after_the_written_links_in_document_order() {
    let mut document = parse("`a` [w](w.md) x/y.md `b` [v](v.md) `c`\n");
    let mut found: Vec<Found> = candidates(&document).into_iter().map(found).collect();
    found.extend(identifiers(&document).into_iter().map(|i| i.found()));
    weave(&mut document, &found);
    let ids: Vec<(String, LinkKind, String)> = document
        .links()
        .map(|l| (l.id.clone(), l.kind, l.target.clone()))
        .collect();
    let symbol = LinkKind::ImplicitSymbol;
    assert_eq!(
        ids,
        [
            ("l3".into(), symbol, "sym:a".into()),
            ("l1".into(), LinkKind::Explicit, "w.md".into()),
            ("l4".into(), LinkKind::ImplicitPath, "x/y.md".into()),
            ("l5".into(), symbol, "sym:b".into()),
            ("l2".into(), LinkKind::Explicit, "v.md".into()),
            ("l6".into(), symbol, "sym:c".into()),
        ]
    );
}

fn segment() -> impl Strategy<Value = String> {
    "[A-Za-z_][A-Za-z0-9_]{0,6}"
}

fn identifier() -> impl Strategy<Value = String> {
    (
        segment(),
        prop::collection::vec((prop_oneof![Just("::"), Just(".")], segment()), 0..4),
    )
        .prop_map(|(first, rest)| {
            let mut text = first;
            for (joint, segment) in rest {
                text.push_str(joint);
                text.push_str(&segment);
            }
            text
        })
}

fn prose() -> impl Strategy<Value = String> {
    "[a-z ,.]{0,12}".prop_filter("no code", |s| !s.contains('`'))
}

/// Text that is no identifier: it holds a character outside the
/// grammar, white space, or a segment starting with a digit.
fn not_identifier() -> impl Strategy<Value = String> {
    prop_oneof![
        (identifier(), "[ \t+*/<>()=!-]{1}", identifier())
            .prop_map(|(a, sep, b)| format!("{a}{sep}{b}")),
        (identifier(), "[0-9]", segment()).prop_map(|(a, d, b)| format!("{a}::{d}{b}")),
        ("[0-9]", segment()).prop_map(|(d, a)| format!("{d}{a}")),
        (identifier(), identifier()).prop_map(|(a, b)| format!("{a}..{b}")),
    ]
}

proptest! {
    #[test]
    fn an_identifier_between_any_prose_is_one_whose_range_is_its_code_span(
        before in prose(),
        text in identifier(),
        after in prose(),
    ) {
        let markdown = format!("x{before} `{text}`{after}\n");
        let document = parse(&markdown);
        let found = identifiers(&document);
        prop_assert_eq!(found.len(), 1);
        prop_assert_eq!(&markdown[found[0].start..found[0].end], format!("`{text}`"));
        prop_assert_eq!(&found[0].text, &text);
        let last = text.rsplit(['.', ':']).next().unwrap();
        prop_assert_eq!(&found[0].name, last);
    }

    #[test]
    fn text_outside_the_grammar_in_backticks_is_no_identifier(
        before in prose(),
        text in not_identifier(),
        after in prose(),
    ) {
        let markdown = format!("x{before} `{text}`{after}\n");
        prop_assert!(identifiers(&parse(&markdown)).is_empty(), "{:?}", markdown);
    }

    #[test]
    fn weaving_both_kinds_keeps_the_text_the_blocks_and_the_written_links(
        source in markdown(),
        keep in prop::collection::vec(any::<bool>(), 0..40),
    ) {
        let original = parse(&source);
        let paths = all_found(&original);
        let mut all: Vec<Found> = paths.clone();
        // What the job does: an identifier whose span is a found path
        // is not tried as a symbol.
        all.extend(
            identifiers(&original)
                .into_iter()
                .filter(|i| !paths.iter().any(|p| p.start == i.start && p.end == i.end))
                .map(|i| i.found()),
        );
        all.sort_by_key(|f| (f.start, f.end));
        let chosen: Vec<Found> = all
            .iter()
            .enumerate()
            .filter(|(i, _)| keep.get(*i).copied().unwrap_or(true))
            .map(|(_, f)| f.clone())
            .collect();
        let mut woven = original.clone();
        weave(&mut woven, &chosen);

        prop_assert_eq!(&woven.text, &original.text);
        prop_assert_eq!(block_shape(&woven), block_shape(&original));

        let is_implicit = |k: LinkKind| matches!(k, LinkKind::ImplicitPath | LinkKind::ImplicitSymbol);
        let written: Vec<(String, String)> = original
            .links()
            .map(|l| (l.id.clone(), l.target.clone()))
            .collect();
        let kept: Vec<(String, String)> = woven
            .links()
            .filter(|l| !is_implicit(l.kind))
            .map(|l| (l.id.clone(), l.target.clone()))
            .collect();
        prop_assert_eq!(&kept, &written);

        let implicit: Vec<(String, LinkKind, String)> = woven
            .links()
            .filter(|l| is_implicit(l.kind))
            .map(|l| (l.id.clone(), l.kind, l.target.clone()))
            .collect();
        let expected: Vec<(String, LinkKind, String)> = chosen
            .iter()
            .enumerate()
            .map(|(i, f)| (format!("l{}", written.len() + 1 + i), f.kind, f.target.clone()))
            .collect();
        prop_assert_eq!(implicit, expected, "numbered after the written ones, in document order");
    }
}
