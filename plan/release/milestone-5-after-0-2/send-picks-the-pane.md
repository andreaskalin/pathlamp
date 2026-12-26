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

* **Settled by the orchestrator, 2026-12-26** (the contract is in `docs/command-signatures.md`, rows
  `prompt.open`, `prompt.accept` and `user.send_panes`):
  * The list comes from a job. The prompt opens at once and says `listing panes…`; the rows come in
    under what is typed. With no other pane it says so, and Enter does nothing.
  * A row shows the command, the directory, the title and the id, and `paired` for the pane that is.
    An empty line keeps the order of `user.send_panes`; what is typed filters as the file finder
    does, on command, directory and id. The title comes from the program in the pane, so it is
    shown and never matched: a pane cannot call itself `claude`.
  * No document is opened, no history entry is made, and `results:user.send_panes` is untouched.
  * Enter while the list is still read, or with no row left, sends nothing and leaves the prompt open.
  * **Changed** means that the pane's command is not the one its row showed: the reader picked an agent
    and must not paste into the shell it left behind. It is not paired either.
  * A pane refused at the pick (gone, changed, the viewer's own) sends nothing; the prompt is open
    again with the reason, the rows read anew and the same text kept. A list that cannot be read is
    an error told on the status line, and the prompt closes.
  * **Settled after the review, 2026-12-26:** Enter takes only a row that the reader has seen selected
    and chose. After a refused pick no row is selected: `down` selects the first, `up` the last, and
    typing the first that matches; until then Enter sends nothing. So an Enter held down, or pressed
    twice, never pastes into the shell an agent left behind, nor into the row that took its place.
    Enter before the rows have been drawn once is as Enter while the list is read.
  * Of several pairings under way the newest that **succeeds** holds: one that is refused, fails or is
    taken back changes nothing, whenever it was started.
  * A selection made with `V` or `v` is lost when a prompt opens: older, prompt-keeps-the-selection.
  * A send that fails after the pairing keeps the pairing, and is told as `user.send`'s.
  * The mouse works as in the file finder.
  * `user.send`'s memory of the last target and template is set by a delivery from here too.
  * No key: that is the next story. Reached by `:prompt.open kind=panes` with a selection.

## Acceptance criteria

- [ ] With a selection, `prompt.open kind=panes` opens the list, agents first, and Enter on a row pairs with that
      pane and delivers the text there; a later send goes there without the list.
- [ ] Escape in the list sends nothing and keeps the selection, the place and an earlier pairing.
- [ ] Nothing is pasted before a pick, also with one agent in the list (P92).
- [ ] The same in zellij and tmux (fakes, and the smoke test with the real programs).
- [ ] A pane's title and command are shown sanitised.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui, pathlamp-keymap. **Split roles** (P100).
* **Points:** 5. **Model:** sonnet (writer), opus (implementer).
