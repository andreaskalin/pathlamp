# What `V` marks is sent and copied as whole lines

As a reader who sends lines of a file to an agent
I want `S` and `y` after `V` to take the lines whole
so that the agent never gets half a line because my window is narrow.

## Refinement

* **Found 2026-12-30** by Andreas in the demos (section 5): `V` and `S` on a line that wraps sent only its first screen row, cut in the middle of a word, with nothing that says so.
* **Decided** (Andreas, 2026-12-30, P130; asked by the session that led the demos): "Ja, absolut! Om man har markerat hela raden ska det inte spela någon roll vad som är synligt."
* **Settled:** a selection made by lines is sent as the whole lines of the source that its rows show, first and last included. The template's `path:line` is that of the first of them. One made by characters is sent as it is, also when it happens to cover a row.
* `V` marks and moves by the row still (P48). Whether the marking shall show the whole line as well is not decided; the sent text is said on the status line as today.
* In a joined paragraph a row holds parts of several source lines: all of them are sent whole. In a reflowed table and the record view: the source line of each row. To look at first: `V` over a frame, a spacer, a results list.
* **`y` too** (Andreas, 2026-12-30): `sel.yank target=selection` of a selection made by lines copies the same whole lines. `sel.get` says what is marked and also what is taken, or only one of them: a text for the contract is proposed first.
* **A formatted view** (`view.format`: JSON, XML) keeps to its rows, for sending and copying: a file of one long line would else be sent whole for one row marked. A record view and a table: the source line of each row.
* `user.send` and `prompt.open kind=panes` render the same template from the selection: the same text by every way, so a script sees it too. Texts for `docs/command-signatures.md` are proposed, not written, by the implementer.

## Acceptance criteria

- [ ] `y` and `S` alike, at 40 columns: `V` on a line that takes four rows, from its first, a middle and its last row: the whole line, once. `V j j` from there: whole lines, none twice.
- [ ] With line wrapping off and at a width where nothing wraps: what is sent is as before.
- [ ] A selection by characters or by the mouse's drag is sent exactly as marked.
- [ ] Property: for any text, width and rows chosen, what is sent is a run of whole source lines that holds every selected character.

## Execution notes

* **Crates:** pathlamp-tui, perhaps pathlamp-core. One implementer, test-first, and a fresh reviewer.
* **Points:** 3. **Model:** sonnet.
