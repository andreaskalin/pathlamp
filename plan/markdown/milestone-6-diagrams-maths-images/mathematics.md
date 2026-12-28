# Block formulas are drawn

As a reader of documents with formulas
I want a block formula in TeX shown as mathematics
so that I can read it without translating the markup in my head.

## Refinement

* Second in the order of wishes: one of Andreas's projects needs it.
* **Split on 2026-12-27** after a study: it was 8 points and is seven stories, 28 points. This one joins the
  others: the view knows whether pictures work, the size of a cell and the colour, asks the core for formulas,
  and shows them. **The first picture a reader sees.**
* ⚠️ Andreas looks at it in his own kitty and zellij: the size and look of the letters, flicker while scrolling,
  and whether the cell written again after 100 ms is needed (picture-output).
* Which formulas: a `$$…$$` block and a `math` fence. A `$$…$$` within a paragraph is formula-in-a-paragraph, one within
  a line inline-formulas. An empty formula shows as it is written.
* **Decided by the orchestrator, 2026-12-27:**
  * **The ink is the terminal's own text colour**, asked for with OSC 10. The themes give
    `math.block` a named colour, `white` or `black`, and what that looks like the terminal decides. An RGB colour in a
    theme is used as it is. With no answer: a light grey on a dark background, a dark one on a light.
  * While a new picture is made, after another theme or font size, the room is **empty** if its size in cells
    is the same, else the source is shown. Never an old picture in a wrong colour.
  * **No new option:** `view.draw` is the switch. One for pictures belongs to images-in-the-terminal.
* **Contract** (the orchestrator, before the tests):
  * `docs/architecture.md`, Terminal: "Pictures are made for the size of a cell and for a colour. With another of either,
    the old ones are not shown. The default foreground colour is asked for with the background (OSC 10): it is
    a formula's ink where the theme gives none or a named colour; with no answer it is a grey that suits the
    background."
  * `view.draw`, its text in `pathlamp-config`: "Draw the diagrams of a markdown file as text, and its formulas as
    pictures where the terminal can show them. …"
* **Adjusted against the code, 2026-12-27** (room-for-pictures is merged, formula-bitmaps built):
  * The viewer tells `Session::show_pictures` the look (cell and ink), or `None` when pictures do not work or the size of a cell is not known; it asks `Session::bitmap` for the rooms on
    the screen only, since that call looks through all blocks, and keeps one `Picture` for each `Arc<Bitmap>` as long as it is shown or may come back by a scroll of a screen.
  * `view.draw`: "Draw the diagrams of a markdown file as text, and its formulas as pictures where the terminal can show them. The source is shown until a drawing is ready, and for what
    cannot be drawn. false always shows the source and starts no drawing." The generated references follow.
  * `Session::set_pictures` and `ViewState::set_pictures` stay for the tests of room-for-pictures, which need sizes that no formula has, and win when they are set.
  * The colour of a formula on a selected or cursor row does not change: only the edges show it (room-for-pictures).
  * A light and a dark grey for a terminal that does not answer: `#d0d0d0` and `#303030`.
  * `serve --headless` and `run` have no terminal: no pictures, nothing drawn.

Traps:

* **The terminal's answers come after the first frame**, as a `view.redraw` (`Input::CapsChanged` in the viewer's
  `input.rs`), which goes through `FrontEnd::resize` and there asks for drawings. But the client takes the new
  capabilities, and the theme for a new background, only in `present`, after that. So the turn of the answer would ask as
  if there were no pictures, and nothing asks again before a key. Take them first.
* After a resize the frame comes before the new size of a cell. The engine leaves out a picture of the old size only
  when it is not whole cells, so by luck it may show it: key them by cell size.
* `Paced` in `drawings.rs`: drawings are taken and started once a turn.
* A `Picture` is made once for a bitmap and kept, or each frame sends it again: the core gives a PNG, since it
  does not know `pathlamp-term`; the viewer keeps the pictures made of them.
* OSC 10 is there as a `Query` and in the report, but not in the standard batch: tests on the batch's bytes change.
  Through zellij colour answers are not fenced by DA1, so it may come late.

## Acceptance criteria

- [x] In a terminal with pictures a formula takes its rows and the bytes place it there. Without them, in tmux, with
      `view.draw` false and with `--no-default-features` its source is shown, and no formula is drawn in vain.
- [x] The first frame does not wait: it has the source, and the formulas come after the terminal has answered, without a
      key, the text at the top of the screen in its place (PTY).
- [x] Property, over scroll positions, panes, prompt, finder and help: no part of a picture is placed outside its room.
- [x] After a resize, a new cell size, a new theme, and Ctrl-Z with `fg`, the old picture is gone and the new one has the
      right size and colour (PTY).
- [x] A reload while a formula is on its way never shows the old one in the new text.
- [x] Of three formulas on the screen, two of them the same, two pictures are sent.
- [x] A document of 200 formulas shows its first frame as soon as one without (a budget test); scrolling sends only
      those that came on the screen.
- [x] The help, a list of results and another document, and back: each shows its own pictures only.
- [x] The user guide says where formulas are drawn, and what `=` and `view.draw` do.

## Execution notes

* **Crates:** pathlamp-tui, pathlamp-term (the question), pathlamp-core, pathlamp-config.
* **Depends on:** pictures-in-the-viewer, room-for-pictures, formula-bitmaps.
* **Commands:** none new.
* **Points:** 4.
* **Split roles** (P100). **Stress.** An opus review with random walks. Before the merge a look in kitty and zellij under
  Xvfb: size, sharpness and colour in both themes; half out at both ends; prompt, finder and pane over it; selection;
  a new font size; Ctrl-Z; quit.
* **Demo** for Andreas: a page of formulas, one with 200, some in lists and quotes.
* **Model:** opus.

## As built

* pathlamp-term asks for the colour of the text (OSC 10) after the background's, and for both again after `fg` or a `foreground` program, for a second at most. A change of the terminal's colours without `fg` is in the backlog.
* `formulas.rs` of pathlamp-tui tells the core of the ink and the size of a cell, and keeps the pictures of the screen and of a screen each way, by text. An old text beside a focused pane shows the source of what it has no picture of.
* The terminal's answers are taken in the resize of the turn, before drawings are asked for, and before each frame.
* The line of the cursor is not marked at a formula, in either built-in theme: for Andreas's look.

**Verified** 2026-12-28 by the orchestrator: each diff read; `red` proven for all 12 red commits; full `ci` with `main` in it: 13,306 passed; ten rounds, pinned to one CPU, of all tests of pathlamp-term and those of core, tui and the binary it touches.
An opus review (2,400 random walks; kitty and zellij under Xvfb; the bytes of plain terminals the same as on `main` but for the one question) said "mend first": the old ink after `fg`, empty rooms in an old text, five guards that no test held. All mended, the first two with red tests.
Not tried: real tmux, a window drawn larger by hand.
