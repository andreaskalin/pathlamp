# Cursor memory

As a reader
I want going up a directory to land on the entry I just came from
so that I don't lose my place among dozens of siblings.

## Refinement

* Per-directory cursor memory lives in codeless-nav, keyed by path,
  per the design stance "Going up lands on where you came from" —
  this is a deliberate fix for a papercut the owner named directly in
  `prompt.md` ("left arrow/h in dir view does not focus on the dir we
  just left, but rather the 1st file").
* The cursor is the session's (P1, P17): the entry on the current
  location's line in the open `directory` document, as last reported
  by `nav.update` or set by a command. This story adds no cursor
  command.
* `dir.enter {}` opens the directory entry under the cursor (error
  1001 if there is none or it is not a directory; a file entry is
  `nav.follow`'s), records the entry name against the directory being
  left, and pushes history through the shared push function from
  milestone 1 — entering a directory is a jump. The new directory's
  cursor is its remembered entry, else its first.
* `dir.up {}` opens the parent directory (a jump, pushed like
  `dir.enter`) and puts the cursor on the entry recorded for the
  directory just left, if any. At the filesystem root it is error
  1002, `data.kind = "dir.at_root"`. Both commands set the current
  location and raise its generation.
* Cursor position is stored by entry name, not index: a fresh
  `fs.list` on re-entry may reorder or filter differently (for
  example the hidden-files toggle changed in between), so matching by
  name is more robust than matching by position.
* `dir.up` always lands on the directory just left (P27), whether or
  not it was entered with `dir.enter`. Only when that entry is not
  listed (for example a hidden directory with hidden files off) does it
  fall back to the entry remembered for the parent, else the first.

## Acceptance criteria

- [ ] The base layer binds `enter` → `dir.enter` and `backspace` →
      `dir.up` in the `dir` context (keys 2 left them out until these
      commands exist); `keys.effective context=dir` shows both.
- [ ] `dir.enter` on a directory entry opens it and pushes the
      previous directory's location onto history.
- [ ] `dir.up` from inside a subdirectory returns to the parent with
      the cursor on the subdirectory's entry, not the first entry.
- [ ] `dir.up` on a directory opened directly with `dir.open` (never
      entered) lands the cursor on the directory just left (P27); if
      that entry is not listed, on the remembered entry, else the first.
- [ ] Entering `dir/hidden.txt` with the hidden-files toggle on, then
      going up, then toggling hidden off and calling `dir.up` again
      still lands the cursor back on `dir` in the parent listing.
- [ ] Property test: for any directory tree, `dir.enter` followed by
      `dir.up` returns the cursor to the entry it was on before
      entering, at any nesting depth.

## Execution notes

* **Crates:** codeless-nav, codeless-core.
* **Commands:** dir.enter, dir.up.
* **Depends on:** directory-document, nav/milestone-1 (history).
* **Model:** sonnet.
