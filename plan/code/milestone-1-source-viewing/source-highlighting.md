# Highlighting source files

As a reader
I want a source file's tokens classified and coloured by the same
highlighter markdown uses
so that reading code in the pager looks as good as reading it in an
editor, with no second highlighting engine to maintain.

## Refinement

* Feeds each `line` block from `source-documents` through the
  `Highlighter` trait implemented in the markdown track's
  `codeless-highlight` crate; this story supplies the language (from
  detection) and the line text, and receives back `token` spans with
  classes such as `token.keyword`, `token.string`, `token.comment`
  (`docs/architecture.md`, Document model: "Styling is by class").
  This story does not add a second highlighting path.
* Backing engine is syntect 5.3.0 (MIT, `default-fancy`, pure Rust, no
  Oniguruma C dependency) plus two-face 0.5.2 (MIT OR Apache-2.0) for
  its curated syntax set (`docs/research/code-intelligence.md`,
  section 1). This story does not choose or vendor the engine; it is a
  consumer of the trait.
* syntect parses line by line carrying state forward, so "highlight
  line 500" from cold needs state from line 1. Startup and large-file
  timing is CNV in the research; the usual mitigation is caching parse
  state every N lines, off the main thread. Measuring the cost and
  confirming the caching approach is part of this story.
* Highlighting must not block the main loop for longer than a frame
  (`docs/architecture.md`, Process model): over a size threshold,
  highlighting runs as a job, and the document shows plain
  unclassified spans first, upgraded in place when the job finishes.
* Out of scope: choosing which two-face syntaxes to enable and syntax
  licence acknowledgement text (both markdown-track concerns for
  `codeless-highlight`), and tree-sitter-based highlighting (not
  adopted for v1 per the research, section 1).

## Acceptance criteria

- [ ] `codeless run doc.parse path=src/main.rs` returns `token` spans
      classified as `token.keyword`, `token.string` and
      `token.comment` at least once each, matching a hand-checked
      fixture file.
- [ ] A file with no detected language returns spans with no token
      class, not an error.
- [ ] Opening a source fixture larger than the size threshold returns
      a document immediately with unclassified spans, followed by a
      `doc.reloaded`-style update once the highlighting job finishes,
      observed as a job event.
- [ ] A timing test on a large fixture file (10,000+ lines) records
      the cold-start highlighting cost and confirms the parse-state
      cache is used: spot-highlighting a line past the cache interval
      does not re-parse from line 1 (an instrumented call counter).

## Execution notes

* **Crates:** codeless-source.
* **Commands:** doc.parse (existing, extended: token classes on
  `source` documents).
* **Depends on:** source-documents.
* **Model:** sonnet.
