# Large files

As a reader
I want a very large file to show its first screen immediately,
without codeless reading the whole file first
so that opening a gigabyte log or document does not make me wait.

## Refinement

* Lazy line index: instead of reading and parsing the whole file up
  front, scan it in bounded chunks to build an index of line-start
  byte offsets incrementally, so the first screen needs only the
  chunks covering the visible range.
* Paged loading: the text store loads file content in bounded-size
  pages, keyed by byte-offset range, on demand — not the whole file
  into memory at once.
* Bounded memory: memory used to hold an open large file's pages
  stays bounded regardless of file size; pages outside the current
  working set are evicted and re-read on demand.
* Full markdown block parsing (comrak) works on a whole document at
  once, so it cannot itself be made lazy. The resolution: the first
  screen is served straight from the lazy line index as raw,
  unparsed, unhighlighted lines — the same progressive-enhancement
  pattern already used for code-intelligence tiers — while full
  block-level parsing runs as a background job and upgrades the
  document once it completes.
* This lazy path activates only above a documented size threshold
  (choose and record a concrete value when implementing); files
  below it parse fully and immediately, exactly as before this
  story, with no paging behaviour observable.

## Measured 2026-10-12 (orchestrator, during code 1 long-lines)

Release build, `codeless render --width 100`, the whole document laid
out at once: a 5.8 MB source file of 70 000 ordinary lines takes 2.4 s
and 0.7 GB; a 5.2 MB file of one line takes 1.8 s and 1.4 GB. The
viewer's first paint costs the same. Highlighting is not the cost (it
is a job, and a guarded line is skipped). Skim this story against
these numbers before it is dispatched: laying out only what is near
the view is what it has to bring, for source files too.

## Adjusted (2026-10-15, against the code)

Checked against `main` at `96a4297`. **The story as written is
split.** This file keeps its name and becomes the first half, the
compact layout; the second half is `viewport-layout.md`; what is left
of the original went to the backlog, "Large files beyond memory"
(P58, Andreas, 2026-10-15). The
refinement above no longer applies; the criteria below replace the
original ones.

* **Where the measured cost is.** Reading and parsing are cheap:
  `std::fs::read`, `TextStore::from_bytes` and `Document::from_text`
  (one `line` block and, for `source`, one `token` span per line) are
  linear and small. The 0.7 GB for 5.8 MB is the layout's
  representation: `codeless-layout/src/builder.rs::push` makes one
  `Item` **per grapheme** with an owned `class: String` and an owned
  `link: Option<String>` each (`fallback.rs::source_lines` pushes a
  `line` block grapheme by grapheme), and `map.rs`'s `PositionMap`
  keeps one `Unit` per grapheme in `Vec<Vec<Unit>>` plus a sorted
  `Entry { start, line, col, end }` index: well over 100 bytes per
  source byte, and the time is allocating them. Consecutive items with
  the same class and link already share one `Run` (`builder.rs`), so
  `Layout::lines` is not the problem; the units are. That is why the
  one-line file costs more than the 70 000-line one. The view then
  doubles it: `DocView::lay_out` lays out twice when line numbers are
  on (once to count the gutter, once at the narrower width). Search
  scans the whole document too (`plan/journal.md`, wrinkles), a matter for
  search.
* **What the story got wrong.** A lazy line index, a paged text store
  and bounded memory for a 1 GB file are a change to the document
  model: `Document.text` is the file's content, `doc.parse` returns
  the whole document, every block has its source range, and offsets
  are file bytes. None of that can be paged without a contract
  change, and a 1 GB `text` document would be 12 million blocks
  before any layout. Progressive parsing of markdown ("raw lines first,
  blocks later") would show a document that changes shape under the
  reader, against the model, for a problem that is not where the
  story thought. The character device criterion belongs to what
  `doc.open` accepts: moved to stdin-input. "A file below the
  threshold behaves as before" has no threshold any more.
* **This story: a compact layout.** The same API (`Layout`, `Line`,
  `Run`, `PositionMap::to_cell`, `to_source`, `units`, `line`,
  `layout`, `layout_blocks`, `layout_block`, `layout_record`), the same
  lines and the same mapping, at a fraction of the memory and time:
  1. *Classes and links interned*: an `Item` and a `Unit` carry a
     small id into a per-layout table of class names and link ids,
     not a `String`; `Run` keeps its `class: String` (contract) and is
     made once per run as today.
  2. *Units coalesced*: a stretch of consecutive graphemes that map
     linearly (each one cell wide and one byte of source, in order:
     ASCII text, the common case) is one unit with a "linear" flag,
     so `to_cell` and `to_source` compute inside it instead of
     storing a unit per grapheme. A wide grapheme, a tab, a replaced
     control character, an entity or an escape stays a unit of its own,
     as the module documentation defines them; `units()` still reports
     one `LineUnit` per grapheme (it is what `codeless-tui`'s column
     cursor and selection iterate), expanded on the fly.
  3. *The index*: `Entry` becomes a compact sorted array built from
     the units (or a binary search over the lines' first offsets with
     a scan inside the line), not a second copy of every unit.
  4. *One layout per `lay_out`*: the gutter width comes from
     `source_lines` (`gutter::width(self.source_lines)`), which the
     closure can return without laying out: `DocView::lay_out`
     computes the gutter first and lays out once
     (`codeless-tui/src/view.rs`). A small change in the view, no
     behaviour change.
  The property tests of `codeless-layout` are the net: the round-trip
  laws in `map.rs`'s module documentation must hold as before, and
  every existing snapshot is unchanged.
* **Tests.** The existing layout and TUI suites unchanged (the proof
  that the API and the lines are the same); new property tests in
  `crates/codeless-layout/tests/map_compact.rs`: for any text and
  width, `to_cell`, `to_source` and `units` agree with a reference
  implementation that keeps one unit per grapheme (the old code, kept
  in the test as the oracle); a size test: laying out a generated
  50 000-line ASCII `text` document at width 100 makes at most
  `lines + runs` units as `PositionMap::unit_count()` (a new, cheap
  `pub fn`) reports, and a wall-clock ceiling as long-lines' test has
  one. The orchestrator measures the 5.8 MB and the 5.2 MB file again
  (`codeless render --width 100`, release) and writes the numbers in
  "As built".
* **Contract:** none. `Layout`, `Line`, `Run` and the `PositionMap`
  functions keep their types; the document model is untouched.
* **Split roles: yes.** Layout's source mapping is exactly what
  changes; one agent writes the red commits (the oracle property
  tests), a second implements and may not change them.
* **Points:** 5 (was 5, for a different story). **Model:** opus.
* **Decided (P58): nothing in this milestone.** The question was: what a file
  beyond what memory allows should do. Recommended default: nothing
  in this milestone; this story and `viewport-layout` make a 50 MB log
  open in well under a second, and a paged text store goes to the
  backlog ("Large files beyond memory") with the note that it is a
  document-model change. If he wants a guard now: refuse a file above
  an option `doc.max_size` (say 256 MB) with `1003 doc.too_large` and
  the size in the message, a small addition to stdin-input's source
  check.

## Acceptance criteria

- [x] Property test (`codeless-layout`): for any document the
      generators of the existing layout properties make, at any width
      from 1 to 200, the compact `PositionMap`'s `to_cell`,
      `to_source` and `units` give the same answers as a reference
      that keeps one unit per grapheme, and the round-trip laws of
      the module documentation hold.
- [x] Every existing layout, render and TUI test and snapshot passes
      unchanged: the lines, runs, classes and links are the same.
- [x] A generated 50 000-line ASCII `text` document laid out at width
      100 has at most `lines + runs` units (`PositionMap::unit_count`),
      and lays out within a wall-clock ceiling in the test, as
      long-lines' guarded test is bounded.
- [x] A document of one 5 MB line lays out without a unit per
      grapheme: its unit count is bounded by the number of wrapped
      lines plus twice the non-linear graphemes in it (ruled: each
      one mid-line splits a linear stretch in two).
- [x] `DocView::lay_out` with line numbers on lays the document out
      once, not twice (a counting closure in a TUI test).

## Ruled (orchestrator, 2026-10-15, on the red commits)

* **Criterion 4's bound** is `lines + 2 × non-linear graphemes`, not
  `lines + non-linear`: a non-linear grapheme mid-line splits a linear
  stretch, so one line with one such grapheme needs three units. The
  criterion above is corrected.
* **Heap bounds** chosen by the test writer are accepted: at most 16
  bytes kept and 24 at the peak per source byte for the 50 000-line
  document, 16 kept for the one-line one, measured by a counting
  allocator in `tests/map_compact.rs`. The one-line document's peak is
  not bounded: the builder still holds a logical line's items while it
  wraps them (a limit to note in "As built", not to fix here).
* **The 20 s ceiling** (unoptimised) stays as a guard against a
  pathological slowdown only, as long-lines' guarded test is.
* **The oracle** is a frozen copy of today's `src/` under
  `tests/map_compact/oracle/`; the implementer never edits it. It
  compares the `Debug` text of lines, tables and code blocks, so it
  stays while layout output is meant to be unchanged: through
  viewport-layout. A story that changes layout output on purpose
  (ansi-input adds `Run.style`) removes the oracle and its test file in
  its own commit, saying so; it does not update the copy.
* **Internal unit tests** in `src/` (for example `paragraph.rs`'s use of
  `PositionMap::new(b.units)`) may be adapted to the new internals;
  the tests under `tests/` and the TUI test may not change.

## Execution notes

* **Crates:** codeless-layout (`builder.rs`, `map.rs`; nothing in
  its public types), codeless-tui (`view.rs`: one layout per
  `lay_out`).
* **Commands:** none; `view.render` and `codeless render` serve the
  result.
* **Depends on:** markdown/milestone-2. Runs in parallel with reload,
  re-anchor and stdin-input (disjoint crates); before viewport-layout
  and ansi-input, which touch `codeless-layout` too.
* **Model:** opus.
* **Points:** 5.

## As built (2026-10-15)

* **Interned classes and links.** An `Item` (`wrap.rs`) names its
  class and link by a `u32` into the builder's `Names` (a vector and a
  map, per builder, so a table cell's scratch builder has its own); the
  string is cloned once per `Run`, when `emit` starts one. Runs merge by
  comparing the ids. `Run` keeps `class: String`.
* **Coalesced units.** `map::Unit` has a `linear` flag: a linear unit
  stands for `width` units of one cell and one byte of source each, cell
  `col + i` showing byte `start + i`. `map::push_unit` joins a unit to
  the line's last one when both are one cell from one byte and they are
  contiguous in cells and in source; `Builder::emit` adds every text
  unit through it, so a line of plain ASCII is one unit, and a tab, a
  wide or multibyte grapheme, a replaced control character, a zero-width
  character or dropped whitespace at a wrap ends a stretch. Units that
  code blocks, frames, tables' unmapped text and prefixes build stay
  single (`Unit::single`). `units()` expands a stretch into one
  `LineUnit` per grapheme; `to_source` computes inside it.
* **The index.** `PositionMap` keeps the non-linear units in one array
  sorted as before and the linear ones in a second, with the furthest
  end so far (`reach`). `to_cell` takes the entries that can decide an
  offset (the last start at or before it and the first after it from
  each array, a linear stretch as the graphemes at those offsets, the
  walk back through linear entries stopping where `reach` shows no
  earlier entry reaches far enough) and decides over them exactly as the
  old one-entry-per-grapheme array did, so overlapping sources (a table
  cell shown twice) answer as before. With disjoint sources, as in any
  ordinary document, the walk is one step.
* **A fast path.** A printable ASCII grapheme after a printable ASCII
  one (or at a line's start) is its own text, one cell wide alone or
  joined, and is pushed without measuring; everything else is measured
  as before.
* **One layout per `lay_out`.** `show_document!` keeps the document's
  source line count in `DocView::document_lines`; the layout closure
  returns only the `Layout`. `lay_out` measures the gutter from that
  count first and lays the text column out once, at its own width.
* **Limits.** The builder still holds a logical line's items, one per
  grapheme with its own text `String`, while it wraps them: the peak of
  a document of one long line is not bounded (the 5 MB line below peaks
  at 0.88 GB, the items being most of it). A source document's model
  (a `token` span per line, highlighting) costs about as much again as
  the text's layout and is not touched here. `to_cell` builds a small
  vector per call. `PROPTEST_CASES` does not raise the case count of
  `map_compact.rs`, whose `proptest!` block sets 128 cases itself.
* **Measured** (release, `codeless render --width 100 >/dev/null`,
  `/usr/bin/time -v`, three runs each, "before" built from `main` at
  `ad47be1`; output byte for byte the same):

  | file | before | after |
  |---|---|---|
  | 5.9 MB `.rs`, 70 000 lines | 3.9–7.4 s, 688 MB | 0.8–1.0 s, 525 MB |
  | the same as `.txt` (one run) | 2.4 s, 794 MB | 0.63 s, 260 MB |
  | 5.0 MB `.txt`, one line | 1.6 s, 1350 MB | 0.48 s, 882 MB |

  The `.rs` "before" times varied with the machine's load; the
  orchestrator's 2.4 s of 2026-10-12 is the same order.

Verified by the orchestrator (2026-10-15): output byte for byte the
same as before on the three measurement files and on
`docs/architecture.md` at widths 40 and 200; `map_compact` at 2000
cases and every layout property at 3000 hold (two older tests,
`block_modes.rs` `a_mode_never_loses_text` and `code_frames.rs`
`code_in_containers_shows_every_character_once_and_no_prefix`, abort
at 3000 cases with too many generator rejects, untouched by this
story: in the backlog). Mutants: 113, 8 missed. Two only turn the
ASCII fast path off and are equivalent; `unit_count` returning 0 or 1
is caught by two exact counts in `tests/position_map.rs`; four in
`candidates` were a push of the grapheme after the offset that
`to_cell` never needs, removed. Then 69 mutants of `map.rs`, none
missed.
