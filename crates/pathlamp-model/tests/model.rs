use std::collections::HashSet;

use pathlamp_model::*;
use pathlamp_text::{PosSpec, Range, TextStore};
use proptest::prelude::*;
use serde_json::json;

const CORPUS: &[&[u8]] = &[
    include_bytes!("../../../fixtures/markdown/idea-review.md"),
    include_bytes!("../../../fixtures/markdown/nested-lists.md"),
    include_bytes!("../../../fixtures/markdown/prompt.md"),
    include_bytes!("../../../fixtures/markdown/wide-tables.md"),
    include_bytes!("../../../fixtures/text/cjk.txt"),
    include_bytes!("../../../fixtures/text/combining-chars.txt"),
    include_bytes!("../../../fixtures/text/crlf.txt"),
    include_bytes!("../../../fixtures/text/emoji.txt"),
    include_bytes!("../../../fixtures/text/long-words.txt"),
    include_bytes!("../../../fixtures/text/mixed-line-endings.txt"),
    include_bytes!("../../../fixtures/hostile/c1-controls.bin"),
    include_bytes!("../../../fixtures/hostile/escape-sequences.txt"),
    include_bytes!("../../../fixtures/hostile/invalid-utf8.txt"),
];

fn whole(store: &TextStore) -> Range {
    let end = store.text().len();
    Range {
        start: store.resolve(&PosSpec::at_offset(0)).unwrap(),
        end: store.resolve(&PosSpec::at_offset(end)).unwrap(),
    }
}

fn block(kind: BlockKind, r: Range) -> Block {
    Block::new(kind, r)
}

fn span(kind: SpanKind, r: Range, text: &str) -> Span {
    Span::new(kind, r, text)
}

fn link(target: &str, kind: LinkKind) -> Link {
    Link::new(target, kind)
}

fn sample_blocks(r: Range) -> Vec<Block> {
    let kinds = vec![
        BlockKind::Heading { level: 2 },
        BlockKind::Paragraph,
        BlockKind::List {
            ordered: true,
            start: Some(3),
            tight: false,
        },
        BlockKind::Item { task: Some(true) },
        BlockKind::Quote,
        BlockKind::Alert {
            alert: AlertKind::Warning,
        },
        BlockKind::Code {
            lang: Some("rust".into()),
            fence: Some("```".into()),
        },
        BlockKind::Table {
            alignments: vec![Alignment::Left, Alignment::None, Alignment::Right],
            widths: vec![3, 1, 12],
        },
        BlockKind::Rule,
        BlockKind::Image,
        BlockKind::Html,
        BlockKind::Footnote { label: "1".into() },
        BlockKind::Math {
            tex: "x^2".into(),
            fence: None,
        },
        BlockKind::Math {
            tex: "x^2".into(),
            fence: Some("```".into()),
        },
        BlockKind::Line,
    ];
    kinds
        .into_iter()
        .map(|k| {
            let mut b = block(k, r);
            b.spans = vec![
                span(SpanKind::Text, r, "t"),
                span(SpanKind::Strong, r, "s").with_class("strong"),
                span(SpanKind::Link, r, "l").with_link(link("x.md", LinkKind::Explicit)),
            ];
            b
        })
        .collect()
}

#[test]
fn every_block_kind_round_trips() {
    let store = TextStore::from_bytes(b"hello\nworld\n");
    let doc = Document::new(
        "d",
        DocumentKind::Markdown,
        "a.md",
        1,
        store.clone(),
        sample_blocks(whole(&store)),
    );
    let v = serde_json::to_value(&doc).unwrap();
    let back: Document = serde_json::from_value(v.clone()).unwrap();
    assert_eq!(back, doc);
    assert_eq!(serde_json::to_value(&back).unwrap(), v);
}

#[test]
fn table_rows_and_children_round_trip() {
    let store = TextStore::from_bytes(b"x");
    let r = whole(&store);
    let mut table = block(
        BlockKind::Table {
            alignments: vec![Alignment::Center],
            widths: vec![1],
        },
        r,
    );
    table.rows = vec![vec![vec![span(SpanKind::Text, r, "x")]]];
    let mut quote = block(BlockKind::Quote, r);
    quote.children = vec![table];
    let doc = Document::new("d", DocumentKind::Markdown, "a", 1, store, vec![quote]);
    let back: Document = serde_json::from_value(serde_json::to_value(&doc).unwrap()).unwrap();
    assert_eq!(back, doc);
}

#[test]
fn json_shape_reads_like_the_architecture_doc() {
    let store = TextStore::from_bytes(b"hi");
    let r = whole(&store);
    let mut h = block(BlockKind::Heading { level: 1 }, r);
    h.spans = vec![span(SpanKind::Text, r, "hi")];
    let doc = Document::new("d", DocumentKind::Text, "p", 1, store, vec![h]);
    let v = serde_json::to_value(&doc).unwrap();
    assert_eq!(v["kind"], "text");
    let b = &v["blocks"][0];
    assert_eq!(b["id"], "b1");
    assert_eq!(b["kind"], "heading");
    assert_eq!(b["level"], 1);
    assert_eq!(b["spans"][0]["kind"], "text");
    assert!(b["spans"][0].get("class").is_none());
    assert!(b["spans"][0].get("link").is_none());
    assert!(b["spans"][0].get("tex").is_none());
    assert!(b.get("children").is_none());
    assert!(b.get("rows").is_none());
    assert_eq!(
        json!("implicit-path"),
        serde_json::to_value(LinkKind::ImplicitPath).unwrap()
    );
    assert_eq!(
        json!("implicit-symbol"),
        serde_json::to_value(LinkKind::ImplicitSymbol).unwrap()
    );
}

#[test]
fn a_directory_entry_reads_like_the_architecture_doc() {
    let store = TextStore::from_bytes(b"a/");
    let r = whole(&store);
    let mut open = block(BlockKind::Line, r);
    open.entry = Some(DirEntry {
        role: EntryRole::Directory,
        depth: 0,
        expanded: true,
        hidden: false,
        error: None,
    });
    let mut failed = block(BlockKind::Line, r);
    failed.entry = Some(DirEntry {
        role: EntryRole::Symlink,
        depth: 2,
        expanded: false,
        hidden: true,
        error: Some("gone".into()),
    });
    let plain = block(BlockKind::Line, r);
    let doc = Document::new(
        "d",
        DocumentKind::Directory,
        "p",
        1,
        store,
        vec![open, failed, plain],
    );
    let v = serde_json::to_value(&doc).unwrap();
    assert_eq!(
        v["blocks"][0]["entry"],
        json!({"role": "directory", "depth": 0, "expanded": true})
    );
    assert_eq!(
        v["blocks"][1]["entry"],
        json!({"role": "symlink", "depth": 2, "hidden": true, "error": "gone"})
    );
    assert!(v["blocks"][2].get("entry").is_none());
    let back: Document = serde_json::from_value(v).unwrap();
    assert_eq!(back, doc);
}

#[test]
fn schema_has_blocks_array() {
    let v = serde_json::to_value(schemars::schema_for!(Document)).unwrap();
    assert_eq!(v["properties"]["blocks"]["type"], "array");
}

#[test]
fn block_id_is_dotted_one_based_index_path() {
    let store = TextStore::from_bytes(b"x");
    let r = whole(&store);
    let mut third = block(
        BlockKind::List {
            ordered: false,
            start: None,
            tight: true,
        },
        r,
    );
    third.children = vec![
        block(BlockKind::Item { task: None }, r),
        block(BlockKind::Item { task: None }, r),
    ];
    third.children[1].children = vec![block(BlockKind::Paragraph, r)];
    let blocks = vec![block(BlockKind::Rule, r), block(BlockKind::Rule, r), third];
    let doc = Document::new("d", DocumentKind::Markdown, "a", 1, store, blocks);
    assert_eq!(doc.blocks[0].id, "b1");
    assert_eq!(doc.blocks[2].id, "b3");
    assert_eq!(doc.blocks[2].children[1].id, "b3.2");
    assert_eq!(doc.blocks[2].children[1].children[0].id, "b3.2.1");
}

#[test]
fn links_get_unique_ids_in_document_order() {
    let store = TextStore::from_bytes(b"x");
    let r = whole(&store);
    let mk = |n: usize| {
        let mut b = block(BlockKind::Paragraph, r);
        b.spans = (0..n)
            .map(|i| {
                span(SpanKind::Link, r, "l").with_link(link(&format!("t{i}"), LinkKind::Autolink))
            })
            .collect();
        b
    };
    let mut quote = block(BlockKind::Quote, r);
    quote.children = vec![mk(2)];
    let mut table = block(
        BlockKind::Table {
            alignments: vec![Alignment::None],
            widths: vec![1],
        },
        r,
    );
    table.rows = vec![vec![vec![
        span(SpanKind::Link, r, "c").with_link(link("c", LinkKind::Reference)),
    ]]];
    let doc = Document::new(
        "d",
        DocumentKind::Markdown,
        "a",
        1,
        store,
        vec![mk(3), quote, table],
    );
    let ids: Vec<String> = doc.links().map(|l| l.id.clone()).collect();
    assert_eq!(ids, ["l1", "l2", "l3", "l4", "l5", "l6"]);
    assert_eq!(ids.iter().collect::<HashSet<_>>().len(), ids.len());
    // Each is found from its block, from one beside it and from afar.
    for link in doc.links() {
        for block in ["b1", "b2", "b2.1", "b3", "b9", "", "x"] {
            assert_eq!(doc.link_near(block, &link.id), Some(link), "{block}");
        }
    }
    assert_eq!(doc.link_near("b1", "l7"), None);
}

#[test]
fn text_builder_makes_one_line_block_per_line() {
    let doc = Document::from_text("a.txt", TextStore::from_bytes(b"ab\r\ncd\n\nlast"));
    assert_eq!(doc.kind, DocumentKind::Text);
    assert_eq!(doc.revision, 1);
    assert_eq!(doc.blocks.len(), 4);
    let b = &doc.blocks[0];
    assert_eq!(b.kind, BlockKind::Line);
    assert!(b.spans.is_empty());
    assert_eq!((b.source.start.offset, b.source.end.offset), (0, 2));
    assert_eq!((b.source.end.line, b.source.end.col), (1, 3));
    assert_eq!(doc.blocks[2].source.start, doc.blocks[2].source.end);
    assert_eq!(doc.blocks[3].id, "b4");
}

#[test]
fn text_builder_handles_empty_text() {
    let doc = Document::from_text("e", TextStore::from_bytes(b""));
    assert_eq!(doc.blocks.len(), 1);
}

fn all_ids(doc: &Document) -> Vec<String> {
    fn walk(bs: &[Block], out: &mut Vec<String>) {
        for b in bs {
            out.push(b.id.clone());
            walk(&b.children, out);
        }
    }
    let mut out = Vec::new();
    walk(&doc.blocks, &mut out);
    out.extend(doc.links().map(|l| l.id.clone()));
    out
}

fn check(bytes: &[u8]) {
    let a = Document::from_text("p", TextStore::from_bytes(bytes));
    let b = Document::from_text("p", TextStore::from_bytes(bytes));
    let ids = all_ids(&a);
    assert_eq!(ids.iter().collect::<HashSet<_>>().len(), ids.len());
    assert_eq!(ids, all_ids(&b));
    assert_eq!(a, b);
    for blk in &a.blocks {
        let s = blk.source;
        assert_eq!(
            a.text.resolve(&PosSpec::at_offset(s.start.offset)).unwrap(),
            s.start
        );
        assert_eq!(
            a.text.resolve(&PosSpec::at_offset(s.end.offset)).unwrap(),
            s.end
        );
        assert!(s.start.offset <= s.end.offset);
    }
}

#[test]
fn whole_corpus_is_consistent() {
    for bytes in CORPUS {
        check(bytes);
    }
}

proptest! {
    #[test]
    fn corpus_mutations_have_unique_reproducible_ids(
        idx in 0..CORPUS.len(),
        cut in any::<prop::sample::Index>(),
        flips in prop::collection::vec((any::<prop::sample::Index>(), any::<u8>()), 0..8),
    ) {
        let mut bytes = CORPUS[idx][..cut.index(CORPUS[idx].len() + 1)].to_vec();
        for (i, v) in flips {
            if !bytes.is_empty() {
                let n = bytes.len();
                bytes[i.index(n)] = v;
            }
        }
        check(&bytes);
    }

    #[test]
    fn arbitrary_bytes_have_unique_reproducible_ids(bytes in prop::collection::vec(any::<u8>(), 0..512)) {
        check(&bytes);
    }
}

fn nested_spans(r: Range) -> Vec<Span> {
    let l = |t: &str| span(SpanKind::Link, r, "l").with_link(link(t, LinkKind::Explicit));
    vec![
        span(SpanKind::Strong, r, "").with_children(vec![
            span(SpanKind::Emphasis, r, "").with_children(vec![l("a"), l("b")]),
            l("c"),
        ]),
        l("d"),
    ]
}

#[test]
fn nested_spans_round_trip_and_leaf_json_has_no_children() {
    let store = TextStore::from_bytes(b"x");
    let r = whole(&store);
    let mut p = block(BlockKind::Paragraph, r);
    p.spans = nested_spans(r);
    p.spans.push(span(SpanKind::Text, r, "x"));
    let doc = Document::new("d", DocumentKind::Markdown, "a", 1, store, vec![p]);
    let v = serde_json::to_value(&doc).unwrap();
    let spans = &v["blocks"][0]["spans"];
    assert_eq!(spans[0]["children"][0]["kind"], "emphasis");
    assert!(spans[2].get("children").is_none());
    let back: Document = serde_json::from_value(v).unwrap();
    assert_eq!(back, doc);
}

#[test]
fn links_in_nested_spans_get_ids_depth_first_in_order() {
    let store = TextStore::from_bytes(b"x");
    let r = whole(&store);
    let mut p = block(BlockKind::Paragraph, r);
    p.spans = nested_spans(r);
    let doc = Document::new("d", DocumentKind::Markdown, "a", 1, store, vec![p]);
    let got: Vec<(String, String)> = doc
        .links()
        .map(|l| (l.id.clone(), l.target.clone()))
        .collect();
    let want: Vec<(String, String)> = [("l1", "a"), ("l2", "b"), ("l3", "c"), ("l4", "d")]
        .iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
    assert_eq!(got, want);
}

#[test]
fn schema_describes_span_children() {
    let v = serde_json::to_value(schemars::schema_for!(Document)).unwrap();
    assert!(v["$defs"]["Span"]["properties"]["children"].is_object());
}

#[test]
fn table_widths_and_footnote_label_serialise() {
    let store = TextStore::from_bytes(b"x");
    let r = whole(&store);
    let t = block(
        BlockKind::Table {
            alignments: vec![Alignment::Right],
            widths: vec![4],
        },
        r,
    );
    let f = block(
        BlockKind::Footnote {
            label: "note".into(),
        },
        r,
    );
    let doc = Document::new("d", DocumentKind::Markdown, "a", 1, store, vec![t, f]);
    let v = serde_json::to_value(&doc).unwrap();
    assert_eq!(v["blocks"][0]["widths"], json!([4]));
    assert_eq!(v["blocks"][1]["label"], "note");
    let back: Document = serde_json::from_value(v).unwrap();
    assert_eq!(back, doc);
}

#[test]
fn front_matter_is_skipped_when_none_and_round_trips() {
    let store = TextStore::from_bytes(b"---\na: 1\n---\nx");
    let r = Range {
        start: store.resolve(&PosSpec::at_offset(0)).unwrap(),
        end: store.resolve(&PosSpec::at_offset(13)).unwrap(),
    };
    let plain = Document::new("d", DocumentKind::Markdown, "a", 1, store.clone(), vec![]);
    assert_eq!(plain.front_matter, None);
    assert!(
        serde_json::to_value(&plain)
            .unwrap()
            .get("front_matter")
            .is_none()
    );
    let doc = plain.with_front_matter(r);
    let v = serde_json::to_value(&doc).unwrap();
    assert_eq!(v["front_matter"]["end"]["offset"], 13);
    let back: Document = serde_json::from_value(v).unwrap();
    assert_eq!(back.front_matter, Some(r));
}

#[test]
fn schema_has_front_matter_and_table_widths() {
    let v = serde_json::to_value(schemars::schema_for!(Document)).unwrap();
    assert!(v["properties"]["front_matter"].is_object());
    let s = serde_json::to_string(&v).unwrap();
    assert!(s.contains("\"widths\"") && s.contains("\"label\""));
}

#[test]
fn a_location_serialises_without_its_absent_hints() {
    let pos = pathlamp_text::Pos {
        offset: 0,
        line: 1,
        col: 1,
    };
    let location = Location::new("/a/b.md", pos);
    assert_eq!(
        serde_json::to_value(&location).unwrap(),
        json!({"path": "/a/b.md", "pos": {"offset": 0, "line": 1, "col": 1}})
    );
    let full = Location {
        anchor: Some(Anchor {
            heading_slug: Some("intro".into()),
            snippet: "Hello".into(),
        }),
        view: Some(View {
            top_line: 3,
            hscroll: 0,
            ..View::default()
        }),
        ..location
    };
    let back: Location = serde_json::from_value(serde_json::to_value(&full).unwrap()).unwrap();
    assert_eq!(back, full);
}

fn at(path: &str, line: usize, col: usize) -> Location {
    Location::new(
        path,
        pathlamp_text::Pos {
            offset: line * 100 + col,
            line,
            col,
        },
    )
}

#[test]
fn a_full_location_round_trips_through_json_text() {
    let full = Location {
        anchor: Some(Anchor {
            heading_slug: Some("intro".into()),
            snippet: "Hello".into(),
        }),
        view: Some(View {
            top_line: 3,
            hscroll: 4,
            ..View::default()
        }),
        ..at("/a/b.md", 7, 2)
    };
    let text = serde_json::to_string(&full).unwrap();
    assert_eq!(serde_json::from_str::<Location>(&text).unwrap(), full);
}

#[test]
fn a_location_without_hints_stays_without_them() {
    let bare = at("/a/b.md", 7, 2);
    let text = serde_json::to_string(&bare).unwrap();
    let back: Location = serde_json::from_str(&text).unwrap();
    assert_eq!(back.anchor, None);
    assert_eq!(back.view, None);
    assert_eq!(back, bare);
}

#[test]
fn same_path_and_line_is_the_same_place() {
    let mut other = at("/a/b.md", 7, 40);
    other.pos.offset = 9999;
    other.view = Some(View {
        top_line: 1,
        hscroll: 5,
        ..View::default()
    });
    other.anchor = Some(Anchor {
        heading_slug: None,
        snippet: "x".into(),
    });
    let first = at("/a/b.md", 7, 2);
    assert_ne!(first, other);
    assert!(first.same_place(&other));
    assert!(other.same_place(&first));
}

#[test]
fn another_line_or_path_is_not_the_same_place() {
    assert!(!at("/a/b.md", 7, 2).same_place(&at("/a/b.md", 8, 2)));
    assert!(!at("/a/b.md", 7, 2).same_place(&at("/a/c.md", 7, 2)));
}

fn arb_location() -> impl Strategy<Value = Location> {
    let anchor = proptest::option::of((proptest::option::of(".*"), ".*").prop_map(
        |(heading_slug, snippet)| Anchor {
            heading_slug,
            snippet,
        },
    ));
    let view = proptest::option::of(
        (
            any::<usize>(),
            any::<usize>(),
            any::<Option<usize>>(),
            any::<Option<usize>>(),
        )
            .prop_map(|(top_line, hscroll, top_row, cursor_row)| View {
                top_line,
                hscroll,
                top_row,
                cursor_row,
            }),
    );
    (
        ".*",
        (any::<usize>(), any::<usize>(), any::<usize>()),
        anchor,
        view,
    )
        .prop_map(|(path, (offset, line, col), anchor, view)| Location {
            path,
            pos: pathlamp_text::Pos { offset, line, col },
            anchor,
            view,
        })
}

proptest! {
    #[test]
    fn a_location_round_trips_through_json(location in arb_location()) {
        let text = serde_json::to_string(&location).unwrap();
        prop_assert_eq!(serde_json::from_str::<Location>(&text).unwrap(), location);
    }
}

#[test]
fn a_break_says_whether_it_is_hard_and_other_spans_do_not() {
    let store = TextStore::from_bytes(b"x");
    let r = whole(&store);
    let mut p = block(BlockKind::Paragraph, r);
    p.spans = vec![
        Span::line_break(r, false),
        Span::line_break(r, true),
        span(SpanKind::Text, r, "x"),
    ];
    assert!(p.spans[0].is_soft_break());
    assert!(!p.spans[1].is_soft_break());
    assert!(!p.spans[2].is_soft_break());
    let doc = Document::new("d", DocumentKind::Markdown, "a", 1, store, vec![p]);
    let v = serde_json::to_value(&doc).unwrap();
    let spans = &v["blocks"][0]["spans"];
    assert_eq!(spans[0]["kind"], "break");
    assert_eq!(spans[0]["text"], "\n");
    assert_eq!(spans[0]["hard"], false);
    assert_eq!(spans[1]["hard"], true);
    assert!(spans[2].get("hard").is_none());
    let back: Document = serde_json::from_value(v).unwrap();
    assert_eq!(back, doc);
}

#[test]
fn is_token_class_accepts_exactly_the_taxonomy() {
    for class in pathlamp_model::TOKEN_CLASSES {
        assert!(pathlamp_model::is_token_class(class), "{class}");
    }
    for class in [
        "",
        "token",
        "token.",
        "token.bogus",
        "keyword",
        "Token.keyword",
    ] {
        assert!(!pathlamp_model::is_token_class(class), "{class}");
    }
}

#[test]
fn the_help_kind_is_serialised_as_help() {
    let kind: DocumentKind = serde_json::from_str("\"help\"").unwrap();
    assert_eq!(serde_json::to_value(kind).unwrap(), "help");
    assert_ne!(kind, DocumentKind::Markdown);
}

#[test]
fn a_guarded_line_block_says_so_in_the_json_and_others_do_not() {
    let doc = Document::from_text("a.txt", TextStore::from_bytes(b"ab\ncd"));
    let mut block = doc.blocks[0].clone();
    assert!(!block.guarded);
    let json = serde_json::to_value(&block).unwrap();
    assert!(json.as_object().unwrap().get("guarded").is_none());
    block.guarded = true;
    let json = serde_json::to_value(&block).unwrap();
    assert_eq!(json["guarded"], true);
    assert_eq!(json["kind"], "line");
    let back: Block = serde_json::from_value(json).unwrap();
    assert!(back.guarded);
}

#[test]
fn the_json_schema_of_a_block_describes_guarded() {
    let schema = serde_json::to_value(schemars::schema_for!(Block)).unwrap();
    assert!(schema["properties"]["guarded"].is_object());
}

#[test]
fn a_document_says_its_tab_width_in_the_json_only_when_it_has_one() {
    let text = TextStore::from_bytes(b"\tx\n");
    let mut document = Document::from_text("a.go", text);
    assert_eq!(document.tab_width, None);
    let json = serde_json::to_value(&document).unwrap();
    assert!(json.as_object().unwrap().get("tab_width").is_none());
    document.tab_width = Some(2);
    let json = serde_json::to_value(&document).unwrap();
    assert_eq!(json["tab_width"], 2);
    let back: Document = serde_json::from_value(json).unwrap();
    assert_eq!(back, document);
}

#[test]
fn the_json_schema_of_a_document_gives_tab_width_from_1_to_16() {
    let schema = serde_json::to_value(schemars::schema_for!(Document)).unwrap();
    let tab_width = &schema["properties"]["tab_width"];
    assert_eq!(tab_width["minimum"], 1, "{tab_width}");
    assert_eq!(tab_width["maximum"], 16, "{tab_width}");
    let required = schema["required"].as_array().unwrap();
    assert!(!required.contains(&json!("tab_width")));
}

fn symbol(kind: SymbolKind, role: SymbolRole) -> Symbol {
    Symbol {
        name: "dispatch".into(),
        kind,
        role,
        location: at("/a/b.rs", 7, 4),
        extent: None,
        level: 1,
        stale: None,
    }
}

#[test]
fn a_symbol_serialises_in_snake_case_without_an_absent_extent() {
    assert_eq!(
        serde_json::to_value(symbol(SymbolKind::Function, SymbolRole::Definition)).unwrap(),
        json!({
            "name": "dispatch",
            "kind": "function",
            "role": "definition",
            "location": {"path": "/a/b.rs", "pos": {"offset": 704, "line": 7, "col": 4}},
            "level": 1,
        })
    );
}

#[test]
fn a_symbol_with_an_extent_round_trips_through_json_text() {
    let store = TextStore::from_bytes(b"fn dispatch() {}\n");
    let full = Symbol {
        extent: Some(whole(&store)),
        ..symbol(SymbolKind::Interface, SymbolRole::Reference)
    };
    let text = serde_json::to_string(&full).unwrap();
    assert!(text.contains("\"role\":\"reference\""), "{text}");
    assert_eq!(serde_json::from_str::<Symbol>(&text).unwrap(), full);
    let bare: Symbol = serde_json::from_value(json!({
        "name": "dispatch",
        "kind": "macro",
        "role": "definition",
        "location": {"path": "/a/b.rs", "pos": {"offset": 704, "line": 7, "col": 4}},
        "level": 1,
    }))
    .unwrap();
    assert_eq!(bare, symbol(SymbolKind::Macro, SymbolRole::Definition));
}

#[test]
fn the_symbol_kinds_are_the_closed_vocabulary() {
    let names = [
        "module",
        "class",
        "interface",
        "type",
        "function",
        "method",
        "constant",
        "variable",
        "macro",
        "section",
    ];
    assert_eq!(SymbolKind::ALL.map(SymbolKind::name), names);
    for kind in SymbolKind::ALL {
        assert_eq!(serde_json::to_value(kind).unwrap(), json!(kind.name()));
        assert_eq!(SymbolKind::from_name(kind.name()), Some(kind));
    }
    assert_eq!(SymbolKind::from_name("struct"), None);
    assert_eq!(SymbolKind::from_name("Function"), None);
    assert!(serde_json::from_value::<SymbolKind>(json!("struct")).is_err());
}
