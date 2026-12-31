# What `V` marks is sent and copied as whole lines

As a reader who sends lines of a file to an agent
I want `S` and `y` after `V` to take the lines whole
so that the agent never gets half a line because my window is narrow.

## Refinement

* **Found 2026-12-30** by Andreas in the demos (section 5): `V` and `S` on a line that wraps sent only its first screen row, cut in the middle of a word, with nothing that says so.
* **Decided** (Andreas, 2026-12-30, P130; asked by the session that led the demos): "Ja, absolut! Om man har markerat hela raden ska det inte spela någon roll vad som är synligt."
* **Settled:** a selection made by lines is sent as the whole lines of the source that its rows show, first and last included. The template's `path:line` is that of the first of them. One made by characters is sent as it is, also when it happens to cover a row.
* `V` marks and moves by the row still (P48). Whether the marking shall show the whole line as well is not decided; the sent text is said on the status line as today.
* In a joined paragraph a row holds parts of several source lines: all of them are sent whole. In a reflowed table: the source line of each row. To look at first: `V` over a frame, a spacer, a results list.
* **`y` too** (Andreas, 2026-12-30): `sel.yank target=selection` of a selection made by lines copies the same whole lines. `sel.get` says what is marked and also what is taken, or only one of them: a text for the contract is proposed first.
* **A formatted view** (`view.format`: JSON, XML) keeps to its rows, for sending and copying: a file of one long line would else be sent whole for one row marked. The record view too: a row there is a field, and its whole value is taken (changed 2026-12-30, when it was seen built). A table: the source line of each row.
* **A triple click** marks a line as `V` does, so it takes whole lines too; a double click and a drag are by characters.
* **What a script sees:** `sel.get` says what is marked, as before, and in `taken` (`range`, `text`) what is copied and sent, when that is something else.
* `user.send` and `prompt.open kind=panes` render the same template from the selection: the same text by every way, so a script sees it too. Texts for `docs/command-signatures.md` are proposed, not written, by the implementer.

## Acceptance criteria

- [x] `y` and `S` alike, at 40 columns: `V` on a line that takes four rows, from its first, a middle and its last row: the whole line, once. `V j j` from there: whole lines, none twice.
- [x] With line wrapping off and at a width where nothing wraps: what is sent is as before.
- [x] A selection by characters or by the mouse's drag is sent exactly as marked.
- [x] Property: for any text, width and rows chosen, what is sent is a run of whole source lines that holds every selected character.

## Execution notes

* **Crates:** pathlamp-tui, perhaps pathlamp-core. One implementer, test-first, and a fresh reviewer.
* **Points:** 3. **Model:** sonnet.
* **Built 2026-12-30**, 9,117 tests of core, tui and pathlamp passed at 050b9dbd0. Known limit: a triple click whose third press is held longer than the multi-click time before it is dragged selects by characters.
* **The contract:** `docs/command-signatures.md`, `sel.start`, `sel.set`, `sel.get`, `sel.yank` and `user.send`.
* **Mended before the merge** (found by a fresh review, 2026-12-30, by reading; no case where wrong lines are taken):
  1. `docs/configuration.md`, the parts on `V` and on the triple click, says still that a row's own text is copied.
  2. **Settled:** after a triple click the last line end is left out, as on `main`: pasted into a shell, a command must not run by itself. `V` keeps it. The texts for the contract and the changed assertion in `tests/mouse_click_select.rs` follow; what is taken stays whole lines else.
  3. `sel.get` reads the text a second time for every selection and compares; only one by lines with another range needs both.
  4. `put_free_end` (`selection.rs`) leaves `as_given` true: triple click above a drawing in a quote, move down onto it, resize: `sel.get`'s `range` shrinks to the block's own source. (Not by a resize: by the exchange of a large markdown's plain text for its parsed one. Mended, 15320306c.)
  5. Tests: what is taken for `V` over a frame, a spacer, a results list and a table row whose cells wrap; a resize between marking and copying; `v` after `sel.set mode=line`; `S` for several rows, and with wrapping off; that `taken` is there at all in `record_selection_property.rs`.

**Verified 2026-12-31:** 7 red commits proven. The line end that a triple click leaves out stays out when the selection is then moved, until one is made anew (a resize brought it back at first). `ci --affected` at ee618bb59 ran everything: 15,317 tests passed and one failed, `the_last_come_when_another_document_was_shown_meanwhile`, a race in a helper of the
drawings' tests by reading (the 0.4 session has it); its test program passed whole when run again (445). The steps of `ci` after the tests were run one by one.

Seen on the way, not changed: a resize can change which lines a `V` selection covers, when its rows wrap otherwise (`> $$x^2$$` joined with the line below: 0 to 22 at 80 columns, 0 to 16 at 12).

**After the merge, 2026-12-31:** the 0.4 session's `ci` found a random case in which `further_rows_property.rs` failed: rows of a table record that is written over several lines of the file. `V` takes the lines that the marked rows show, there as elsewhere, so part of such a record
can be copied without the rest of it. That is the rule (P130), and the test now compares each copy with the lines of its own file.
