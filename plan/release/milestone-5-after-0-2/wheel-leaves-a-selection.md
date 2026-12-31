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
* To look at first: that the cursor line may be off the screen at all (`view.cursor`, the status line's place, a reload meanwhile), and a drag that scrolls at the edge, which must go on stretching the selection.

## Acceptance criteria

- [ ] With `V`, `v` and a drag's selection: the wheel far down and up; `sel.get` is the same throughout, and the text moves as without a selection.
- [ ] With the cursor off the screen `j` moves it one row from where it was, and the view shows it; `y` copies what was marked.
- [ ] A reload while it is off the screen keeps the place, as on the screen.
- [ ] A drag past the edge stretches the selection as today.

## Execution notes

* **Crates:** pathlamp-tui. After click-ends-a-selection, by the same implementer. Test-first; a fresh reviewer for both.
* **Points:** 2. **Model:** sonnet.
