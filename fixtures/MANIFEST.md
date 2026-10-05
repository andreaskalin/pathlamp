# Fixtures Manifest

Test fixtures for the codeless project. Fixtures are data: never
executed, never loaded by anything outside a test. Every file under
`fixtures/` except this one has exactly one row below; a test checks
that the table and the directory agree, and that every required
category appears. All files are original to this project, or copies of
its own root files, and are covered by the project licence (MIT).

Git must not normalise these files (see `.gitattributes`). The
hostile and invalid-UTF-8 files hold raw control bytes: never `cat`
them to a terminal; inspect with `od -c` or `xxd`.

| Path | Category | Purpose | Origin | Licence |
|------|----------|---------|--------|---------|
| markdown/prompt.md | markdown | Copy of the root prompt.md, a realistic markdown sample | This project | MIT |
| markdown/idea-review.md | markdown | Copy of the root idea-review.md, a realistic markdown sample | This project | MIT |
| markdown/nested-lists.md | nested lists | Seven levels; ordered, unordered and task items mixed; paragraphs and fenced code inside items | Synthetic, this project | MIT |
| markdown/wide-tables.md | wide tables | Tables with 10 and 16 columns, alignment markers, inline code, escaped pipes, wide characters, long unbreakable cells | Synthetic, this project | MIT |
| markdown/links.md | markdown links | Explicit, reference (full, collapsed, shortcut), angle, bare and www autolinks, images, a linked image, a footnote reference, and an undefined reference and footnote | Synthetic, this project | MIT |
| markdown/blocks.md | markdown | Every block kind, nested: ATX and setext headings, paragraphs, rule, ordered and bullet lists, task items, quotes with lazy continuation, fenced (backtick and tilde) and indented code, HTML block, table, alert, footnote | Synthetic, this project | MIT |
| markdown/inlines.md | markdown | 25 paragraphs of inline markup: emphasis, strong and strike (nested, both delimiter styles), inline code (backtick runs, padding), escapes, entities, multibyte text, unmatched delimiters, soft and hard breaks, inline HTML | Synthetic, this project | MIT |
| markdown/inlines-crlf.md | CRLF | Inline markup with soft and hard breaks (trailing spaces and backslash) on CRLF line endings | Synthetic, this project | MIT |
| markdown/outline.md | markdown | Headings for slugs: punctuation, Unicode, emoji, inline code, underscores, a leading number, duplicates, a literal `foo-1` colliding with a generated one, setext, headings in a quote and a list | Synthetic, this project | MIT |
| markdown/gfm.md | markdown | Front matter, tables (alignments, inline markup, escaped pipes, CJK cells), task items, all five alert kinds (one in lower case), footnote definitions with references | Synthetic, this project | MIT |
| text/long-words.txt | long words | Unbreakable tokens: URLs, identifiers, a German compound, a 600-character token, a URL over 400 characters | Synthetic, this project | MIT |
| text/emoji.txt | emoji | ZWJ sequences, VS16 and VS15 presentation, skin-tone modifiers, regional-indicator flags, keycap sequences | Synthetic, this project | MIT |
| text/cjk.txt | CJK | Chinese, Japanese and Korean text mixed with ASCII | Synthetic, this project | MIT |
| text/combining-chars.txt | combining characters | Decomposed text and stacked combining marks | Synthetic, this project | MIT |
| text/crlf.txt | CRLF | Every line ends in CRLF | Synthetic, this project | MIT |
| text/mixed-line-endings.txt | CRLF | LF, CRLF and a lone CR mixed, final line without a newline | Synthetic, this project | MIT |
| text/prose.txt | prose | Plain sentences for search: a rare word, `Doc`/`doc`/`DOC`, `doc` inside `docs`, regex metacharacters in prose | Synthetic, this project | MIT |
| hostile/invalid-utf8.txt | invalid UTF-8 | One labelled case per line: lone continuation, overlong forms, truncated sequences (also at end of file), FF, FE, surrogate, above U+10FFFF | Synthetic, this project | MIT |
| hostile/escape-sequences.txt | hostile escape/bidi | Valid UTF-8 with CSI, OSC 0, OSC 52, OSC 8, DCS, U+009B, BEL, backspace, NUL, DEL, bidi controls and zero-width characters | Synthetic, this project | MIT |
| hostile/c1-controls.bin | hostile escape/bidi | Raw 8-bit C1 bytes (0x90, 0x9B, 0x9C, 0x9D, 0x9F); invalid UTF-8 | Synthetic, this project | MIT |
| hostile/deep-nesting.md | hostile deep nesting | 10 000 nested block quotes, 10 000 nested list items and 3 000 alternating quote/list levels, each on one line | Synthetic, this project | MIT |

## Notes

- **Large file generator**: `cargo xtask gen-large --bytes <N> [--out <path>]` writes a deterministic UTF-8 file, by default to `target/fixtures/large.txt`. Nothing generated is committed. It is not part of `ci`.
- **No execution**: no fixture is executable; a test checks that git records every fixture as mode 100644.
