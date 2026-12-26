# One key sends the selection to the agent

As a reader with an agent in another pane
I want one key that sends what I have selected
so that I do not type a command for something I do many times a day.

## Refinement

* Split from [the list that is picked from](send-picks-the-pane.md) on 2026-12-26; its refinement has
  what Andreas decided (P119). The key is `S` in every shipped profile.
* With no pane paired it opens the list; with one it sends at once. When the paired pane is gone or
  runs something else, the list opens again with the reason, and nothing was pasted.
* What is sent has one blank line before `path:line`, not two: a selection of whole lines ends in a
  line feed, and the template adds two (P119).
* **Settled by the orchestrator:** the template is the last used, else `refactor`, as `user.send` has
  it. With nothing selected the message line says how to select (`sel.none`), and nothing opens.
* **An Enter still held down after a delivery** goes to the document, where it follows a link or an entry.
  Settled: until a key other than Enter, or a second without one, Enter is dropped after the list has closed.
* `docs/configuration.md` says that no key is bound to `user.send`, and has `g c` as an example.

* **Settled by the orchestrator, 2026-12-26** (contract: `docs/command-signatures.md`, rows `view.send` and
  `user.send`):
  * The key runs a new command of the view, `view.send`: `user.send` belongs to the core, which has no
    prompt to open. Scripts go on with `user.send`.
  * **A key held down sends once.** A call less than a second after the one before is dropped, and each
    dropped call starts the second anew, so that the repeats of a held key are all dropped. While a send is
    under way another call is dropped too.
  * **Enter after a delivery** from the list, as above, but the pause is one second: a keyboard may wait
    longer than half a second before its first repeat.
  * The text is rendered at the key press. If the pane is refused, the list opens with that text, though
    the file was read again meanwhile. If another prompt is open by then, the reason is told and the list
    does not open.
  * A pane of kitty or wezterm set by `user.send_pane` is paired too: the key sends there.
  * A `[commands.send]` declaration of the user's replaces `user.send`: `view.send` then runs that and never
    opens the list.
  * `S` is bound in `document` in the vi, emacs and less profiles, and reaches the cursor mode and a
    selection by falling through. After a send the selection and the mode stay.
  * **Settled after the first tests, 2026-12-26:**
    * An `S` held down that opened the list is not typed into it: until a key other than `S`, or a second
      without one, `S` is dropped there.
    * A dropped call leaves the message on the status line ("sent to …" is not wiped).
    * The list that opens after a refused send has no row selected, as after a refused pick. The one that
      opens because nothing is paired has the first.
    * With several tools paired and none used yet, the pane of the multiplexer the viewer runs in; without
      one, `user.send`'s error.
    * A call that is refused (nothing selected, no list to be had) does not start the second: one selects
      and presses `S` again at once.
    * A `[commands.send]` declaration is run as it is: whether anything is selected is its own matter, and
      `template` is refused as `user.send` then refuses it.
    * For Enter the second counts from the closing of the list or the last Enter, whichever is later.
    * "A send under way" is one that `view.send` started; a script's `user.send` is not.
  * **Settled after the review, 2026-12-26:** what a script runs or feeds never ends the dropping of a key
    the reader holds. A declared `user.send` may run for long, so for it only the second counts, not "a
    send under way". Accepted: the pause is measured when a key is handled, so after a stall of the
    connection longer than a second a repeat counts as a new press.
  * The message for nothing selected says how to select, by keys the profile has.

## Acceptance criteria

- [x] `S` does this in the vi, emacs and less profiles, also in the cursor mode with a selection.
- [x] A second send needs the key only, and says where the text went.
- [x] A paired pane that is gone or changed opens the list with the reason; nothing is pasted before
      a new pick.
- [x] `S` held down for three seconds sends once; so does Enter held down in the list, and nothing in the
      document is followed or opened by it.
- [x] With nothing selected it says so, and sends nothing.
- [x] A selection of whole lines is sent with one blank line before `path:line`; so is a part of one.

## Execution notes

* **Crates:** pathlamp-ext, pathlamp-core, pathlamp-tui, pathlamp-keymap. **Split roles** (P100). After
  send-picks-the-pane.
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).

**As built:** `S` in all three profiles runs the new command `view.send` (`crates/pathlamp-tui/src/send.rs`); a key held down and the Enter after a delivery are dropped by one rule (`repeats.rs`). The template leaves one line feed out where the selection ends in one.

**Verified 2026-12-26:** 18 red commits proven one by one; opus review: 405 random sends, none to a wrong pane, of a wrong text or twice; five minor faults mended. A real zellij is for Andreas and the daily CI. Full `ci` with nine other stories: passed at 5278ce08 at the first try, 461 s.
