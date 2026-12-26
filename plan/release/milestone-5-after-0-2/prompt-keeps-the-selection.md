# A selection made with the keyboard is there in the `:` prompt

As a reader who selects with `V` or `v`
I want the selection to stay when I open `:` or the list of panes
so that a command can use what I selected.

## Refinement

* **Found 2026-12-26** by the review of send-picks-the-pane; older, seen on `main`. `V j`, then
  `:user.send …`: "nothing is selected". With `v l l` the same. So no selection made by the keyboard
  can be sent by a typed command, and after Escape in the list of panes it is gone.
* A prompt that opens, but the search prompt, ends the cursor mode, and that drops the selection
  (`leave_unfocused` in `crates/pathlamp-tui/src/column.rs`, `leaves_cursor_mode` in `prompt.rs`).
* **Settled, near vim** (there `:` in visual mode works on what is selected): the `:` prompt and the
  list of panes leave the cursor mode, the column cursor and the selection as they are. Escape gives
  back exactly what was there. After a command has run they are still there, unless the command moved
  the reader to another document or changed them itself; vim ends visual mode here, but a reader who
  sends a selection may send it again. The finders of files and headings, the project search and `&`
  end the mode as now when they go somewhere, not when they open.
* **Settled after the tests, 2026-12-26:** a command from the prompt does to the mode what the same
  command does without a prompt: a jump ends it, in the same document too (`:nav.goto line=4`), a motion
  extends the selection. A finder, the project prompt or `&` accepted without going anywhere (an empty
  line, the place already shown) leaves the mode on. A reload that changed the text ends the selection
  and keeps the column, as without a prompt. `:sel.yank` ends the mode as `y` does.
* `v l l` above selects nothing: the first `v` in the document turns the column cursor on, the second
  anchors (`v v l l`; in the less profile `esc v`, then `v` or `V`). The tests say it right.
* Send-key needs it: `S` in the cursor mode.

## Acceptance criteria

- [ ] `V j` and `v v l l`, then `:user.send` with a fake multiplexer: the selected text is sent. The same
      for `:sel.yank` and `:prompt.open kind=panes`.
- [ ] Escape in any prompt gives back the mode, the cursor and the selection, in the vi, emacs and less
      profiles.
- [ ] A finder that goes to another place ends the mode, as now; the search prompt extends a
      selection, as now.
- [ ] While the prompt is open its keys are the prompt's; the selection is drawn.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100). After send-picks-the-pane, before send-key. Opus
  review: it changes the view.
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).
