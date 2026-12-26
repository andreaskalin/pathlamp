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
  Settled: until a key other than Enter, or half a second, Enter is dropped after the list has closed.
* `docs/configuration.md` says that no key is bound to `user.send`, and has `g c` as an example.

## Acceptance criteria

- [ ] `S` does this in the vi, emacs and less profiles, also in the cursor mode with a selection.
- [ ] A second send needs the key only, and says where the text went.
- [ ] A paired pane that is gone or changed opens the list with the reason; nothing is pasted before
      a new pick.
- [ ] With nothing selected it says so, and sends nothing.
- [ ] A selection of whole lines is sent with one blank line before `path:line`; so is a part of one.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui, pathlamp-keymap. **Split roles** (P100). After
  send-picks-the-pane.
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).
