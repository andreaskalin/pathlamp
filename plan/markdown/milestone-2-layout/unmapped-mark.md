# A wrapped spacing mark maps to its source

As a reader
I want every cell the layout draws to point back at its source
so that selection, links and the current line work on any text,
combining marks included.

## Refinement

* Bug found by the property test `anything_lays_out_validly`
  (2026-10-07): the markdown `_\u{d46}*\u{11937}*` (`_െ*𑤷*`) at
  width 1 lays out as two lines. Line 1 holds only `𑤷` (U+11937, a
  spacing mark, category Mc, inside emphasis); its cell, line 1
  col 0, maps to no source offset. Line 0 (`_െ`) maps correctly.
* Wider widths put everything on one line and map correctly, so the
  fault is where wrapping starts a line with a mark that would
  normally join the cluster before it.
* Touches layout's source mapping: split roles (execution guide).

## Acceptance criteria

- [ ] The failing input is a committed regression test: a named
      unit test in `codeless-layout`'s tests, with the input and the
      width, checking that every non-prefix cell maps into its block
      and maps back to itself.
- [ ] Every cell of that layout maps into the source, and every
      source offset maps to a cell; `anything_lays_out_validly` and
      the other layout properties still pass.

## Execution notes

* **Crates:** codeless-layout.
* **Commands:** none.
* **Depends on:** layout-core, wrapping.
* **Model:** sonnet (split roles: one agent for the red test, one to
  implement).
