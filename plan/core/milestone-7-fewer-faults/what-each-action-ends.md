# One table says what each action ends

As a reader
I want a selection, a chosen link and a message to go when I have moved on
so that enter and `y` never act on something I have left behind.

## Refinement

* **Why:** "walking: N files", the chosen link and the selection after a click were each set in one place and never taken
  back in another. Each command must remember to do it.
* `crates/pathlamp-tui/src/ends.rs` says so for a click and the selection. It grows to all that is set for a while (the
  selection, the chosen link, the messages of the status line, the highlights of a search) and all that a reader does.
* **A new action or a new thing that is set does not compile until the table has an answer for it.**
* The rules are those decided already (P130 to P134). Where none is written, today's behaviour is kept and listed here.

## Acceptance criteria

The criteria that hold are those under "Adjusted" below.

## Execution notes

* **Crates:** pathlamp-tui
* **Depends on:** the 0.3 stories wheel-leaves-a-selection, moving-on-ends-the-choice-of-a-link, typed-command-keeps-its-message
* **Points:** 5. **Model:** opus (cross-cutting)

## Adjusted (2026-12-31)

**What exists**

* `effect` in `crates/pathlamp-tui/src/ends.rs:45` answers for a click and the selection only. Its one user is `mouse.rs:679`.
* The three stories it depends on are open. Each adds to `ends.rs`, so this section is checked once more when they are in.

**Who ends what on its own today**

| Set for a while | Ended in |
|---|---|
| selection | `column.rs` (`leave_cursor_mode`, `view.column` off), `selection.rs` (`sel.clear`), `view.rs` (another revision, a jump, another document), `record.rs` (`leave_changed`), `mouse.rs` by the table |
| chosen link | `view.rs` (each new layout, a jump). Kept over a layout on purpose in `view.rs` (`set_document_written`), `hints.rs`, `waiting.rs`, `opened.rs` |
| link hints | `hints.rs` (four places), `view.rs` (two) |
| question about an outside link | `external.rs` (two), `view.rs` (two) |
| message | about 15 files: `front_end.rs` (`keys_ran`), `format.rs`, `reload.rs`, `failed_jobs.rs`, `prompt.rs`, `prompt/finder.rs`, `prompt/panes.rs`, `indexing.rs`, `external.rs`, `send.rs`, `yank.rs`, `wrap.rs`, `link.rs`, `results.rs`, `view.rs` |
| highlights of a search | **the core**: `search.clear` and the search trail |

**Wrong or missing in the story**

* **"Does not compile" can be had for half of it.** What is set, and the kinds of action, are enums with a `match` without
  `_`: a new one does not compile. But a command is a name in the registry, not a Rust type. For those a **test over
  `Registry::commands()`** holds that each one has a kind of action.
* **The highlights of a search belong to the core** and to scripts (`search.clear`). The table says when they end; ending
  them stays that command. No second way in the viewer.
* **A message has no owner.** `ViewState.message` is a text (`view.rs:1548`), and `take_back` (1949) finds its own by
  comparing texts, so two equal messages of two owners cannot be told apart.
* A document that is closed or reloaded is no action of the reader's. The selection ends there because its text is gone.
  That stays in `view.rs` (said in P132's story, click-ends-a-selection, too) and is named in the table's comment.
* The places kept for a way back (`held`, `placed`, `typed`, `switched`) are the place stories' and are left out here.

**Split** (over 5 as it stands)

1. **what-each-action-ends, 5 points:** selection, chosen link, hints, question, and when a search's highlights end.
   - [ ] `ends.rs` answers for each kind of action and each of these things, in one `match` without `_`.
   - [ ] Each registered command has a kind of action; a new one without fails a test that says what to add.
   - [ ] The places in the table above that end them for a reader's action are gone. Those that stay (the text is gone) are
         listed here.
   - [ ] The rules are P130 to P134; where none is written, today's behaviour is listed here and held by a test written
         before the change.
2. **a-message-knows-whose-it-is, 5 points** (opus, cross-cutting).
   - [ ] A message is set with its owner: the last key's answer, a job, a prompt, a reload, the format of a document, a list
         or the index, a send, a question.
   - [ ] It goes when its owner ends, by the table; an owner takes back its own message and no other, also when the texts
         are the same.
   - [ ] No text is compared any more to find a message.
   - [ ] No message goes earlier or later than today but those listed here.

**Files:** `crates/pathlamp-tui/src/ends.rs`, `front_end.rs`, `view.rs` and the files of the table.
**Roles:** one implementer each and a fresh reviewer: no sanitising, no source mapping, not the loop.
**Beside:** jobs-are-asked-in-one-way. **Not beside** the place stories.
