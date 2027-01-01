# Moving on ends the choice of a link

As a reader who has chosen a link with `tab`
I want any other move to end the choice
so that enter never follows a link I have left behind.

## Refinement

* **Found 2026-12-30** by Andreas in the demos (section 8, less keys): `tab`, a page down, `g`: the link is still chosen, and enter follows it. In a list, `tab` on one entry and then `j`: enter opens the first one while it is on the screen. "Jag tror det är mindre förvirrande om valet alltid försvinner när jag gör annan navigering."
* **Decided** (Andreas, 2026-12-30, P134), in all three profiles and in lists too:
  1. Every key or click that navigates ends the choice; only `tab` and `shift-tab` move it. The wheel does not end it, and going back does not bring it back.
  2. `esc` ends it too, and `esc n`, `esc v` and the others in less work as before.
  3. After `tab` and `j` enter opens the entry the reader is on.
* It changes what less-follows-links settled ("a link scrolled off the screen keeps its focus"). By the wheel it can still leave the screen: then enter is what it is without a choice, as today.
* **Settled:**
  * "Navigates": what moves the cursor line, the page or the document (scrolling keys, `:N`, a search and its next match, a mark, the contents pane, a followed link, a click). Not: `y`, `S`, opening and closing a prompt or the help, a reload that finds the link again. It is a rule of the commands, so `ctl` sees it too.
  * `esc` ends the choice and does what it is bound to beside it: in vi and emacs it clears the search highlight in the same press. In less it is the start of a sequence, and ends the choice at once, when it is pressed.
  * **A swallowed key** (found with it, seen in tmux): in less `tab`, `esc`, `tab`: the second `tab` does nothing, since `esc tab` is bound to nothing. After a lone `esc` a key that begins no sequence with it acts as itself. For `esc` only: after `m`, `g` or a count a wrong key resets, as today.
* Its rules go where click-ends-a-selection put the rules for a selection ("The rules in one place" there). The choice is set and cleared in six files today (`hints.rs`, `link.rs`, `mouse.rs`, `opened.rs`, `view.rs`, `waiting.rs`).
* **Settled 2026-12-31, after a study of the code** on top of wheel-leaves-a-selection:
  * A new command, `view.clear_link`, ends the choice; with none chosen it is no error. `search.clear` ends it too, since `esc` is that in vi and emacs and a key runs one command.
  * What moves asks one rule in `ends.rs` and ends the choice in one method: `view.scroll`, `view.goto` (all targets but `link`), `view.cursor` with a place, `view.record_step`, and every jump. Also when nothing moves (`j` on the last line).
  * The wheel always sends `keep_selection=true`, over the document and over the directory pane, and so leaves the choice. Over a record it steps to another row, which ends it.
  * In less a lone `esc` runs `view.clear_link` at once and stays the start of a sequence. A key that goes on with none is resolved anew, from the start, so that `tab`, `esc`, enter is what enter is without a choice.
  * **Corrected:** a reload ends the choice, as today: links are numbered anew, so keeping it could choose another link. So do a resize and wrap, as today. A sideways scroll keeps it.
  * A click on a link that opens nothing ends the choice (it moves the cursor); a hint that opens nothing puts back the one before; a click that only ends a selection leaves it.
  * `tab` after moving on starts at the first link on the screen, as today.

## Acceptance criteria

- [x] In vi, emacs and less, in a document, a list and a directory: `tab`, then each kind of move named above: no link is chosen, and enter does what it does without one. The wheel leaves it.
- [x] `tab`, enter, back: nothing is chosen.
- [x] `tab`, `esc`: nothing is chosen; in less `esc n`, `esc u` and `esc v` run after it; `tab`, `esc`, `tab` chooses a link at the first press.
- [x] Property: after any row of keys the chosen link, if there is one, was chosen by the last navigating key.

## Execution notes

* **Crates:** pathlamp-keymap, pathlamp-tui. One implementer, test-first, and a fresh reviewer.
* **Points:** 3. **Model:** sonnet.

## Verification

* 2026-12-31. Red: `26fb45f92`, `2001e7214`, `98fc1e64e`, `a5de54b65`, `7d5b7719e`, `5094af873`, `37ad3ba12`; after the review: `a064868ab`, `af7cf726f`.
* The review found no way to follow something else than what is shown as chosen, by reading and by 700 random rows of keys, clicks and wheel steps. It found that a reader's own `esc` sequence no longer worked with a selection, in the cursor mode and in the contents pane, and gave up a prompt (mended: `esc` runs at once only where a shipped profile begins sequences with it), and that vi and emacs followed a link off the screen, against what is settled above (mended).
* The help ends the choice, though "Settled" says that it does not: the help is a document of its own. The user guide says it as it is.
