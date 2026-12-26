# Line numbers in markdown

As a reader who works with an agent
I want the source line numbers beside a markdown document
so that I can say `README.md:42`.

## Refinement

From the backlog, as it stood 2026-12-26:

* **Line numbers in markdown**: `view.line_numbers` (`#`, `- N`) draws
  a gutter in a markdown document too, with the source line number on
  the first row of each line from the file (a reflowed paragraph shows
  the line it starts at), so a reader can say `README.md:42` to an
  agent. Today `#` says `view.line_numbers: on` in markdown and shows
  nothing (by design since 2026-10-07, `docs/configuration.md`, "Line
  numbers"). Decided by Andreas, 2026-12-16 (option 3 of three; the
  others: say that markdown has none, or flip the code-block numbers);
  waits until 0.2 and 0.3 are done: no features before them. About 3
  to 5 points; the layout's source mapping is there.
* **Line numbers in markdown.** Wanted by Andreas (2026-10-17, nav 4's
  demo; "I want, but not now"). `#` (`view.line_numbers`) draws a
  gutter for source and text files only; in a markdown file it does
  nothing, silently, although the status line shows the source line.
  Rendered markdown has no one row per source line (wrapped paragraphs,
  tables, markup that renders nothing), so the gutter would show the
  source line on the first row that line starts, and blank otherwise.
  At least `#` should say why it does nothing until then.

## Acceptance criteria

- [ ] With `view.line_numbers` on, the first row of each source line shown
      in a markdown document has its number.
- [ ] Rows that continue a line have an empty gutter; tables and code
      blocks have right numbers (property test against the position map).
- [ ] `docs/configuration.md` says how it works.

## Execution notes

* **Crates:** pathlamp-layout, pathlamp-tui.
* **Depends on:** nothing.
* **Split roles** (P100).
* **Model:** sonnet.
