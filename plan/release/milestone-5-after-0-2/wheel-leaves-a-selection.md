# The wheel scrolls the text and leaves the selection

As a reader who has marked some lines
I want to look further down with the wheel
so that what I marked is still what I send or copy.

## Refinement

* **Found 2026-12-30** in the demos and seen in tmux: `3 G V`, one wheel step down: the selection goes from 3:1–3:107 to 3:1–4:1. The wheel moves the cursor line, and the selection's end follows it.
* **Decided** (Andreas, 2026-12-30, P133): the wheel only scrolls the text.
* **Settled:** for every selection, by `V`, `v` or a drag. The cursor of the mode stays at its place in the text and may leave the screen. The next key that moves it, or changes the selection, brings the view back to it and moves from there, as in an editor. `y` and `S` take what is marked, on the screen or not.
* Keys that scroll (`ctrl-e`, `j` outside the mode and so on) are as today; so is the wheel without a selection. The wheel over a pane or a list is not touched.
* Its rule goes where click-ends-a-selection put the rules ("The rules in one place" there).
* **The design is changed 2026-12-31**, after the review of a first version that let the cursor itself be off the screen: too much takes for granted that it is on it (a resize or `=` lost the text on the screen, `y` could leave no cursor, a drag moved the text when it was let go, a page took seconds far away). **Settled:** the view's own cursor stays on the screen always, as without a selection. When the wheel takes the screen from it, the view remembers the place in the text (a source position, not a row) of the cursor of the mode, or of the free end of a pointed selection. The next motion, or change of the selection, first goes to that place, as a jump to it would, and then does what it does.
  * While it is remembered, `view.cursor`, `session.info` and the status line tell the remembered place in the cursor mode, since that is where the reader's cursor is, and no cursor line is drawn on a screen that does not show it.
  * What is laid out anew (a resize, wrap, `=`, a drawing that comes, parsed text for plain) keeps the text on the screen, as without a selection, and the remembered place.
  * Whatever ends the selection or the mode forgets the place. `y`, `S` and `esc` show it first (the cursor stands where it would have without the wheel); a click, a drag and another document do not.
  * The wheel calls `view.scroll` with `keep_selection=true`, a new parameter.
* To look at first: that the cursor line may be off the screen at all (`view.cursor`, the status line's place, a reload meanwhile), and a drag that scrolls at the edge, which must go on stretching the selection.

## Acceptance criteria

- [x] With `V`, `v` and a drag's selection: the wheel far down and up; `sel.get` is the same throughout, and the text moves as without a selection.
- [x] With the cursor off the screen `j` moves it one row from where it was, and the view shows it; `y` copies what was marked.
- [x] A reload while it is off the screen keeps the place, as on the screen.
- [x] A drag past the edge stretches the selection as today.

## Execution notes

* **Crates:** pathlamp-tui. After click-ends-a-selection, by the same implementer. Test-first; a fresh reviewer for both.
* **Points:** 5 (2 at first). **Model:** sonnet for the first version; opus from the change of the design on (cross-cutting: the cursor, the layout and the selection together).

## Verification

* 2026-12-31. Red, the first version: `80aaf47d6`, `e6ac35f3e`, `620ca859a`, `a1578e01d`, `7f0df0e63`; the design with a remembered place: `5dd3e2a5c`, `539dc4abb`, `29db8616e`, `22f2297c4`, `6e888dd02`, `3100a7818`, `6dc86a3a6`, `d11ffc156`; after the second review: `c60cc970e`, `673ce51e9`, `7177459b5`.
* A property test compares a viewer whose wheel is turned at random with a twin without a wheel: the same selection, the same cursor after the next key, the same answers.
* The second review held the design and found three faults, all mended: a double click where the terminal tells no focus, commands on the line of the cursor (`Y`, `W`, and two more of the kind), and the record view with the cursor outside a table.
* Left as it is: after `=` in a file with tables the free end of a selection may mark a few rows more or fewer until the next key; `-` in the mode shows the place first.
