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
* To look at first: which command ends the choice (a new one, or a value of an existing one; proposed for the contract, not written), and how the end of a pending `esc` reaches it without a `cfg` of the profile's name; the tests of tab-selects-what-is-seen and less-follows-links that hold the old rule.

## Acceptance criteria

- [ ] In vi, emacs and less, in a document, a list and a directory: `tab`, then each kind of move named above: no link is chosen, and enter does what it does without one. The wheel leaves it.
- [ ] `tab`, enter, back: nothing is chosen.
- [ ] `tab`, `esc`: nothing is chosen; in less `esc n`, `esc u` and `esc v` run after it; `tab`, `esc`, `tab` chooses a link at the first press.
- [ ] Property: after any row of keys the chosen link, if there is one, was chosen by the last navigating key.

## Execution notes

* **Crates:** pathlamp-keymap, pathlamp-tui. One implementer, test-first, and a fresh reviewer.
* **Points:** 3. **Model:** sonnet.
