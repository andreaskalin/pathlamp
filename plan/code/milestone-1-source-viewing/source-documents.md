# Source files as documents

As a reader
I want a source file parsed into the same block-and-span model as
markdown
so that line numbers, search, marks and navigation all work in code
the way they already do in prose.

## Refinement

* New crate work in `codeless-source` (`docs/architecture.md`, Crates
  table: "Source and plain text → model; language detection"). Pure,
  no I/O: it takes text already read by `codeless-text` and returns a
  `Document`.
* Document kind `source` (`docs/architecture.md`, Document model). One
  `line` block per line of the file; each `line` block holds `token`
  spans, but in this story every line is a single `token` span with no
  class yet — classification is `source-highlighting`'s job.
* Every block and span carries its `source: Range` in byte offsets, so
  the existing position map (`offset`, `line`, `col`) works on source
  files exactly as on markdown, with no special-casing downstream.
* Language detection in the order given in the milestone's design
  notes: extension, file name, shebang, editor mode line. The detected
  language (or its absence) is a field on the document, read by later
  stories (highlighting, tree-sitter grammar selection) rather than
  re-detected by each of them.
* **Skimmed and brought up to date before dispatch (2026-10-11).**
  Today a source file opens as a document of kind `text` with `line`
  blocks and no spans to speak of (seen in a terminal: plain text,
  line numbers with `#`, search works; no colour, an empty contents
  pane, `] ]` does nothing). The crate `codeless-source` does not
  exist yet; whatever makes `text` documents today is the starting
  point, and plain text files stay kind `text`. The field is
  `language?` on the document (`docs/architecture.md`, Document
  model, added for this story): a lower-case language name, absent
  when none was detected (the story's `language: null` means absent).
  What decides between `source` and `text`: a file with a detected
  language, or with an extension that is not a prose one (`.txt`,
  `.log`, none with no shebang…), is `source`; settle the exact rule
  from what the viewer does with `text` today, write it in "As
  built", and keep every existing behaviour of text files (line
  numbers, search, selection, the cursor) working for `source`.
* A file with no detected language is still a valid `source` document:
  `line` blocks with unclassified `token` spans, so the viewer degrades
  to plain text with line numbers rather than failing.
* Binary files are out of scope here: `fs.classify` (existing command)
  already distinguishes text from binary; this story only handles
  files already classified as text.
* Reuses `codeless-text`'s line index and lossy UTF-8 handling; does
  not reimplement offset/line/col conversion.

## Acceptance criteria

- [ ] `codeless run doc.parse path=src/main.rs` returns a document of
      kind `source` with one block per line and the file's total line
      count.
- [ ] Every block and span in the result carries a `source` range whose
      `start.offset`/`end.offset` round-trips through the position map
      to the same `line`/`col` as counted by hand on a fixture file.
- [ ] A `.py` file is detected as Python by extension; a `Dockerfile`
      (no extension) is detected by file name; a shebang-only script
      named `run` is detected from its first line.
- [ ] A file with an unknown extension and no shebang parses
      successfully with `language: null` and unclassified spans, not
      an error.
- [ ] Property test: for any fixture file, splitting the parsed
      `line` blocks' `source` ranges and re-joining them by offset
      reproduces the original byte content exactly.

## Execution notes

* **Crates:** codeless-source, codeless-model.
* **Commands:** doc.parse (existing, extended to handle kind `source`).
* **Depends on:** none.
* **Model:** sonnet.

## As built

* `codeless-source` (depends on `codeless-model` and `codeless-text`
  only, like `codeless-markdown`): `detect_language(path, text)`,
  `is_source(path, text)`, `parse(path, text)`. `codeless-model`
  gained `Document::language: Option<String>` (`skip_serializing_if`
  `Option::is_none`, like `front_matter`, so it is absent, never
  `null`) and `Document::with_language`.
* Detection order, as in the milestone notes: extension
  (case-insensitive, last one only), whole file name (`Dockerfile`,
  `Dockerfile.*`, `Makefile`, `Rakefile`, `.bashrc`,
  `CMakeLists.txt`, ...), `#!` first line (`env`, its options and
  `VAR=` words skipped, version digits dropped: `python3.11` is
  `python`), then an Emacs `-*- mode: X -*-` / `-*- X -*-` or a vim
  `vim:`/`vi:`/`ex:` line with `ft=`/`filetype=` in the first or last
  five lines. A mode line can only name a language that exists in the
  extension table; `text` or an unknown mode names nothing. All
  tables are `const` slices in `detect.rs`.
* `source` or `text`: a markdown file stays markdown (decided first,
  in core); otherwise `source` if a language was detected or the file
  has an extension that is not a prose one (`txt text log csv tsv rst
  adoc org env`, the `Text` list of `codeless-fs`, copied because this
  crate may not depend on it); a file without an extension and
  without a language, and a prose-extension file without one, is
  `text`. So an unknown extension (`data.frobnicate`) is `source`
  without a language. Note: `fs.classify` still reports `text` for an
  unknown extension; the two disagree there, which only affects what
  `fs.classify` says, not what opens.
* Language names are lower case. For `rust javascript typescript
  python shell c cpp go ruby java json toml yaml html css sql diff`
  they are exactly `codeless-highlight`'s canonical `LanguageId`s, so
  `resolve_language(name)` maps them directly. The others (`php
  perl lua r kotlin scala swift csharp haskell ocaml elixir erlang
  clojure dart zig fish powershell batch xml scss sass less ini latex
  cmake makefile dockerfile`) are the plain names; the highlighter's
  `syntax_for` falls back to `find_syntax_by_token(name)` and then
  plain text, so `source-highlighting` decides which to map.
* Lines: as for `text` documents, a `line` block's `source` is the
  line's text without its terminator (`\n`, `\r\n` and a lone `\r`
  all work; so do a missing final newline and an empty file, which
  has one empty line). The terminators are exactly the gaps between
  ranges; the property test re-joins ranges plus gaps and gets the
  text back. Each non-empty line has one `token` span with the same
  range and no class; an empty line has none.
* `doc.parse` (and so `doc.open`, `codeless run`, the viewer) opens
  these as `source` through `parse_text` in `codeless-core`. The
  `fs.classify` description no longer says `doc.parse` opens source
  as `text`. No new command, no new dependency.
* Existing test changed: `extensionless_files_are_sniffed`
  (`crates/codeless-core/tests/commands.rs`): a `#!/bin/sh` file named
  `NOTES` is now `source` (shebang), not `text`.
* Outside the story's crates: a `line` block with `token` spans was
  laid out like a paragraph (wrapped, whitespace collapsed), which
  broke `option_toggles` in `codeless-tui`. `codeless-layout`'s
  `fallback.rs` now lays out a `line` block whose spans are all
  `token` spans as its source text, as a line without spans always
  was (`is_token_line`, plus a test). Directory entries, which are
  `line` blocks with link spans, are unchanged.
