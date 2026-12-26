# The send key asks which pane, and remembers it

As a reader with an agent in another pane
I want to press one key and pick the agent from a list
so that I never type a pane id or a command to send code.

## Refinement

* **Andreas, 2026-12-26**, after ext 3's demo: it works, but nobody will learn and type
  `user.send_panes` and `user.send_pane tool=zellij pane=terminal_12` to pair with an agent.
* **Waits for Andreas:** the flow below is proposed, not decided, and so is a key in the shipped
  profiles (today none is bound to a send, on purpose).
* **Proposed:** with a selection, the send key opens the list of panes when none is paired, agents
  first. `j`/`k` and Enter pair with the row and send. After that the key sends at once.
  * Pairing stays a pick, also with one agent in the list (P92).
  * Nothing is submitted, as now.
  * When the paired pane is gone or changed, the list opens again, with the reason.
  * The selection is there still after the list (today a list opened by hand loses it).
* Needs Enter on a row of the pane list to pair (noted in ext 3's notes as an idea).
* After send-says-what-happened. More than 8 points at the adjustment: split.

## Acceptance criteria

- [ ] With a selection and no pane paired, the key, then Enter on a row, delivers the text there.
- [ ] A second send needs the key only.
- [ ] A paired pane that is gone opens the list again, and nothing is pasted before a new pick.
- [ ] Escape in the list sends nothing and keeps the selection.
- [ ] The same in zellij and tmux.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui, pathlamp-keymap. **Split roles** (P100).
* **Points:** 5. **Model:** sonnet (writer), opus (implementer).
