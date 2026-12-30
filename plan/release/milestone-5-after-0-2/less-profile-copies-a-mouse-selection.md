# In the less profile `y` copies what the mouse has selected

As a reader who uses the less keys
I want `y` to copy a selection I made with the mouse
so that it does not scroll away from what I selected.

## Refinement

* **Found 2026-12-30** by Andreas in the demos, and seen in a release build: with `--keys less` a selection by dragging, then `y`: the text scrolls a line up and nothing is copied.
* `crates/pathlamp-keymap/profiles/less.toml` has no bindings for a selection outside the cursor mode; `vi.toml` has them (`esc` = `sel.clear`, `y` = `sel.yank target=selection`).
* **Settled:** the same two in less. With nothing selected `y` stays "line up", as in less. `esc` is a prefix there (`esc u`, `esc v`): to look at first how a lone `esc` with a selection goes together with those; **settled when built:** with a selection `esc` clears it and that is all, and the key after it is an ordinary one; were it a prefix still, the next `f` or `/` would open a finder.
* **Also here:** `v`, in less the editor, was left unbound "until the commands exist". `user.open_editor` exists now (`E` in the base layer): `v` in the document runs it, with the current line as less does. In the cursor mode `v` stays the selection. The comment at the top of `less.toml` is corrected; (`T` is bound already, to the references.)
* The emacs profile is checked for the same fault with the mouse, and mended here if it has it.

## Acceptance criteria

- [x] In the less profile: drag, `y`: copied, the text stands still, and the selection ends as it does in vi; without a selection `y` goes a line up.
- [x] `esc` clears the selection; the key after it is an ordinary key; `esc u`, `esc v` and the others work once there is no selection.
- [x] `v` opens the editor as `E` does. The tests of the shipped bindings pass; `docs/keys.md` is generated again and `docs/user-guide.md` is right.

## Execution notes

* **Crates:** pathlamp-keymap, pathlamp-tui (tests). One implementer, test-first.
* **Points:** 1. **Model:** sonnet.
* **Verified 2026-12-30:** full `ci` at 6a03298d8 for four stories together, 14,833 passed, 0 failed; red commits c32329a58 and 9c7a78251 proven. The emacs profile did not have the fault. In the help a selection is still not copied (selection-in-the-help-is-copied). `v` reached a real editor from a test with random keys: its pool leaves such keys out now.
