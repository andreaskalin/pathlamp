# The send key asks which pane, and remembers it

As a reader with an agent in another pane
I want to press one key and pick the agent from a list
so that I never type a pane id or a command to send code.

## Refinement

* **Andreas, 2026-12-26**, after ext 3's demo: it works, but nobody will learn and type
  `user.send_panes` and `user.send_pane tool=zellij pane=terminal_12` to pair with an agent.
* **Decided** (Andreas, 2026-12-26, P119): the flow below, with a key in every shipped profile.
  The key is `S`: free in all of them, where `g c` is not possible in the less profile (`g` alone
  goes to the top).
* **The flow:** with a selection, the send key opens the list of panes when none is paired, agents
  first. `j`/`k` and Enter pair with the row and send. After that the key sends at once.
  * Pairing stays a pick, also with one agent in the list (P92).
  * Nothing is submitted, as now.
  * When the paired pane is gone or changed, the list opens again, with the reason.
  * The selection is there still after the list (today a list opened by hand loses it).
* What is sent has one blank line before `path:line`, not two: a selection of whole lines ends in
  a line feed, and the template adds two (P119).
* `docs/configuration.md` says that no key is bound to `user.send`: update it.

## Adjusted (2026-12-26, against the code)

* **Split in two:** this story is the list that is picked from; the key, and what it does when a pane
  is paired, gone or changed, is [the send key](send-key.md).
* **What stands in the way:** the list of `user.send_panes` is a `results` document whose rows lead
  nowhere, it takes the place of the document and with it the selection, and listing, pairing and
  sending are three jobs.
* **Decided: a finder** (Andreas, 2026-12-26, P121), as `g f` for files: `prompt.open kind=panes`. It is
  drawn over the document, so the selection stays, Escape gives all back, and Enter takes the row.
  What is typed narrows the list ("cl" leaves claude); up and down, `ctrl-n` and `ctrl-p` move.
  `j` and `k`, which the flow above has, are typed here. Andreas: "I usually like autocomplete better
  than selecting when there are more than very few options."
* **What is sent is made at the key press** (the template with the selection and the place) and kept
  until the pick, so that a reload or a move meanwhile changes nothing. Escape drops it.
* The pairing's checks stay (its own pane, a pane that is gone): a refusal is told
  (send-says-what-happened) and the list is read again.
* Outside a multiplexer, inside both, or in kitty and wezterm, which have no list: the message says
  what to type (`send.no_pane_list` has it).

## Acceptance criteria

- [ ] With a selection, a command opens the list, agents first, and Enter on a row pairs with that
      pane and delivers the text there; a later send goes there without the list.
- [ ] Escape in the list sends nothing and keeps the selection, the place and an earlier pairing.
- [ ] Nothing is pasted before a pick, also with one agent in the list (P92).
- [ ] The same in zellij and tmux (fakes, and the smoke test with the real programs).
- [ ] A pane's title and command are shown sanitised.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui, pathlamp-keymap. **Split roles** (P100).
* **Points:** 5. **Model:** sonnet (writer), opus (implementer).
