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
