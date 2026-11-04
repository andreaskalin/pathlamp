# Long lines of a source file wrap

As a reader
I want a long line of a source or text file wrapped to the width
so that a long comment in a SQL file can be read without scrolling
sideways.

## Refinement

* **Found 2026-11-04** by Andreas, reading a SQL file with a very long
  comment in the release build: the line is cut at the window's edge.
  `W` (`view.wrap`) did nothing there: the command acts only on the
  table or code block under the cursor (1002 `view.no_wrap_block`
  elsewhere). The option `view.wrap` (default `true`, `-S` sets it
  false, as in less) is registered and documented, but its description
  says "Not yet in effect": nothing reads it. So a source or text
  document's lines (one `line` block each) are always chopped, and
  `view.hscroll` (`,` `.` and shift-left/right) is the only way to
  see the rest.
* **Decided by Andreas, 2026-11-04: wrap by default**, as the option
  already says and as less does. With `view.wrap` true a long line of
  a `source` or `text` document is broken at the width, as a code
  block's line is when it wraps (`codeless-layout/src/code.rs`'s
  `wrap`, the gutter showing the line number on the first row only,
  blank on the rows after). With `view.wrap` false (`-S`) the lines
  are chopped and scroll sideways, as today.
* **`W` outside a table or code block** flips wrapping for the whole
  document shown, for as long as the same revision is shown, as the
  per-block choice is kept; it no longer answers 1002 there. Inside a
  table or code block it acts on that block, as now. Its result names
  what it acted on (the block, or the document). The exact shape is
  the orchestrator's contract edit (`docs/command-signatures.md`,
  `view.wrap` row) before dispatch.
* **Markdown** is not changed: its paragraphs wrap already, and its
  code blocks and tables keep their own choice. Whether `view.wrap`
  false should also chop a markdown document's code blocks is not this
  story's.
* **What must keep working**: the cursor and column cursor on a
  wrapped row (`view.cursor`'s `offset`, "exact on a wrapped row"),
  the selection and `y` over a wrapped line (copying the source line,
  not the rows), search highlights across a row break, the position
  map in both directions, `view.hscroll` (no sideways scroll left when
  every line wraps), the windowed layout's height pass, and the
  long-line guard (`source.long_line_threshold`: a guarded line wraps
  too, uncoloured).
* **Adjust against the code before dispatch** (execution guide): where
  a `line` block is laid out today, and which tests pin chopping.
* **Split roles: yes**: it touches layout's source mapping. One agent
  writes the failing tests, the orchestrator checks them red, a
  second agent implements without editing them.
* **Points:** 5. **Model:** opus for the tests (property tests on the
  map), sonnet to implement.

## Acceptance criteria

- [ ] With `view.wrap` true (the default), a `source` or `text`
      document's line wider than the view is laid out on several
      rows; the gutter numbers the first row only; no row is wider
      than the view.
- [ ] Property test: for any text and width, every byte of every line
      is on exactly one row, rows of a line are in order, and the
      position map round-trips (offset → cell → offset) on wrapped
      rows.
- [ ] With `view.wrap` false or `-S`, lines are chopped and
      `view.hscroll` scrolls them, as before.
- [ ] `view.wrap` with the cursor outside a table or code block flips
      the whole document between wrapping and chopping and says so in
      its result; inside a block it acts on the block as before.
- [ ] The cursor, the column cursor, a selection and `y`, and search
      highlights behave on a wrapped line as on a wrapped code-block
      line (tests through `dispatch` and `view.render`).
- [ ] The option's description no longer says "Not yet in effect";
      `docs/configuration.md` and the generated `docs/commands.md`
      describe the behaviour.

## Execution notes

* **Crates:** codeless-layout, codeless-tui, codeless-config (the
  description), codeless-core if `view.wrap`'s result changes.
* **Commands:** changes view.wrap (outside a block); the option
  view.wrap comes into effect.
* **Depends on:** none.
