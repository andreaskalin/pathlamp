# The contents pane follows by position, not by line

## Refinement

As a reader of a file with several outline entries on one source line
I want the contents pane to follow my place and step between entries
so that the outline works in a file a program wrote on one line.

* New on 2026-12-14, found while adjusting format-outline. It needs
  nothing of the formatter and can go first.

## Adjusted (2026-12-14, against the code)

* **What the code does today.** `Toc` in
  `crates/pathlamp-tui/src/toc.rs` keeps for each heading only its
  source line (`Entry::line`, read from
  `h["location"]["pos"]["line"]` in `Toc::load`). The selected entry
  is "the last heading that starts at or before the cursor's source
  line"; `view.goto target=heading` in a source or diff document goes
  through `outline_target` in `crates/pathlamp-tui/src/motion.rs`,
  which takes `cursor_source_line()` and `Toc::step(line, count)`
  and then goes to a line. Markdown headings and one definition per
  line made that enough.
* **Why it fails.** Two entries on one source line cannot be told
  apart: the pane selects the last of them whatever the cursor is on,
  and stepping to the "next" one goes nowhere, since it is on the
  same line. A one-line JSON file has all its keys on line 1
  (format-outline); a minified JavaScript file has all its functions
  there today.
* **The change.** An entry also keeps the byte offset of its start
  (`h["location"]["pos"]["offset"]`, which `doc.outline` already
  returns: a location carries offset, line and column). Following
  compares offsets: the last heading that starts at or before the
  cursor's source offset, which is the column cursor's character when
  it is on, else the start of the row the cursor is on
  (`layout.lines[cursor].source.start.offset`; `cursor_place()` in
  `view.rs` has it). Stepping finds the next or previous entry by
  offset and goes to it by offset: the row that shows it
  (`show_place(line, Some(offset), …)`, the way a search hit is
  shown), not the first row of its line.
* **What must not change.** In a file with one entry per line, and
  in markdown, the selected entry and every step are what they are
  today (the pane's own tests and its property test in `toc.rs` stay
  as they are; a heading whose row starts after the heading's own
  offset, a wrapped or joined paragraph, still counts as reached).
  A cursor on a row above the first entry selects none, as now.
* **Files touched:** `crates/pathlamp-tui/src/toc.rs` (`Entry`,
  `load`, the following, `step`), `motion.rs` (`outline_target` and
  where its result is shown), `view.rs` only for a helper that names
  the cursor's offset; `crates/pathlamp-tui/tests/toc_same_line.rs`
  (new).
* **Split roles:** no (no mapping, no sanitising, no main loop).

## Acceptance criteria

- [x] In a source document with three outline entries on one long
      wrapped line, the contents pane selects the entry the cursor's
      row is in or after, and moving the cursor down a row past the
      next entry's start selects the next (tested on the virtual
      client with a stubbed outline, as `toc.rs`'s tests load one).
- [x] `view.goto target=heading direction=next` and `prev` step
      between those three entries, and the cursor lands on the row
      that shows the entry's start, also with `count=2`.
- [x] In a file with one entry per line, and in a markdown file, the
      selection and the steps are unchanged (the existing tests pass
      untouched; one property test: for outlines with distinct lines,
      following by offset and by line select the same entry).
- [x] A cursor above the first entry selects none.

## Execution notes

* **Depends on:** nothing.
* **Points:** 3.
* **Split roles:** no.
* **Model:** sonnet.

## As built

* `Entry` keeps `offset` (0 when the outline gives none). `Toc::reached`
  names the entry a place `(line, offset)` is at: among the entries on
  the cursor's line the last that starts at or before the offset, the
  first when it is before all of them; with none on the line, the last
  on an earlier line. Distinct lines therefore select exactly what the
  line comparison did (property test
  `with_distinct_lines_following_by_offset_selects_what_following_by_line_does`).
* `DocView::outline_place` (view.rs) gives the place: the column
  cursor's character, else the offset a goto placed the cursor at while
  it lies in the row, else the last offset the cursor's row shows (so a
  row that shows an entry's start is in that entry).
* `Toc::step(place, count)` returns a `Target`: the entry's line, and
  its offset only when another entry shares the line. Entries on the
  cursor's line step by index from the reached one; with none there it
  steps by line as `stepped` did. `outline_target` shows an offset
  target with `show_place`; a line-only target goes through `locate` as
  before, so files with one entry per line move exactly as today.
* A consequence worth knowing: with the cursor on the first row of a
  one-line file, alpha is already selected, so the first `next` goes to
  beta (as `next` on a line that holds a definition goes past it today).
* `step` now takes a `(line, offset)` place and returns a target, so
  the existing property test's calls changed to match; its assertions
  are the same. `pane.find` follows by place too but still goes to the
  entry's line (unchanged, out of scope).
* No contract changed.
