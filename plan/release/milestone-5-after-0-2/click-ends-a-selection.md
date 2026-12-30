# A click ends a selection, and one that only comes back to the pane does nothing

As a reader who goes between the viewer and an agent with the mouse
I want a click back into the viewer to leave my selection as it is
so that the next `S` sends what I marked.

## Refinement

* **Found 2026-12-30** by Andreas in the demos (section 5): `3 G`, `V`, `S`, to the agent's pane and back by a click on the empty line 2, `S`: an extra empty line first and `log.txt:2`. Back by the keyboard: right. So zellij passes on the click that changes the focus.
* **Seen in tmux:** the release of a click (`ESC [ < 0 ; 5 ; 3 m`) moves the cursor line and so stretches a `V` selection from 3:1 to 2:1. The press changes nothing.
* **Decided** (Andreas, 2026-12-30, P132): a click while something is selected ends the selection, as in vim; a click that only brings the focus back to the viewer's pane does nothing else.
* **To try first:** the terminal's focus events (mode 1004, `ESC [ I` and `ESC [ O`): nothing asks for them today. Do zellij, tmux (`focus-events` is off by default) and kitty send them, and before the click or after it? A click right after focus came, and one while the focus is known to be away, is one that brings it back.
* **If they cannot be had** (Andreas agreed to it): a click always leaves the selection as it is. The same in a terminal that never sent one, where it cannot be told apart.
* The mode is asked for and given back by pathlamp-term with the others: at the end, on suspend, for an external program and after a panic. The two sequences must never reach the document as keys.
* A drag, a double click and a triple click make a new selection, as today. A click on a link follows it, as today, unless it only brings the focus back.
* **Not here:** what the wheel does to a selection, a question to Andreas.

## Acceptance criteria

- [ ] With focus events: focus out, focus in, click: the selection, the cursor line and the view are as before; the next click ends the selection.
- [ ] Without any: a click with a selection leaves it as it is.
- [ ] Without a selection a click does what it does today, but for the one that brings the focus back.
- [ ] Mode 1004 is off after each way out, on a pseudo-terminal.
- [ ] Tried in zellij and in tmux, with their versions noted here.

## Execution notes

* **Crates:** pathlamp-term, pathlamp-tui. Split roles (it touches the lifecycle and the main loop's input).
* **Points:** 3. **Model:** sonnet for the tests, opus for the implementation (the main loop).
