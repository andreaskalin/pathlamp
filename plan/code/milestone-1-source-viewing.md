# Milestone 1 — Source viewing

Goal: read source files comfortably, on Tier 0 alone: highlighted,
with line numbers, sane tab handling, and long lines that do not stall
the viewer. Nothing here needs an index, a grammar match, or a
language server; those are milestones 2 to 4. This milestone makes a
source file a first-class document, the same way markdown already is.

Phase: 4
Depends on: markdown/milestone-3, markdown/milestone-4, tui/milestone-6.

Demo:
```
codeless crates/codeless-text/src/lib.rs
codeless +120 src/main.rs
codeless src/main.rs:120:5
```

## Design notes (apply to all stories)

* Language detection order: file extension, then file name (for
  extension-less files such as `Makefile` or `Dockerfile`), then the
  first line (a `#!` shebang), then an editor mode line (Emacs
  `-*- mode: -*-` or a vim modeline). Detection returns one language
  or `None`; `None` still produces a valid `source` document, just
  without a syntax to highlight with.
* Tab width comes from, in order: `.editorconfig` through the `ec4rs`
  crate (Apache-2.0), then the `tabs.width` option, then a default of
  8. `.editorconfig`'s `charset` key is respected when expanding and
  sanitising the file's bytes.
* Very long lines (minified JS, generated files, single-line JSON) are
  guarded: beyond a length threshold, a line is not tokenised or
  highlighted, and the layout track lays it out in pieces rather than
  one unbroken run. This keeps a pathological file from stalling the
  main loop, which no command may block for longer than a frame
  (`docs/architecture.md`, Process model).
* Highlighting is done by the `Highlighter` trait and its syntect
  implementation from the markdown track's `codeless-highlight` crate
  (`docs/architecture.md`, Crates table); this track supplies the
  per-line token spans of a `source` document as its input and does
  not reimplement or fork it.
* Out of scope for this milestone: anything that needs a grammar
  match, an index, or a language server. A source file with an
  unrecognised extension is still a valid, readable, highlighted (if a
  syntax matches) document.

## Stories

* [x] [Source files as documents](milestone-1-source-viewing/source-documents.md) — 5 pts
* [x] [Highlighting source files](milestone-1-source-viewing/source-highlighting.md) — 3 pts
* [x] [The viewer colours code](milestone-1-source-viewing/viewer-colours-code.md) — 5 pts (found 2026-10-11)
* [x] [Tabs and editorconfig](milestone-1-source-viewing/tabs-and-editorconfig.md) — 5 pts
* [x] [Long lines](milestone-1-source-viewing/long-lines.md) — 3 pts
* [x] [Opening at a line](milestone-1-source-viewing/goto-line-arguments.md) — 2 pts
* [x] [CSV and TSV as tables](milestone-1-source-viewing/csv-tables.md) — 2 pts
* [x] [The record view shows the row under the cursor in a CSV file](milestone-1-source-viewing/csv-record-row.md) — 2 pts (found 2026-10-12)

Total: 27 pts

## Demo (2026-10-17)

Run by Andreas on the real chain: all three commands as written.
Milestone ticked. Covered by `crates/codeless/tests/open_at.rs`.
