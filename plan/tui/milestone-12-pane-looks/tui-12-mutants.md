# tui 12's surviving mutants

As a maintainer
I want a test for each mutant that survived tui 12's milestone-end run
so that the middle cut and the pane rows' edges are pinned.

## Refinement

* The run of 2026-12-07 (`notes.md`, "Mutants, 2026-12-07") left 10
  survivors:
  * `crates/codeless-text/src/cut.rs:34:24: replace > with >= in cut_middle`
  * `crates/codeless-text/src/cut.rs:36:36: replace > with >= in cut_middle`
  * `crates/codeless-text/src/cut.rs:36:53: replace < with <= in cut_middle`
  * `crates/codeless-layout/src/directory.rs:35:9: delete field children from struct Block expression in lay_out`
  * `crates/codeless-tui/src/dir_pane.rs:132:18: replace || with && in draw`
  * `crates/codeless-tui/src/history.rs:193:27: replace == with != in draw`
  * `crates/codeless-tui/src/pane_rows.rs:70:18: replace || with && in draw`
  * `crates/codeless-tui/src/pane_rows.rs:70:26: replace < with == in draw`
  * `crates/codeless-tui/src/pane_rows.rs:70:26: replace < with <= in draw`
  * `crates/codeless-tui/src/pane_rows.rs:146:14: replace > with < in mark_cut`
* What they say, read before writing tests:
  * `cut.rs` `cut_middle`: the edges of the extension rule are not
    tested: a dot at index 0 (`.bashrc`), a dot at index 1, and an
    extension exactly as wide as the room.
  * `directory.rs:35`: the laid-out block's `children` are not
    checked (a folded or unfolded folder's entries in the layout).
  * `pane_rows.rs:70` and `dir_pane.rs:132` (`draw`'s early return):
    a pane of width 1 or with a single row is not drawn at all, and
    nothing tests it; `pane_rows.rs:146` (`mark_cut`): a wide
    character split by the mark is not tested at the first column and
    at a later one.
  * `history.rs:193`: the history pane's current entry (`on`) is not
    checked in a test of the drawn pane.
* Tests only; if a test shows a real bug, fix it in the same story with
  a `red:` commit, and say so in "As built". Re-run `cargo mutants` on
  the touched functions to show them caught.
* **Split roles:** none. **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [x] A test for each survivor, or a reason in "As built" that it is
      equivalent; `cargo mutants` scoped to the survivors' functions
      misses none of the others.

## Execution notes

* **Crates:** codeless-text (`cut.rs`), codeless-layout
  (`directory.rs`), codeless-tui (`pane_rows.rs`, `dir_pane.rs`,
  `history.rs`).
* **Depends on:** nothing open.
* **Model:** sonnet.

## As built

Tests only; no bug found, so no `red:` commit (the tests pin existing
behaviour and pass at once; `cargo xtask red` needs `--allow-none`).
Each new test was checked by applying its mutant by hand: it fails
with the mutant and passes without.

* `crates/codeless-text/tests/cut_middle_edges.rs`: an extension
  exactly as wide as the room the mark leaves (`ab…s` of
  `abcdefghijklmnop.rs` in 4 columns, not `….rs`) kills
  `cut.rs:36:53` (`<` to `<=`); one column narrower keeps the whole
  extension; a dot at the first character and a lone dot at the second
  are pinned as cut like any text.
* `crates/codeless-tui/src/pane_rows.rs` (new tests in its test
  module): a body of two rows (title and one entry) draws the entry,
  which kills `pane_rows.rs:70:26` (`<` to `<=` and `<` to `==`); a
  wide character ending where the ellipsis starts, at a later column
  than the first, is blanked, which kills `pane_rows.rs:146:14` (`>` to
  `<`); an Ascii ellipsis (`...`) with one column left for the text is
  clipped to it, not into the divider, which kills `pane_rows.rs:149:56`
  (`end - start` to `end + start`, found by the proof run).
* `crates/codeless-tui/tests/history_cursor_row.rs`: through
  `render_screen`, only the cursor's row of the history pane is bold
  (the `cursor.line` overlay), over its whole room, whichever entry is
  current; kills `history.rs:193:27`.

Equivalent mutants, with no test:

* `cut.rs:34:24` (`i > 0` to `i >= 0`): `rfind` gives the last dot, so
  the filter only matters when the one dot is at index 0; the
  "extension" is then the whole text, wider than `width`, hence wider
  than `avail`, and the `ext_width < avail` test refuses it anyway.
* `cut.rs:36:36` (`ext_width > 0` to `>= 0`): with an extension width
  of 0 the budget is `(avail / 2).max(0)`, which is `avail / 2`, the
  else branch's value.
* `directory.rs:35:9` (`children: Vec::new()` deleted): `own` is only
  read for its id, source range and spans (`lay_out_prefixed`,
  `inline::spans`); no code on that path reads `children`, and the
  children are laid out from `block.children` below. The mutant only
  clones the subtree for nothing.
* `pane_rows.rs:70:18` (`||` to `&&`): with no room (`room == 0`) every
  write is of zero columns (`set_string` of nothing, `put` returns at
  once, `mark_cut` has `end - start == 0`), and with fewer than two
  rows `1..rows` is empty; either way nothing is written.
* `pane_rows.rs:146:14` (`start > from` to `>=`, found by the proof
  run): at `start == from` the cell read is the one before the text,
  the fold column's blank or the marker, always one column wide, so
  nothing is blanked.
* `dir_pane.rs:132:18` and `history.rs:175:18` (`||` to `&&`): the same: with no room or no
  body `list` is empty or `pane_rows::draw` returns or writes nothing;
  nothing in between panics.

Proof, scoped `cargo mutants -j 2`: codeless-text `cut.rs`
(`cut_middle`) "24 mutants tested in 17s: 2 missed, 22 caught" (the two
missed are `cut.rs:34:24` and `36:36`, argued above). codeless-layout
`directory.rs` (`lay_out`) "5 mutants tested in 3m: 1 missed, 4
caught" (`directory.rs:35:9`, argued above). codeless-tui
`pane_rows.rs`, `dir_pane.rs`, `history.rs` (`draw|mark_cut`) "48
mutants tested in 23m: 5 missed, 43 caught"; the five are
`dir_pane.rs:132:18`, `history.rs:175:18`, `pane_rows.rs:70:18` and
`146:14` (all argued above) and `pane_rows.rs:149:56`, for which a test
was added afterwards; the re-run on `pane_rows.rs` (`mark_cut`, 14
mutants) misses only `146:14`. No bug was found.
