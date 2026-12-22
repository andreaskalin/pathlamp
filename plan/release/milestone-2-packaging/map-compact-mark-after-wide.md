# The compact map breaks a line where its oracle does

As a reader of text with combining marks
I want a paragraph to wrap the same way whichever map lays it out
so that what I see does not depend on the size of the document.

## Refinement

* **Found 2026-12-21** in GitHub run 50794239471 on `main`, jobs
  `linux-no-tree-sitter`, `linux-arm64` and `linux-musl`: the property
  `anything_maps_as_the_oracle` in
  `crates/pathlamp-layout/tests/map_compact.rs` (line 326) failed. Minimal
  input: `md = "𱍐*ி*"`, `w = 2`, `tab_width: 0`, `join_lines: false`
  (seed `cc 0f6e7bbc999ca25197ae0ca07cda445e7773a667b179ed2840db961ee4394180`).
  A wide character (U+3134D) and then a combining mark (U+0BBF) in
  emphasis. The compact map gives two lines, `𱍐` then `ி`; the oracle gives
  one line with both runs.
* It is not known which one is right. A mark that joins the character
  before it across a style run is what join-within-run (graphemes join only
  within a style run and a row) settled; table-cell-width-per-run changed
  how the paragraph wrapper measures on 2026-12-20. Find which side differs
  from the rule the wrapper follows now, and fix that side.
* Near code-wrap-joined-cluster (a wrapped line of code is not wider than
  its width), but this is the wrapper of paragraphs, not of code.

## Acceptance criteria

- [x] The minimal input above is a regression case of the property (in its
      `.proptest-regressions` file or as its own test), and passes.
- [x] Which side was wrong, and why, is recorded here.
- [x] `anything_maps_as_the_oracle` passes 10 000 cases locally (20 000 were run).

## Execution notes

* **Crates:** pathlamp-layout. **Split roles** (P100).
* **Points:** 3. **Model:** sonnet.

## Test writer's notes (2026-12-22)

* **Reproduces locally**, on the first try, with `md = "𱍐*ி*"` (U+3134D,
  `*`, U+0BBF, `*`), `w = 2` and `Params { tab_width: 0, join_lines: false,
  code_line_numbers: false, glyphs: 0, mode: 0 }`. The other fields are
  not needed (the CI log cut them off; these defaults reproduce).
* **Test:** `a_mark_after_a_wide_character_maps_as_the_oracle` in
  `crates/pathlamp-layout/tests/map_compact.rs`, and the seed as a `cc`
  line in `map_compact.proptest-regressions` (new file). Red commit
  `36190f45`.
* **Compact map** (`new.lines`): two lines, `[𱍐 (text)]` over source
  0..5, and `[ி (emphasis)]` over source 5..9.
* **Oracle:** one line with two runs, `𱍐` (text) and `ி` (emphasis),
  source 0..9. The first assertion of `agrees_with_oracle` (the lines)
  fails; the later ones were not reached.
* **10 000 cases**, with the regressions file moved aside so the seed did
  not stop the run: `anything_maps_as_the_oracle` passed, and so did the
  other four properties at 10 000 cases each. No other failing input.

## As built (2026-12-22)

* **The oracle was the wrong side.** `tests/map_compact/oracle/` was frozen
  before join-within-run (a grapheme joins the one before it only inside a
  style run) and before the per-run wrap fixes of table-cell-width-per-run.
  Current `src/` follows the documented rules; `𱍐*ி*` at width 2 is two
  rows, as `src/` gives, not one row 3 cells wide.
* **Ported into the oracle**, keeping one unit per grapheme:
  * `builder.rs`: a grapheme joins the one before it only when class and
    link are the same (the join is reset at a run change); `follows`
    removed, so a table cell is measured from an empty line; items carry
    `measure` (width options) and `new_cluster`.
  * `wrap.rs`: what fits is decided by the cells a unit has on the line it
    goes on (`alone` at a row start, re-measured against the row's own
    style run while the row is stale); a word is fitted by placing its
    units on a copy of the line.
  * The oracle's code blocks had their own hard wrap; no divergence showed
    there, so it was left as it is.
* **Result:** `--test map_compact` passes, also with the property cases
  raised to 20 000 (the test hard-codes 128, so the count was raised in the
  file for the run only and restored; `PROPTEST_CASES` does not override it).
  `cargo test -p pathlamp-layout`, `cargo fmt --check` and clippy pass.
* The orchestrator fixed the test's premise (P100 allows it); no change to
  `src/`.
