# The directory pane as a quiet tree

As a reader
I want the directory pane drawn like the toc
so that it is as neat: a marker, indent, fold arrows and clean names.

## Refinement

* `dir_pane::draw` (`crates/codeless-tui/src/dir_pane.rs`) builds rows
  for `pane_rows.rs` from the directory document's entries (their
  role, depth and `expanded`, from dir-entry-roles): a folder gets the
  fold arrow, open or closed; a file two spaces; the name in its
  `dir.*` style (dir-classes); an unreadable entry's message dim after
  two spaces, no brackets. The marker column shows `>` on the cursor's
  row, as in the toc.
* A name wider than the room is cut in the middle (middle-cut).
* The session cursor and every `dir.*` command work as before; only
  the drawing changes.
* **Split roles:** none (sanitising is pane-rows'). **Points:** 5.
  **Model:** sonnet.

## Acceptance criteria

- [ ] `view.render` of the pane on a fixture tree (nested folders, an
      open and a closed one, a dotfile, an unreadable folder, the
      parser/printer pair) matches the agreed look: `▼`/`▶`, `>` on the
      cursor row, middle cuts, no underline, the error message dim.
- [ ] The Ascii tier shows `-`/`+` and `..`.
- [ ] `dir.*` commands and `enter` on an entry behave as before (their
      tests pass unchanged).

## Execution notes

* **Files:** `crates/codeless-tui/src/dir_pane.rs`, tests, a snapshot.
* **Depends on:** pane-rows, toc-look (the arrows), dir-entry-roles,
  dir-classes, middle-cut.
