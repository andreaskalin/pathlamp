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

- [ ] A test for each survivor, or a reason in "As built" that it is
      equivalent; `cargo mutants` scoped to the survivors' functions
      misses none of the others.

## Execution notes

* **Crates:** codeless-text (`cut.rs`), codeless-layout
  (`directory.rs`), codeless-tui (`pane_rows.rs`, `dir_pane.rs`,
  `history.rs`).
* **Depends on:** nothing open.
* **Model:** sonnet.
