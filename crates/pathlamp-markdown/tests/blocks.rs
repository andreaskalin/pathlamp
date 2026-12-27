//! Block structure: kinds, nesting, exact source text, ids, hostile input.

use pathlamp_markdown::{MAX_DEPTH, parse};
use pathlamp_model::{AlertKind, Block, BlockKind, Document, DocumentKind};
use pathlamp_text::TextStore;
use std::path::{Path, PathBuf};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

fn parse_str(s: &str) -> Document {
    let doc = parse("t.md", TextStore::from_bytes(s.as_bytes()));
    assert!(!doc.parse_failed, "{s:?}");
    doc
}

fn parse_fixture(rel: &str) -> Document {
    let bytes = std::fs::read(fixtures().join(rel)).unwrap();
    parse(rel, TextStore::from_bytes(&bytes))
}

fn source<'a>(doc: &'a Document, b: &Block) -> &'a str {
    &doc.text.text()[b.source.start.offset..b.source.end.offset]
}

/// `(id, kind name, source)` of every block, depth first.
fn flat(doc: &Document) -> Vec<(String, String, String)> {
    fn go(doc: &Document, bs: &[Block], out: &mut Vec<(String, String, String)>) {
        for b in bs {
            let name = match &b.kind {
                BlockKind::Heading { level } => format!("heading{level}"),
                BlockKind::Paragraph => "paragraph".into(),
                BlockKind::List { .. } => "list".into(),
                BlockKind::Item { .. } => "item".into(),
                BlockKind::Quote => "quote".into(),
                BlockKind::Alert { .. } => "alert".into(),
                BlockKind::Code { .. } => "code".into(),
                BlockKind::Table { .. } => "table".into(),
                BlockKind::Rule => "rule".into(),
                BlockKind::Html => "html".into(),
                BlockKind::Footnote { .. } => "footnote".into(),
                other => format!("{other:?}"),
            };
            out.push((b.id.clone(), name, source(doc, b).to_string()));
            go(doc, &b.children, out);
        }
    }
    let mut out = Vec::new();
    go(doc, &doc.blocks, &mut out);
    out
}

fn find<'a>(doc: &'a Document, id: &str) -> &'a Block {
    fn go<'a>(bs: &'a [Block], id: &str) -> Option<&'a Block> {
        bs.iter()
            .find(|b| b.id == id)
            .or_else(|| bs.iter().find_map(|b| go(&b.children, id)))
    }
    go(&doc.blocks, id).unwrap_or_else(|| panic!("no block {id}"))
}

fn all(doc: &Document) -> Vec<&Block> {
    fn go<'a>(bs: &'a [Block], out: &mut Vec<&'a Block>) {
        for b in bs {
            out.push(b);
            go(&b.children, out);
        }
    }
    let mut out = Vec::new();
    go(&doc.blocks, &mut out);
    out
}

/// Ranges are valid in the store and nest inside the parent's range.
fn check_ranges(doc: &Document) {
    fn go(doc: &Document, bs: &[Block], parent: (usize, usize)) {
        let text = doc.text.text();
        for b in bs {
            let (s, e) = (b.source.start, b.source.end);
            assert!(s.offset <= e.offset && e.offset <= text.len(), "{}", b.id);
            assert!(text.is_char_boundary(s.offset) && text.is_char_boundary(e.offset));
            assert_eq!(doc.text.offset_to_pos(s.offset).unwrap(), s, "{}", b.id);
            assert_eq!(doc.text.offset_to_pos(e.offset).unwrap(), e, "{}", b.id);
            assert!(parent.0 <= s.offset && e.offset <= parent.1, "{}", b.id);
            go(doc, &b.children, (s.offset, e.offset));
        }
    }
    go(doc, &doc.blocks, (0, doc.text.text().len()));
}

#[test]
fn kind_and_nesting_of_every_block_kind() {
    let doc = parse_fixture("markdown/blocks.md");
    assert_eq!(doc.kind, DocumentKind::Markdown);
    let outline: Vec<(String, String)> = flat(&doc)
        .into_iter()
        .map(|(id, kind, _)| (id, kind))
        .collect();
    let expect = [
        ("b1", "heading1"),
        ("b2", "heading1"),
        ("b3", "paragraph"),
        ("b4", "rule"),
        ("b5", "list"),
        ("b5.1", "item"),
        ("b5.1.1", "paragraph"),
        ("b5.2", "item"),
        ("b5.2.1", "paragraph"),
        ("b5.2.2", "paragraph"),
        ("b5.2.3", "code"),
        ("b6", "list"),
        ("b6.1", "item"),
        ("b6.1.1", "paragraph"),
        ("b6.2", "item"),
        ("b6.2.1", "paragraph"),
        ("b6.2.2", "list"),
        ("b6.2.2.1", "item"),
        ("b6.2.2.1.1", "paragraph"),
        ("b6.2.2.1.2", "quote"),
        ("b6.2.2.1.2.1", "paragraph"),
        ("b7", "quote"),
        ("b7.1", "paragraph"),
        ("b7.2", "list"),
        ("b7.2.1", "item"),
        ("b7.2.1.1", "paragraph"),
        ("b7.3", "quote"),
        ("b7.3.1", "paragraph"),
        ("b8", "code"),
        ("b9", "code"),
        ("b10", "html"),
        ("b11", "list"),
        ("b11.1", "item"),
        ("b11.1.1", "paragraph"),
        ("b11.2", "item"),
        ("b11.2.1", "paragraph"),
        ("b12", "table"),
        ("b13", "alert"),
        ("b13.1", "paragraph"),
        ("b14", "paragraph"),
        ("b15", "footnote"),
        ("b15.1", "paragraph"),
    ];
    let expect: Vec<(String, String)> = expect
        .iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
    assert_eq!(outline, expect);
}

#[test]
fn heading_levels_atx_and_setext() {
    let doc = parse_str("# one\n\n### three\n\ntwo\n---\n");
    let levels: Vec<u8> = doc
        .blocks
        .iter()
        .map(|b| match b.kind {
            BlockKind::Heading { level } => level,
            _ => 0,
        })
        .collect();
    assert_eq!(levels, [1, 3, 2]);
}

#[test]
fn list_and_item_attributes() {
    let doc = parse_str("3. a\n4. b\n\n- x\n\n- y\n\n* [x] done\n* [ ] open\n");
    let kinds: Vec<&BlockKind> = doc.blocks.iter().map(|b| &b.kind).collect();
    assert_eq!(
        kinds[0],
        &BlockKind::List {
            ordered: true,
            start: Some(3),
            tight: true
        }
    );
    assert_eq!(
        kinds[1],
        &BlockKind::List {
            ordered: false,
            start: None,
            tight: false
        }
    );
    let tasks: Vec<_> = doc.blocks[2]
        .children
        .iter()
        .map(|i| i.kind.clone())
        .collect();
    assert_eq!(
        tasks,
        [
            BlockKind::Item { task: Some(true) },
            BlockKind::Item { task: Some(false) }
        ]
    );
}

#[test]
fn source_range_is_the_blocks_own_text() {
    let doc = parse_fixture("markdown/blocks.md");
    let got: Vec<(String, String)> = flat(&doc)
        .into_iter()
        .map(|(id, _, src)| (id, src))
        .collect();
    let expect = [
        ("b1", "# ATX heading"),
        ("b2", "Setext heading\n=============="),
        ("b3", "A paragraph that runs\nover two lines."),
        ("b4", "* * *"),
        (
            "b5",
            "1. First ordered item\n2. Second ordered item\n\n   with a second paragraph\n\n   ```rust\n   fn main() {}\n   ```",
        ),
        ("b5.1", "1. First ordered item"),
        ("b5.1.1", "First ordered item"),
        (
            "b5.2",
            "2. Second ordered item\n\n   with a second paragraph\n\n   ```rust\n   fn main() {}\n   ```",
        ),
        ("b5.2.1", "Second ordered item"),
        ("b5.2.2", "with a second paragraph"),
        ("b5.2.3", "```rust\n   fn main() {}\n   ```"),
        (
            "b6",
            "- bullet one\n- bullet two\n  - nested bullet\n    > quote in a list\n    > second quote line",
        ),
        ("b6.1", "- bullet one"),
        ("b6.1.1", "bullet one"),
        (
            "b6.2",
            "- bullet two\n  - nested bullet\n    > quote in a list\n    > second quote line",
        ),
        ("b6.2.1", "bullet two"),
        (
            "b6.2.2",
            "- nested bullet\n    > quote in a list\n    > second quote line",
        ),
        (
            "b6.2.2.1",
            "- nested bullet\n    > quote in a list\n    > second quote line",
        ),
        ("b6.2.2.1.1", "nested bullet"),
        ("b6.2.2.1.2", "> quote in a list\n    > second quote line"),
        ("b6.2.2.1.2.1", "quote in a list\n    > second quote line"),
        (
            "b7",
            "> A quote with a lazy\ncontinuation line.\n>\n> - list in a quote\n>\n> > nested quote",
        ),
        ("b7.1", "A quote with a lazy\ncontinuation line."),
        ("b7.2", "- list in a quote"),
        ("b7.2.1", "- list in a quote"),
        ("b7.2.1.1", "list in a quote"),
        ("b7.3", "> nested quote"),
        ("b7.3.1", "nested quote"),
        ("b8", "~~~python\nprint(\"tilde fence\")\n~~~"),
        ("b9", "indented code\n    second line"),
        (
            "b10",
            "<div class=\"raw\">\n  <b>not interpreted</b>\n</div>",
        ),
        ("b11", "- [x] task done\n- [ ] task open"),
        ("b11.1", "- [x] task done"),
        ("b11.1.1", "task done"),
        ("b11.2", "- [ ] task open"),
        ("b11.2.1", "task open"),
        ("b12", "| a | b |\n|:--|--:|\n| 1 | 2 |"),
        ("b13", "> [!WARNING]\n> alert body"),
        ("b13.1", "alert body"),
        ("b14", "Text with a note.[^1]"),
        ("b15", "[^1]: Footnote body."),
        ("b15.1", "Footnote body."),
    ];
    let expect: Vec<(String, String)> = expect
        .iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
    assert_eq!(got, expect);
}

const CORPUS: &[&str] = &[
    "markdown/blocks.md",
    "markdown/idea-review.md",
    "markdown/nested-lists.md",
    "markdown/prompt.md",
    "markdown/wide-tables.md",
    "text/crlf.txt",
    "text/mixed-line-endings.txt",
    "text/cjk.txt",
    "text/emoji.txt",
    "text/long-words.txt",
    "hostile/escape-sequences.txt",
    "hostile/invalid-utf8.txt",
    "hostile/c1-controls.bin",
    "hostile/deep-nesting.md",
];

/// Every block starts with a character that its kind allows, ends on a
/// non-blank character, and siblings do not overlap.
fn check_shape(doc: &Document) {
    check_ranges(doc);
    fn go(doc: &Document, bs: &[Block]) {
        let mut prev_end = 0;
        for b in bs {
            assert!(b.source.start.offset >= prev_end, "{} overlaps", b.id);
            prev_end = b.source.end.offset;
            let src = source(doc, b);
            match &b.kind {
                BlockKind::Code { fence: Some(f), .. } => assert!(src.starts_with(f.as_str())),
                BlockKind::Quote | BlockKind::Alert { .. } => {
                    assert!(src.starts_with('>'), "{}", b.id)
                }
                BlockKind::Html => assert!(src.starts_with('<'), "{}: {src:?}", b.id),
                BlockKind::Footnote { .. } => assert!(src.starts_with("[^"), "{}", b.id),
                _ => {}
            }
            if !matches!(b.kind, BlockKind::Code { fence: None, .. }) && !src.is_empty() {
                assert!(!src.ends_with(['\n', '\r']), "{}: {src:?}", b.id);
            }
            go(doc, &b.children);
        }
    }
    go(doc, &doc.blocks);
}

#[test]
fn ranges_hold_across_the_fixture_corpus() {
    for rel in CORPUS {
        let doc = parse_fixture(rel);
        check_shape(&doc);
    }
}

#[test]
fn ranges_hold_with_crlf_tabs_lazy_lines_and_multibyte_text() {
    let cases = [
        "a\r\nb\r\n\r\n> c\r\nlazy\r\n\r\n- i\r\n  j\r\n",
        "\tcode\n\n>\tquote\n\n-\titem\n",
        "> é lazy\nüber\n\n- 日本語\n  語\n",
        "1. a\n\n\n2. b\n\n\n\n    code\n\n\n",
        "a\rb\r\r> c\r",
        "x\0y\n\n# h\0\n",
    ];
    for c in cases {
        check_shape(&parse_str(c));
    }
    let doc = parse_str("a\r\nb\r\n\r\n> c\r\nlazy\r\n");
    let got: Vec<&str> = doc.blocks.iter().map(|b| source(&doc, b)).collect();
    assert_eq!(got, ["a\r\nb", "> c\r\nlazy"]);
    let doc = parse_str("x\0y\n\n# h\n");
    assert_eq!(source(&doc, &doc.blocks[0]), "x\0y");
    assert_eq!(source(&doc, &doc.blocks[1]), "# h");
}

#[test]
fn ids_are_unique_and_reproducible() {
    let a = parse_fixture("markdown/blocks.md");
    let b = parse_fixture("markdown/blocks.md");
    assert_eq!(a, b);
    let ids: Vec<&str> = all(&a).iter().map(|b| b.id.as_str()).collect();
    let unique: std::collections::HashSet<&str> = ids.iter().copied().collect();
    assert_eq!(ids.len(), unique.len());
    assert_eq!(ids[0], "b1");
    assert!(ids.contains(&"b6.2.2.1.2.1"));
}

#[test]
fn html_block_keeps_the_raw_source() {
    let src = "<div class=\"a\">\n  <script>alert(1)</script> &amp; <b>x</b>\n</div>\n\ntext\n";
    let doc = parse_str(src);
    assert_eq!(doc.blocks[0].kind, BlockKind::Html);
    assert_eq!(
        source(&doc, &doc.blocks[0]),
        "<div class=\"a\">\n  <script>alert(1)</script> &amp; <b>x</b>\n</div>"
    );
    assert!(doc.blocks[0].spans.is_empty() && doc.blocks[0].children.is_empty());
}

#[test]
fn fenced_code_records_language_and_fence_style() {
    let doc = parse_str("```rust extra words\na\n```\n\n~~~~\nb\n~~~~\n\n```\nc\n```\n\n    d\n");
    let kinds: Vec<&BlockKind> = doc.blocks.iter().map(|b| &b.kind).collect();
    let code = |lang: Option<&str>, fence: Option<&str>| BlockKind::Code {
        lang: lang.map(str::to_string),
        fence: fence.map(str::to_string),
    };
    assert_eq!(kinds[0], &code(Some("rust"), Some("```")));
    assert_eq!(kinds[1], &code(None, Some("~~~~")));
    assert_eq!(kinds[2], &code(None, Some("```")));
    assert_eq!(kinds[3], &code(None, None));
    let doc = parse_str("~~~python\nx\n~~~\n");
    assert_eq!(doc.blocks[0].kind, code(Some("python"), Some("~~~")));
}

#[test]
fn unclosed_fence_runs_to_the_end_of_its_content() {
    let doc = parse_str("```\nopen\n\n");
    assert_eq!(source(&doc, &doc.blocks[0]), "```\nopen");
}

#[test]
fn extension_blocks_have_their_content() {
    let doc = parse_fixture("markdown/blocks.md");
    let table = find(&doc, "b12");
    assert!(table.children.is_empty() && table.spans.is_empty());
    assert_eq!(table.rows.len(), 2);
    assert_eq!(
        find(&doc, "b13").kind,
        BlockKind::Alert {
            alert: AlertKind::Warning
        }
    );
    assert_eq!(find(&doc, "b15").children.len(), 1);
}

#[test]
fn unreferenced_footnote_definition_stays_in_source_order() {
    let doc = parse_str("[^a]: one\n\ntext\n\n[^b]: two\n");
    let kinds: Vec<_> = doc.blocks.iter().map(|b| b.kind.clone()).collect();
    assert_eq!(
        kinds,
        [
            BlockKind::Footnote { label: "a".into() },
            BlockKind::Paragraph,
            BlockKind::Footnote { label: "b".into() }
        ]
    );
    check_shape(&doc);
}

#[test]
fn empty_and_blank_files_have_no_blocks() {
    assert!(parse_str("").blocks.is_empty());
    assert!(parse_str("\n\n  \n").blocks.is_empty());
    assert_eq!(parse_str("").kind, DocumentKind::Markdown);
}

#[test]
fn invalid_utf8_parses_over_the_decoded_text() {
    let bytes = b"# a\xFFb\n\nx\xC3\n\n- \x80\n";
    let doc = parse("bad.md", TextStore::from_bytes(bytes));
    check_shape(&doc);
    assert_eq!(source(&doc, &doc.blocks[0]), "# a\u{FFFD}b");
    assert_eq!(doc.blocks.len(), 3);
    let doc = parse(
        "bin",
        TextStore::from_bytes(&[0x90, 0x9B, 0x9C, 0xFF, 0xFE]),
    );
    check_shape(&doc);
}

#[test]
fn very_long_single_line_parses() {
    let line = format!(
        "# {}\n\n{}\n",
        "word ".repeat(200_000),
        "x".repeat(1_000_000)
    );
    let doc = parse_str(&line);
    check_shape(&doc);
    assert_eq!(doc.blocks.len(), 2);
    let doc = parse_str(&"a".repeat(2_000_000));
    assert_eq!(doc.blocks.len(), 1);
    check_shape(&doc);
}

fn depth(bs: &[Block]) -> usize {
    // Iterative, so the test itself cannot overflow.
    let mut max = 0;
    let mut work: Vec<(&Block, usize)> = bs.iter().map(|b| (b, 1)).collect();
    while let Some((b, d)) = work.pop() {
        max = max.max(d);
        work.extend(b.children.iter().map(|c| (c, d + 1)));
    }
    max
}

/// Run on a thread with the 2 MiB stack of a test thread; the document
/// drops inside the thread too.
fn on_small_stack(f: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new()
        .stack_size(2 * 1024 * 1024)
        .spawn(f)
        .unwrap()
        .join()
        .expect("no stack overflow, no panic");
}

#[test]
fn deep_nesting_fixture_is_capped_and_does_not_overflow() {
    on_small_stack(|| {
        let doc = parse_fixture("hostile/deep-nesting.md");
        check_ranges(&doc);
        assert!(depth(&doc.blocks) <= MAX_DEPTH + 1);
        assert!(depth(&doc.blocks) > 10);
        assert!(doc.clone() == doc, "clone and equality recurse too");
    });
}

#[test]
fn extreme_nesting_does_not_overflow() {
    on_small_stack(|| {
        for unit in ["> ", "- ", "1. ", "> - ", "* > "] {
            let src = format!("{}x\n", unit.repeat(50_000));
            let doc = parse_str(&src);
            check_ranges(&doc);
            assert!(depth(&doc.blocks) <= MAX_DEPTH + 1, "{unit:?}");
        }
    });
}

#[test]
fn nesting_below_the_cap_is_kept_whole() {
    let src = format!("{}x\n", "> ".repeat(16));
    let doc = parse_str(&src);
    assert_eq!(depth(&doc.blocks), 17);
}

#[test]
fn a_paragraphs_trailing_quote_marker_text_is_kept() {
    for (md, para) in [
        ("a\n    >", "a\n    >"),
        ("a\n    >\n", "a\n    >"),
        ("- a\n      >", "a\n      >"),
        ("> a\n>     >", "a\n>     >"),
    ] {
        let doc = parse_str(md);
        let paras: Vec<String> = flat(&doc)
            .into_iter()
            .filter(|(_, k, _)| k == "paragraph")
            .map(|(_, _, s)| s)
            .collect();
        assert_eq!(paras, [para], "{md:?}");
        let last = paragraph(&doc.blocks).spans.last().unwrap();
        assert_eq!(source_of(&doc, last.source), ">", "{md:?}");
    }
}

fn paragraph(bs: &[Block]) -> &Block {
    bs.iter()
        .find_map(|b| {
            if b.kind == BlockKind::Paragraph {
                return Some(b);
            }
            b.children
                .iter()
                .any(|c| c.kind == BlockKind::Paragraph || !c.children.is_empty())
                .then(|| paragraph(&b.children))
        })
        .expect("a paragraph")
}

fn source_of(doc: &Document, r: pathlamp_text::Range) -> &str {
    &doc.text.text()[r.start.offset..r.end.offset]
}
