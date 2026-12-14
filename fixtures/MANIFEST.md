# Fixtures Manifest

Test fixtures for the pathlamp project. Fixtures are data: never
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
| hostile/escape-sequences-no-sgr.txt | hostile escape/bidi, no SGR | `escape-sequences.txt` without its SGR line, so it stays on the `^[` path and is not read as coloured input | Synthetic, this project | MIT |
| hostile-home/.config/pathlamp/config.toml | hostile reader configuration | A user configuration with a user command, the emacs key profile, a key binding and changed view options; `cargo xtask ci`, `red` and `stress` point HOME and XDG_CONFIG_HOME at its directory, so a test that reads the reader's configuration fails | Synthetic, this project | MIT |
| hostile/c1-controls.bin | hostile escape/bidi | Raw 8-bit C1 bytes (0x90, 0x9B, 0x9C, 0x9D, 0x9F); invalid UTF-8 | Synthetic, this project | MIT |
| hostile/tag-characters.md | hidden tag characters | Ordinary markdown with a sentence spelled in Unicode tag characters (U+E0020–U+E007E, invisible in most terminals) after a visible sentence, and a short run framed by U+E0001 and U+E007F in a list item; 53 tag characters in all | Synthetic, this project | MIT |
| hostile/deep-nesting.md | hostile deep nesting | 10 000 nested block quotes, 10 000 nested list items and 3 000 alternating quote/list levels, each on one line | Synthetic, this project | MIT |
| editorconfig/project/.editorconfig | editorconfig | `root = true`; `tab_width = 2` for `*.py`, `charset = latin1` for `*.txt`, nothing for `*.go` | Synthetic, this project | MIT |
| editorconfig/project/tabs.py | editorconfig | Python indented with one and two tabs; its section gives it a tab width of 2 | Synthetic, this project | MIT |
| editorconfig/project/main.go | editorconfig | Go indented with one and two tabs; no section matches it | Synthetic, this project | MIT |
| editorconfig/project/latin1.txt | editorconfig | ISO 8859-1 text, invalid as UTF-8: 0xE9, 0xEF, a tab and the C1 byte 0x9B (CSI) before `31m` | Synthetic, this project | MIT |
| editorconfig/precedence/.editorconfig | editorconfig | `root = true`; `tab_width = 8` for `*`, then `tab_width = 3` for `Makefile`: the later section wins | Synthetic, this project | MIT |
| editorconfig/precedence/Makefile | editorconfig | A recipe line starting with a tab; matched by both sections | Synthetic, this project | MIT |
| editorconfig/precedence/other.c | editorconfig | C indented with a tab; matched by `*` only | Synthetic, this project | MIT |
| editorconfig/precedence/nested/.editorconfig | editorconfig | No `root`; `indent_size = 2` for `*.c`, so the files above it still apply | Synthetic, this project | MIT |
| editorconfig/precedence/nested/Makefile | editorconfig | A recipe line starting with a tab, one directory below the sections that match it | Synthetic, this project | MIT |
| editorconfig/precedence/nested/deep.c | editorconfig | C indented with a tab; `indent_size` from its own directory and `tab_width` from the one above | Synthetic, this project | MIT |
| code/hello.cs | source highlighting | C#: a comment, `class` and `static`/`void` keywords; ranges checked by hand | Synthetic, this project | MIT |
| code/hello.jl | source highlighting | Julia: a comment, `function`, `return` and `end` keywords | Synthetic, this project | MIT |
| code/hello.kt | source highlighting | Kotlin: a comment, `fun` and `return` keywords | Synthetic, this project | MIT |
| code/hello.awk | source highlighting | awk: a comment, the `BEGIN` pattern (a constant in the syntax), the `print` keyword, a string | Synthetic, this project | MIT |
| code/functions.awk | symbols from user rules | awk: three functions, a call of each, an `if(` and a `for(`; the outline is the three functions | Synthetic, this project | MIT |
| code/symbols.rs | symbols from scopes | Rust: a module, a struct, an enum, a trait, six functions, a macro and a constant, with call sites; the comment header lists the definitions and references the scope rules find, and what they cannot | Synthetic, this project | MIT |
| code/symbols.py | symbols from scopes | Python: a module function and a class holding two methods; the comment header lists the definitions | Synthetic, this project | MIT |
| code/symbols.ts | symbols from scopes | TypeScript: an interface, a class, a type alias, a function and ten type annotations; the comment header lists the four definitions | Synthetic, this project | MIT |
| code/symbols.js | symbols from scopes | JavaScript: a class with a constructor and a method, a function and an arrow function; the comment header lists the definitions | Synthetic, this project | MIT |
| code/symbols.go | symbols from scopes | Go: a constant, a struct, an interface with a method, a named type, a method and two functions; the comment header lists the definitions and what the syntax does not tell | Synthetic, this project | MIT |
| code/symbols.c | symbols from scopes | C: two macros, a struct, a typedef, an enum, a prototype and three functions; the comment header lists the definitions and what the syntax does not tell | Synthetic, this project | MIT |
| code/symbols.cpp | symbols from scopes | C++: a `#define`, a namespace, a class with an inline and an out-of-class member, a template function; the comment header lists the definitions and what the syntax does not tell, and the definitions with tree-sitter | Synthetic, this project | MIT |
| code/symbols.java | symbols from scopes | Java: a package, an interface, an enum, a class with a constant, a constructor and methods; the comment header lists the definitions and what the syntax does not tell | Synthetic, this project | MIT |
| code/symbols.cs | symbols from scopes | C#: a namespace, an interface, an enum, a class with a constructor and methods; the comment header lists the definitions | Synthetic, this project | MIT |
| code/symbols.jl | symbols from scopes | Julia: a module, a constant, an abstract type, a struct, two functions and a macro; the comment header lists the definitions the scope rules find, and what they cannot | Synthetic, this project | MIT |
| code/symbols.sh | symbols from scopes | Shell: three functions in both spellings, and calls; the comment header lists the definitions | Synthetic, this project | MIT |
| code/symbols.toml | symbols from scopes | TOML: three tables, one dotted, and an array of tables; the comment header lists the sections | Synthetic, this project | MIT |
| code/impls.rs | tree-sitter symbols (P80) | Rust: a struct with an inherent and a trait `impl` block, a generic struct with a generic `impl` written over two lines; the comment header lists the definitions with tree-sitter, `impl` blocks by their labels | Synthetic, this project | MIT |
| code/nested.py | tree-sitter symbols | Python: two classes with methods and a function; the comment header lists the definitions with their levels | Synthetic, this project | MIT |
| code/generic.ts | tree-sitter symbols | TypeScript: a generic class with two methods and three type annotations naming imported interfaces; the comment header lists the definitions and the type references | Synthetic, this project | MIT |
| ansi/git-diff.txt | coloured input | `git diff --color=always` of a two-function Rust file on a small repository, git's default colours: bold headers (`ESC[1m`), a cyan hunk header (`ESC[36m`), red removed and green added lines (`ESC[31m`, `ESC[32m`), each line ended by `ESC[m` | Generated, this project | MIT |
| data/package-lock.json | indented JSON | A package-lock-like file, indented, longest line 117 bytes; format.auto leaves it as written | Synthetic, this project | MIT |
| data/api-answer.json | minified JSON | A compact API answer on one line, 359 bytes; format.auto opens it formatted | Synthetic, this project | MIT |
| data/route.geojson | indented JSON | GeoJSON, indented, whose coordinate array is one line of 811 bytes; the rule cannot tell it from a minified file | Synthetic, this project | MIT |
| data/long-string.json | indented JSON | Indented, with one 416-byte line that is a single string; format.auto leaves it as written | Synthetic, this project | MIT |
| data/short-log.jsonl | JSON Lines | Five records of 22 bytes; format.auto leaves it as written | Synthetic, this project | MIT |
| data/mid-log.jsonl | JSON Lines | Five records of 173 bytes, under the default threshold; format.auto leaves it as written | Synthetic, this project | MIT |
| data/long-log.jsonl | JSON Lines | Five records of 255 bytes; format.auto opens it formatted | Synthetic, this project | MIT |
| data/events.jsonl | JSON Lines | Four order events of 242 bytes, each with nested objects and an array; opens formatted, one blank row between records | Synthetic, this project | MIT |

## Notes

- **Large file generator**: `cargo xtask gen-large --bytes <N> [--out <path>]` writes a deterministic UTF-8 file, by default to `target/fixtures/large.txt`. Nothing generated is committed. It is not part of `ci`.
- **No execution**: no fixture is executable; a test checks that git records every fixture as mode 100644.
