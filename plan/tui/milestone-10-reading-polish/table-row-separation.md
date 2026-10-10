# Rows of a wrapped table can be told apart

As a reader
I want to see where each row of a table starts when its cells wrap
so that I do not read two rows as one.

## Refinement

* Found on the tui 6 demo (2026-10-10): when a table is shrunk and
  its cells wrap, nothing marks where a row begins. markless avoids
  the problem by never wrapping (it clips).
* Andreas on a rule between rows: it "would consume an entire row. A
  bit wasteful perhaps? Hard to tell without seeing it though."
* Candidates, cheapest in rows first:
  1. A mark in the table's left border on the first line of each row
     (`├` in Unicode, `+` in ASCII); costs no rows.
  2. The continuation lines of a row drawn dim; costs no rows, needs
     the `dim` attribute and falls away where it is missing.
  3. A rule between rows, only in a table where at least one row
     wraps; costs one line per row.
* **Build 1 and 3 behind an option and let Andreas choose the
  default by looking**: `view.table_rows = "mark" | "rule" | "none"`.
  A new option is not a contract change (`docs/configuration.md`).
* Rules and marks are drawn by `codeless-layout` and map to no
  source position, like a frame.

## Acceptance criteria

- [ ] With `view.table_rows = "mark"`, every row's first line has the
      mark in the left border and its other lines do not; the table
      takes as many lines as with `"none"`.
- [ ] With `"rule"`, a table with at least one wrapped row has a rule
      between rows; a table where no row wraps has none.
- [ ] Marks and rules map to no source position; the property
      `anything_lays_out_validly` still passes.
- [ ] The ASCII glyph set draws both.
- [ ] `config.set` changes it in a running viewer; the default is
      recorded in `docs/configuration.md` once Andreas has chosen.

## Execution notes

* **Crates:** codeless-layout (table.rs), codeless-core (the option),
  codeless-tui.
* **Commands:** none new; `config.set`, `config.toggle`.
* **Depends on:** markdown/milestone-3 tables.
* **Model:** sonnet (touches layout's source mapping: split roles).
