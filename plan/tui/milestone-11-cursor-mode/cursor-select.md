# The cursor mode: anchor, extend, copy

As a reader with hands on the keyboard
I want to enter a cursor mode, mark where a selection starts, move to
where it ends and copy it
so that I can copy three words without the mouse, and without the
document's keys meaning something else the rest of the time.

## Refinement

* **Key context `cursor`** (P45; `docs/architecture.md`), in effect
  while the column cursor is on and the document has the focus,
  falling through to `document`. It stays in effect with a selection
  started in it; `select` remains the context of a selection made
  with the mouse or with `V` from the document.
* `sel.start mode=char` with the column on anchors at the cursor's
  unit; the motions then move the selection's free end
  (`selection::free()` follows the column cursor), the unit under the
  cursor included. `sel.start mode=line` in the mode selects lines as
  today.
* `sel.yank target=selection` in the mode copies and leaves it: the
  column goes off. `view.column enabled=false` leaves it and clears a
  selection. Leaving the document (a jump, a pane taking the focus,
  the prompt) leaves the mode.
* Keys, in every profile's `cursor` context: `h` `l` (`char`), `w`
  `b` (`word`), `e` (`word_end`), `0` `$`, `j` `k` (the document's
  line motions fall through), `f <char>` `F <char>` (`find`), `t
  <char>` `T <char>` (`till`), `v` and `space` (`sel.start
  mode=char`), `V` (`mode=line`), `y` and `enter` (`sel.yank
  target=selection`), `esc` and `q` (`view.column enabled=false`).
  emacs adds the aliases `ctrl-f` `ctrl-b` `alt-f` `alt-b` `ctrl-a`
  `ctrl-e`, `ctrl-space` for the anchor and `alt-w` for the copy; all
  are aliases of unmodified keys, as the safe-keys lint wants.
* Entry, in `document`: `v` in vi and emacs (it was `sel.start
  mode=char`, which without a column selected by lines; `V` keeps
  that), `esc v` in less (`v` is less's editor key, left for the
  editor handoff).
* Labels: "cursor mode" in the Select group of the document sheet;
  the `cursor` context's own labels for its sheet (`help.open
  context=cursor`, which `f1` opens from the mode). `keys.lint`
  stays clean. `BUDGET` was raised by `mouse-release-ui` to hold this
  row.
* The status line shows the mode left of the position, where the
  mouse indicator is: `cursor`, then `select` or `lines` once
  anchored; it gives way on a narrow terminal as the indicator does.
* `0` typed in the mode is the motion, not a count's digit: after a
  count's first digit it is a digit, as in vi.

## Acceptance criteria

- [ ] `keys.feed keys="v"` in the vi and the emacs profile, `esc v`
      in less, turns the column on; `keys.effective context=cursor`
      lists the keys above; `w` in the mode moves the cursor and after
      `esc` is "next pane" again.
- [ ] `v w w v e e e y` on a fixture line copies the three words from
      the third on (one `clip.copy` call with exactly that text),
      ends the selection and leaves the mode.
- [ ] Extending backwards over the anchor selects the other way and
      includes the anchor's character; `V` in the mode selects whole
      lines; `esc` leaves with nothing copied and no selection.
- [ ] A selection made in the mode never holds a gutter, a frame or a
      separator, and what is copied is `doc.text` of the range
      (sanitised), as for the mouse.
- [ ] In the emacs profile `space` anchors and `alt-w` copies;
      `keys.lint` is clean in all three profiles.
- [ ] The status line shows `cursor`, then `select`, then neither
      after `y`; the document sheet has a "cursor mode" row and the
      help opened from the mode shows the mode's keys first.
- [ ] A jump, a pane taking the focus and the prompt opening each
      leave the mode.
- [ ] Property test: for any sequence of the mode's keys, what
      `sel.get` returns is a substring of the source between the
      anchor's unit and the cursor's, both included, and `clip.copy`
      is called only by the copy key with that text.

## Execution notes

* **Crates:** codeless-keymap (context `cursor`, profiles, labels),
  codeless-tui (`selection.rs`, the status line, leaving the mode),
  codeless-core only for the help's context list.
* **Commands:** sel.start (anchors at the column cursor); bound:
  view.column, view.goto, sel.start, sel.yank.
* **Depends on:** column-motions; mouse-release-ui (the sheet's
  budget); copy-on-select.
* **Model:** sonnet.
