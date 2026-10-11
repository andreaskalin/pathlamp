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

As built:

* The key stack holds one context of the document area above the pane
  layer's: `cursor` while the column cursor is on and no pane has the
  focus (with a selection or without, in the help too), else `select`
  while there is a selection (`selection::apply`). It is left on the
  stack between dispatches while nothing changes: taking the stack
  drops the keys typed, and a count or `f` and its character are typed
  over several dispatches. That holds for `select` now as well.
* The free end is where the cursor is (`DocView::point`): the column
  cursor's character while it is on, else the start of the cursor
  line's text, as before. A selection keeps where the cursor was when
  its free end was put, so `sel.set` and `sel.extend` with the column
  on stand until the cursor moves. The range is `Source::between`, the
  mouse's: both characters included. By lines, the lines of the two
  ends.
* `sel.start` in the mode with a selection only changes the mode, as
  it did: `V` then `v` selects by characters from where `V` was typed.
* Leaving turns the column off and ends the selection
  (`DocView::leave_cursor_mode`): `view.column enabled=false`; `sel.yank
  target=selection` once `clip.copy` took the text (a refused copy and
  a yank with nothing selected stay in the mode; `target=line` stays);
  any move of the session's location while the column is on
  (`view::follow`: the history, a link, a mark, a search match, the
  help), within the document too; a pane taking the focus and the
  prompt opening, when the mode was in effect before
  (`column::leave_unfocused`). A column turned on by a command while a
  pane has the focus is no mode yet and stays; it is the mode once the
  document has the focus. A selection made without the column is kept
  by all of these, as before.
* Keys: the rows of the refinement in each profile's `cursor`; `v` in
  vi and emacs and `esc v` in less enter. In less `esc` in the mode is
  also the start of `esc u` and `esc v`, so it leaves after the key
  timeout; `q` leaves at once. `0` needed nothing: the resolver takes
  `0` for a digit only after a count's first digit. A digit after `f`
  is the character (`value="3"`, a text), and starts no count.
* The lint is clean. It lists two more chords for information, both in
  emacs's `cursor`: `ctrl-b` (zellij's tmux mode, the tmux prefix) and
  `alt-f` (zellij). `ctrl-space` is on its forbidden list only as a
  sole binding; as an alias of `space` it says nothing.
* Labels: `cursor mode` (the entry) and `leave mode` in the Select
  group; the motions in Move as `char left`, `char right`, `next word`,
  `previous word`, `end of word`, `start of line`, `end of line`, `find
  char`, `find char back`, `till char`, `till char back`. The document
  sheet of vi and emacs has as many rows as before (the `v` row reads
  "cursor mode"); less's gains the Select group with that one row.
* The status line: the word left of the mouse indicator (`cursor
  mouse  1/5 0%`), shown while the `cursor` context is in effect. Too
  narrow, the mouse indicator goes first, then the word.
* `f1` in the mode opens the help for `cursor` (`help::fit`), and the
  jump leaves the mode.
* Limits. **`f`, `F`, `t`, `T` and a character work only inside the
  key timeout (50 ms) where the document binds the key alone**: vi `f`
  (link hints), `F`, `t`, `T`; emacs `F`, `t`, `T`; less `f`. The
  keymap resolves by whole sequence over the chain of contexts, so `f`
  in the mode is the document's `f` and a prefix at once, and the
  timeout runs the document's. Fed in one go (`keys.feed keys="f x"`)
  they work. A nearer context's prefix hiding a farther binding is a
  change of the key machinery, not taken here. `f` and a space is not
  bound (`<char>` matches no space). An end on an entity selects its
  first source character only, as a drag's does. With
  `tui.copy_on_select` a drag in the mode copies and so leaves it.
  The cursor sheet wraps some rows at 80 columns (the `f <char>` keys
  widen the key column).

## Acceptance criteria

- [x] `keys.feed keys="v"` in the vi and the emacs profile, `esc v`
      in less, turns the column on; `keys.effective context=cursor`
      lists the keys above; `w` in the mode moves the cursor and after
      `esc` is "next pane" again.
- [x] `v w w v e e e y` on a fixture line copies the three words from
      the third on (one `clip.copy` call with exactly that text),
      ends the selection and leaves the mode.
- [x] Extending backwards over the anchor selects the other way and
      includes the anchor's character; `V` in the mode selects whole
      lines; `esc` leaves with nothing copied and no selection.
- [x] A selection made in the mode never holds a gutter, a frame or a
      separator, and what is copied is `doc.text` of the range
      (sanitised), as for the mouse.
- [x] In the emacs profile `space` anchors and `alt-w` copies;
      `keys.lint` is clean in all three profiles.
- [x] The status line shows `cursor`, then `select`, then neither
      after `y`; the document sheet has a "cursor mode" row and the
      help opened from the mode shows the mode's keys first.
- [x] A jump, a pane taking the focus and the prompt opening each
      leave the mode.
- [x] Property test: for any sequence of the mode's keys, what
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
