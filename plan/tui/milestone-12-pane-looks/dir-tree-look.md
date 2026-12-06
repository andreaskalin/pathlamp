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

## As built

* `dir_pane::draw` builds `pane_rows::Row`s (`folds: true`,
  `ellipsis: true`): marker `>` on the cursor row; two columns of
  indent a level; `▼`/`▶` for an open/closed folder (`-`/`+` in the
  Basic and Ascii tiers, as the toc), two blanks for any other entry;
  the name cut with `codeless_text::cut_middle` (`…`, `..` in the Ascii
  tier) to the room left after marker, indent and fold; an unreadable
  entry's message after two spaces in `dir.hidden`, no brackets.
  `pane_rows.rs` is unchanged. As in the toc the marker sits directly
  against the arrow (`>▼ alpha/`).
* The name's style is the class the layout gave the name's `link` run
  (`directory.rs`'s mapping), so nothing is duplicated.
* `DocView.entries` (`view.rs`, filled when a directory document is
  shown, keyed by the entry block's id) keeps what the layout does not:
  depth, folder open/closed, error message. The role is read through
  `serde_json` as `follow` reads the kind, because the tui crate may
  not name `codeless-model`.
* A directory entry's line honours the layout's `wrap_lines`
  (`codeless-layout/src/directory.rs`): off, it is one line however
  wide. A directory document starts with `wrap_lines` off in the view
  whatever the option `view.wrap` says, so there is one row to an
  entry. Toggling with `view.wrap` and the hanging indent are
  dir-wrap's.
* Tests: `tests/dir_tree_look.rs` (+ snapshot `dir_tree_look`), a
  layout test in `codeless-layout/tests/fallback.rs`. In
  `tests/dir_pane.rs` only the `listing()` helper changed (it strips the
  marker and fold arrow); the snapshot `dir_pane__dir_pane_focused.snap`
  changed to the new look (the pane's drawing only).
* `tests/pane_filter.rs`: a new helper `dir_entries()` (rows without
  the marker and fold arrows), used only by the dir pane's find test,
  whose before/after lists would otherwise differ by the moving `>`;
  `entries()` and the toc tests are unchanged.
