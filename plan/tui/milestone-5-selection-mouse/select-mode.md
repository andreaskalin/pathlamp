# Selecting with the keyboard

As a keyboard user
I want to start a selection and extend it with motions
so that I can copy exactly the text I mean, by character or by whole
lines, without touching the mouse.

## Refinement

* `sel.start mode=char|line`, `sel.extend`, `sel.get`, `sel.set`,
  `sel.clear` (already catalogued). `sel.start` records the anchor
  point as a source position; `sel.extend` moves the free end using
  the same motions `view.scroll`/`view.goto` already provide, so
  selection does not reimplement movement.
* `sel.get` returns the selection as a `Range` plus its resolved text,
  read through the position map so gutters, line numbers and
  code-frame borders are excluded even mid-selection, not only at
  yank time.
* Character mode extends to the exact cursor position reached by a
  motion; line mode snaps the anchor and the free end out to whole
  source lines regardless of where within each line the motion landed,
  matching vi's `v` versus `V`.
* `sel.set` takes an explicit `Range` directly (no anchor/extend
  dance), which is what the mouse-selection story uses to set a
  selection from two screen points it has already mapped to source
  positions.
* Selection is client (view) state, like the cursor line: it lives in
  `codeless-tui`, not in the core's `Session`
  (`docs/architecture.md`, "Views and clients").
* Moving the cursor without an active selection does not create one;
  `sel.start` is required first, matching vi's visual mode rather than
  emacs's transient mark (out of scope: a configurable transient-mark
  behaviour).
* Out of scope: what happens to the selected text (the `yank` story)
  and mouse-driven selection (its own story, which reuses `sel.start`/
  `sel.set`/`sel.clear` from here).

* **As built (2026-10-10):** the commands are client commands in
  `crates/codeless-tui/src/selection.rs`. A character selection is
  inclusive of the grapheme cluster at its higher end, as vi's `v`;
  a line selection includes the line end. `sel.get`'s text is the
  source slice (`**bold**`, not `bold`); `yank` makes it the
  sanitised `doc.text` of the range. The `select` key context now
  falls through to `document`; `esc` there is `sel.clear` (vi,
  emacs). A selection ends on `sel.clear`, on another document and on
  a new revision. **With keys the selection is line-granular**: there
  is no cursor column (see the milestone file). The three-words
  criterion is met through `sel.extend`.

## Acceptance criteria

- [x] `dispatch("sel.start", {mode:"char"})` then
      `dispatch("view.scroll", {unit:"line", count:0})`-equivalent
      motions that move the cursor three words forward, then
      `dispatch("sel.get")`, returns exactly those three words' source
      range and text.
- [x] `dispatch("sel.start", {mode:"line"})` then a motion into the
      middle of the next line, then `sel.get`, returns the full text of
      both lines, not a partial second line.
- [x] `sel.set` with an explicit `Range` makes `sel.get` return exactly
      that range's text, with no prior `sel.start` needed.
- [x] `sel.clear` after `sel.start` makes a subsequent `sel.get` return
      error 1002 (nothing to do), not an empty selection object.
- [x] A selection spanning into a code block's gutter column (on a
      fixture with line numbers on) excludes the gutter text from
      `sel.get`'s result, checked against the position map.
- [x] `keys.feed keys="v"` then motions then `keys.feed keys="y"`
      produces the same `sel.get` result as the equivalent dispatch
      sequence, before the `y` binding's own effect (yank story) is
      exercised.

## Execution notes

* **Crates:** codeless-core (sel.* handlers), codeless-tui (selection
  state and highlight rendering).
* **Commands:** sel.start, sel.extend, sel.get, sel.set, sel.clear.
* **Depends on:** tui/milestone-1 (motions, position map usage).
* **Model:** sonnet.
