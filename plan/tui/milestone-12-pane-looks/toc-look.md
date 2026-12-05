# The toc's arrows and colours

As a reader
I want the toc's fold arrows to look like arrows and its entries to
have the colours of their headings
so that I can see at a glance what folds and which level is which.

## Refinement

* **From Andreas, 2026-12-05:** the arrows `▾`/`▸` are so small they
  look like dots; markless colours its toc like the headings.
* Unicode tier: `▼ ` open, `▶ ` closed (U+25BC, U+25B6, text
  presentation: never followed by U+FE0F). Basic and Ascii keep
  `- `/`+ `. Changed once, in `pane_rows.rs`, so the directory pane
  gets the same.
* An entry of level N is drawn in the theme's `heading.N` style (the
  same resolution the document uses), the cursor row overlaid as now.
* A heading cut at the pane's edge ends in `…` (`...` in Ascii), so a
  cut can be seen.
* **Split roles:** none (pane-rows owns the sanitising). **Points:** 2.
  **Model:** sonnet.

## Acceptance criteria

- [ ] `view.render` of the toc in the Unicode tier shows `▼`/`▶`; in
      Ascii `-`/`+`.
- [ ] A level-2 entry has the foreground of `heading.2` in the
      rendered cells (a theme with distinct heading colours).
- [ ] A heading longer than the pane ends in `…` at its last column.

## Execution notes

* **Files:** `crates/codeless-tui/src/pane_rows.rs`, `toc.rs`, tests.
* **Depends on:** pane-rows.

## As built

* `pane_rows.rs`: the Unicode fold glyphs are `▼ `/`▶ `; `Look` has a
  new `ellipsis` field. When it is set and a row's text is cut at the
  room's edge, `mark_cut` ends the text in `…` (Unicode and Basic) or
  `...` (Ascii), in the style of the run that was cut; a wide character
  it would split is blanked. The toc sets it; the history pane does not
  (its `Look` has `ellipsis: false`).
* `toc.rs`: an entry's run is in `heading.<level>` as the theme
  resolves it (the class falls back to `heading`, then `text`); the
  cursor row's overlay is applied over it by `pane_rows::draw`.
* The oracle copy of the toc in `window_tests/oracle/toc.rs` is frozen
  and keeps `▾`/`▸`.
