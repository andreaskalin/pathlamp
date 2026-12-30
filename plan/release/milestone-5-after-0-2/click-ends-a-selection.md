# A click ends a selection, and one that only comes back to the pane does nothing

As a reader who goes between the viewer and an agent with the mouse
I want a click back into the viewer to leave my selection as it is
so that the next `S` sends what I marked.

## Refinement

* **Found 2026-12-30** by Andreas in the demos (section 5): `3 G`, `V`, `S`, to the agent's pane and back by a click on the empty line 2, `S`: an extra empty line first and `log.txt:2`. Back by the keyboard: right. So zellij passes on the click that changes the focus.
* **Seen in tmux:** the release of a click (`ESC [ < 0 ; 5 ; 3 m`) moves the cursor line and so stretches a `V` selection from 3:1 to 2:1. The press changes nothing.
* **Decided** (Andreas, 2026-12-30, P132): a click while something is selected ends the selection, as in vim; a click that only brings the focus back to the viewer's pane does nothing else.
* **Tried 2026-12-30** with a program that logs what it gets, mouse and mode 1004 on:
  * **zellij 0.45.1**, a click that changes the pane: `ESC [ I`, then only the **release**; zellij keeps the press. This is Andreas's case: a release with no press before it. A click within the pane gives both.
  * **tmux 3.6 with `focus-events on`**: `ESC [ I` and the press in one read, then the release. **With its default (off)**: press and release and no focus event, though the focus of the whole window is still told.
  * The terminal window itself away and back, through both: `ESC [ O`, `ESC [ I`, press, release.
* **Settled:**
  1. A release without its press does nothing, with a selection and without. That alone mends zellij.
  2. A press that comes in the same read as `ESC [ I` or within 100 ms after it, and its release, do nothing else than bring the focus back. The time is by the loop's clock, so that a test sets it.
  3. Any other click while something is selected ends the selection.
  4. Inside tmux (`TMUX` set) a click leaves the selection as it is, since the viewer cannot tell whether tmux says what it must; the same in a terminal that has sent no focus event since the start (Andreas agreed to this).
* The mode is asked for and given back by pathlamp-term with the others: at the end, on suspend, for an external program and after a panic. The two sequences must never reach the document as keys.
* **The rules in one place** (Andreas, 2026-12-30): what ends or keeps a selection, and later a chosen link, is asked of one small function in pathlamp-tui ("does this event end it?"), begun here and used by wheel-leaves-a-selection and moving-on-ends-the-choice-of-a-link too, so that options are easy to add in 0.6. No option and no configuration now. What is no rule of behaviour (another document, a reload) may stay where it is. If it makes this story clearly larger, only the rules of this story go there, and the story says so.
* A drag, a double click and a triple click make a new selection, as today. A click on a link follows it, as today, unless it only brings the focus back.
* **Not here:** the wheel, in wheel-leaves-a-selection.

## Acceptance criteria

- [ ] A release alone, as from zellij: nothing changes, with a selection and without.
- [ ] With focus events: focus out, focus in, click: the selection, the cursor line and the view are as before; the next click ends the selection.
- [ ] Without any: a click with a selection leaves it as it is.
- [ ] Without a selection a click does what it does today, but for the one that brings the focus back.
- [ ] Mode 1004 is off after each way out, on a pseudo-terminal.
- [ ] Tried in zellij and in tmux, with their versions noted here.

## Execution notes

* **Crates:** pathlamp-term, pathlamp-tui. Split roles (it touches the lifecycle and the main loop's input).
* **Points:** 3. **Model:** sonnet for the tests, opus for the implementation (the main loop).
