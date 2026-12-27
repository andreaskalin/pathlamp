//! Property tests: parse never panics and always yields valid, nested,
//! reproducible blocks.

use pathlamp_markdown::parse;
use pathlamp_model::{Block, Document};
use pathlamp_text::TextStore;
use proptest::prelude::*;

fn check(doc: &Document) -> Result<(), TestCaseError> {
    fn go(
        doc: &Document,
        bs: &[Block],
        parent: (usize, usize),
        ids: &mut Vec<String>,
    ) -> Result<(), TestCaseError> {
        let text = doc.text.text();
        let mut prev_end = parent.0;
        for b in bs {
            prop_assert!(b.source.start.offset >= prev_end, "siblings overlap");
            prev_end = b.source.end.offset;
            let (s, e) = (b.source.start, b.source.end);
            prop_assert!(s.offset <= e.offset && e.offset <= text.len());
            prop_assert!(text.is_char_boundary(s.offset) && text.is_char_boundary(e.offset));
            prop_assert_eq!(doc.text.offset_to_pos(s.offset).unwrap(), s);
            prop_assert_eq!(doc.text.offset_to_pos(e.offset).unwrap(), e);
            prop_assert!(parent.0 <= s.offset && e.offset <= parent.1);
            ids.push(b.id.clone());
            go(doc, &b.children, (s.offset, e.offset), ids)?;
        }
        Ok(())
    }
    prop_assert!(!doc.parse_failed, "{:?}", doc.text.text());
    let mut ids = Vec::new();
    go(doc, &doc.blocks, (0, doc.text.text().len()), &mut ids)?;
    let unique: std::collections::HashSet<_> = ids.iter().collect();
    prop_assert_eq!(unique.len(), ids.len());
    Ok(())
}

fn markdownish() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        lit("#"),
        lit("## "),
        lit(">"),
        lit("> "),
        lit("-"),
        lit("- "),
        lit("* "),
        lit("1. "),
        lit("2) "),
        lit("`"),
        lit("```"),
        lit("~~~"),
        lit("|"),
        lit("|---|"),
        lit("| a |\n|---|\n"),
        lit("| a |\r\n|---|\r\n"),
        lit("| a |\r|---|\r"),
        lit("\\|"),
        lit("\\\\|"),
        lit("x | y\n--|--\n"),
        // Rows that start elsewhere than their header.
        lit(" h | i\n --|--\n"),
        lit("   *a* \\| 日 | b\n"),
        lit("\t*a* | b\n"),
        lit("`\r\n"),
        lit("\u{feff}"),
        lit("<a\nb>"),
        lit("<a\r\n  b='1'>"),
        lit("<a\rb>"),
        lit("[a](\nu)"),
        lit("[a](u\r\n\"t\")"),
        lit("![a][\rr]"),
        lit("[a](u \"x\n"),
        lit("\n)"),
        lit("`p\nq`"),
        lit(":--"),
        lit("<div>"),
        lit("</div>"),
        lit("<!--"),
        lit("[x]"),
        lit("[ ]"),
        lit("- [ ]\n"),
        lit("- [x]\r\n\r\n  [z]: /z\r\n"),
        lit("[!NOTE]"),
        lit("[^1]: "),
        lit("[^1]"),
        lit("***"),
        lit("==="),
        lit("\n"),
        lit("\n\n"),
        lit("\r\n"),
        lit("\r"),
        lit("\t"),
        lit("    "),
        lit(" "),
        lit("\0"),
        lit("é"),
        lit("日本"),
        lit("😀"),
        lit("\u{301}"),
        "[a-z ]{0,6}",
    ];
    prop::collection::vec(piece, 0..60).prop_map(|v| v.concat())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(500))]

    #[test]
    fn markdownish_text_never_panics_and_ranges_are_valid(s in markdownish()) {
        let doc = parse("p.md", TextStore::from_bytes(s.as_bytes()));
        check(&doc)?;
        let again = parse("p.md", TextStore::from_bytes(s.as_bytes()));
        prop_assert_eq!(doc, again);
    }

    #[test]
    fn arbitrary_bytes_never_panic_and_ranges_are_valid(
        bytes in prop::collection::vec(any::<u8>(), 0..400)
    ) {
        let doc = parse("p.bin", TextStore::from_bytes(&bytes));
        check(&doc)?;
    }

    #[test]
    fn arbitrary_strings_never_panic(s in any::<String>()) {
        check(&parse("p.md", TextStore::from_bytes(s.as_bytes())))?;
    }
}

fn lit(s: &str) -> Just<String> {
    Just(s.to_string())
}
