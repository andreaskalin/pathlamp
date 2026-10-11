# Highlighting source files

As a reader
I want a source file's tokens classified and coloured by the same
highlighter markdown uses
so that reading code in the pager looks as good as reading it in an
editor, with no second highlighting engine to maintain.

## Refinement

* **Rewritten before dispatch (2026-10-11); the first version was
  older than the highlighting that exists.** Markdown 4 built lazy
  highlighting as a job: `Session::highlight` starts it for an open
  document, a worker highlights the code of its fenced blocks a chunk
  at a time, nearest the viewport first, keeping the parser's state at
  checkpoints, and each chunk's token spans arrive as `doc.progressed`
  (`crates/codeless-core/src/highlight.rs`). Tokens are not stored in
  the document and `doc.parse` does not return them. `codeless render
  --color` consumes the events and colours code blocks.
* This story makes that job cover a `source` document: the whole file
  is one run of code in the document's `language` (from
  `source-documents`), chunked and checkpointed exactly as a code
  block is. A `source` document with no language, or one the
  highlighter does not know, has nothing to highlight: the job
  finishes at once with no tokens and no error. No second
  highlighting path, no stored spans, no new command.
* `codeless render --color always FILE` then colours a source file,
  because it already waits for the job and paints its tokens; where it
  only looks at code blocks today, it looks at a source document's
  lines too.
* Classes are the theme's (`token.keyword`, `token.string`,
  `token.comment`, …) as for code blocks.
* The cost is measured here, as the first version asked: a large
  file's cold start, and that a chunk far down the file starts from
  the nearest checkpoint, not from line 1.
* The viewer painting the tokens is `viewer-colours-code`, the next
  story; here the viewer shows a source file as before.
* Out of scope: choosing syntaxes, tree-sitter highlighting, long
  lines (`long-lines`).

## Acceptance criteria

- [ ] The highlighting job of a `source` document with language
      `rust` publishes `doc.progressed` chunks whose tokens include
      `token.keyword`, `token.string` and `token.comment`, at the
      byte ranges of a hand-checked fixture.
- [ ] The chunks nearest the viewport given come first; the whole
      file is covered when the job finishes, and its result says how
      many lines were highlighted.
- [ ] A `source` document with no language, and one whose language
      the highlighter does not know, finish at once with no tokens
      and no error.
- [ ] `codeless render --color always` of a Rust, a Python and a
      shell fixture colours keywords, strings and comments; with
      `--color never` the output is what it was.
- [ ] On a fixture of 10 000 lines or more, highlighting a chunk far
      down the file starts from the nearest checkpoint (an
      instrumented counter of lines parsed), and the cold-start time
      is recorded in "As built".
- [ ] A markdown document's code blocks are highlighted as before
      (the existing tests pass untouched).

## Execution notes

* **Crates:** codeless-core (`highlight.rs`), codeless (`render.rs`).
* **Commands:** none new (the job `doc.highlight` covers `source`
  documents).
* **Depends on:** source-documents.
* **Model:** sonnet.

## As built

* One mechanism: `units(document)` in `codeless-core`'s `highlight.rs`
  returns the one `Unit` of a `source` document (all its `line`
  blocks, in the document's language, document line `i` for block `i`)
  or the fenced blocks of any other kind. The worker loop, now
  `highlight_chunks`, is generic over `Highlighter` (it was fixed to
  syntect) so a unit test can count the lines a highlighter is given;
  it hands each chunk to a `publish` closure, and `run` is the closure
  that checks cancellation and publishes `doc.progressed`. Token
  offsets are those of the document text; a `line` block's range is
  its line without the terminator, so tokens never reach a `\r` or
  `\n`.
* Not known is what a fence does: `resolve_language(language)` returns
  `None` (no language, `lua`, `makefile`, ... which the highlighter has
  no id for), so there is no unit, the job finishes at once with
  `lines: 0` and no chunk. Only the ids `resolve_language` knows
  (`rust python shell c cpp go ruby java json toml yaml html css sql
  diff javascript typescript`) are highlighted; the plain-name
  languages of `source-documents` (`php lua ...`) are not, and no
  alias was added.
* `render`: layout gives a source line's text the class `text`, and
  `apply_tokens` only classes `code.block` runs, so `render.rs` turns
  those runs into `code.block` for a source document that has tokens
  (a file with none keeps plain text, so an unknown language is not
  tinted). The viewer will not need this: it paints through the
  position map.
* The checkpoint test is a unit test in `highlight.rs` (a counting
  highlighter on a 12 000 line generated file, viewport at the end):
  the cold first chunk replays the 11 500 lines before it once, every
  later chunk replays none, so the total is `lines + (lines - 500)`,
  not one replay per chunk.
* Cold start, observed by hand once each, `codeless render --color
  always` of a generated 20 000 line Rust file (one-line functions
  with a string and a comment, ~1.1 MB): debug build 17.9 s, release
  build 2.3 s for the whole job and render (plain, `--color never`,
  release: 0.4 s). Render waits for every chunk; the viewer shows
  the first chunk after the cold replay up to the viewport's chunk
  only.
* `docs/configuration.md` says `render --color` colours a source
  file's code. No new command, option or dependency.
