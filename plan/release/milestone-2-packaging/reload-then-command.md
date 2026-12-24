# Commands after a reload in one request see the new text

As a script author
I want a command after `doc.reload` or `doc.open` in the same request to
work on the text just read
so that I do not need a second request to be right.

## Refinement

* **Found 2026-12-19** by reload-place-regressions; older than that day.
* The view catches up with the session once per request. So after
  `doc.reload`, `view.goto` with `target` `line` counts in the text still
  shown: with two lines inserted above, 20 goes to the old line 20, now
  22. (Before reload-place-regressions the motion was lost.)
* `doc.close` and `doc.open` of a changed file in one request show the
  old text (reproduced): path and revision are the same, so the view
  keeps its layout.
* The tests of reload-place-regressions that state the old-text line
  numbers change with this story.
* From the review of search-place-mode-off, the same cause: `view.scroll` then
  `search.start` in one request loses the scroll, and `nav.goto` then
  `prompt.open` puts the old view's line into the new document.

## Acceptance criteria

- [x] `doc.reload` then `view.goto`, `view.cursor` or `view.scroll` in one
      request does what they do in two.
- [x] `doc.close` then `doc.open` of a changed file in one request shows
      the new text.

## Execution notes

* **Crates:** pathlamp-tui, maybe pathlamp-core. **Split roles** (P100).
* **Points:** 5. **Model:** sonnet (writer), opus (implementer).

## Test writer's notes (2026-12-24)

* **The rule the tests state:** N commands in one request give the same
  answers, screen, view, session place, marks and bookmarks as the same
  N in N requests. It covers this story and reopen-in-one-request-stale.
* **Three paths run several commands before the view catches up:** a
  JSON-RPC batch array (`crates/pathlamp-core/src/wire.rs`), the lines a
  user command prints with `stdout = "commands"` (`run` in
  `crates/pathlamp-core/src/commands/user_output.rs`; hooks bind the
  same commands), and a command after `keys.feed` in a batch. The second
  runs in a job's follow-up, inside the core, so a change to the batch
  alone does not reach it.
* **Right already** (guards): keys within one `keys.feed` call, which
  catches up between keys; request lines queued for one turn of the
  loop, so also `ctl --batch`; a pane opened and closed between view
  commands.
* **Tried against a throwaway prototype** (not committed): the hook
  `keys.feed` uses between keys, called before each request of a batch
  and before each printed line, turns every red test green. It is not
  enough for the cost guard: a full catch-up costs 70-130 us a command
  in a debug build, over the bounds. The catch-up has to be skipped, or
  be far cheaper, when nothing has happened that it must see.
* **Files:** `reload_then_command.rs`,
  `several_in_one_request_property.rs`,
  `several_in_one_request_guards.rs`, `one_request_budget.rs`,
  `one_request_common/`, all in `crates/pathlamp-tui/tests/`.
* **Old tests changed**, as they pinned the old behaviour:
  * `reload_then_move.rs`,
    `a_motion_of_the_view_and_lines_inserted_above_keep_the_text_gone_to`,
    now `a_motion_of_the_view_after_a_reload_counts_lines_in_the_new_text`:
    `view.goto` line 20 after `doc.reload` is line 20 of the new text,
    not the old line 20 (now 22).
  * `pane_close_place_cases.rs`,
    `a_location_a_script_gives_the_session_with_the_way_back_wins`, now
    `..._is_taken_as_in_a_request_after_it`: in two requests the view
    goes back to the place left and only the session takes the script's
    `nav.update`; in one request the view took it too.
* **Cost guard:** ratios to 1 000 `config.get` on a session with no
  view; today 1.8, 2.0, 4.1 (debug), 1.6, 1.9, 7.3 (release), bounds
  about three times that.
* **The property test** leaves out what jobs collected at a loop turn
  make (highlighting, implicit links, the `toc` pane), and
  `session.info`'s `generation` and `documents`.

## Settled by the orchestrator (2026-12-24)

* One rule for both stories, now in `docs/command-api.md`: commands of one
  request behave as the same commands sent one at a time. One branch does both.
* So a `nav.update` sent with the way back from a pane or the help moves the
  session only, as in two requests; the old test pinned an effect of the fault.

## Implementer's notes (2026-12-24)

* **Where the rule lives:** `between_commands` and
  `Session::catch_up_client` in `crates/pathlamp-core/src/session.rs`, the
  hook `keys.feed` already ran between keys, renamed. `wire.rs` calls it
  between the requests of a batch, `run` in `user_output.rs` before each
  printed line. The core knows nothing of the view.
* **Skipping it:** `is_caught_up` in `crates/pathlamp-tui/src/front_end.rs`
  compares what a catch-up reads: events published, options set, document
  width, the session's generation, and the key contexts, pending keys and
  follow state. A view that only moved tells the session its place and
  reads the heading trail. A new part of `catch_up` that reads something
  else must be added there; `one_request_catch_up.rs` has a case for each.
* **Hooks:** the turn now settles between the lines of a hook, so a hook on
  `doc.opened` that opens a document ran itself again without end. What a
  line did is taken in as the hook's before the turn settles (`act` and
  `rest` in `hooks.rs`); what other hooks and programs do there is not.
* **Nesting:** a program that prints its own command ends between the lines
  of its last run. `between_commands` stops at four deep; past that the
  client catches up at the end of the request.
* **Search marks:** the skip leaves them out, so `view.column`, the one
  command that reads them, asks for them itself (found by the review).
* **Cost** (ratio to the reference; debug, bounds 5.5, 6.0, 12.5): before
  1.8, 2.0, 4.2; after 2.2, 2.4, 8.8; in release (5.0, 6.0, 22.0) before 1.6,
  1.9, 7.3, after 2.3, 2.2, 12.6. A full catch-up each time gave 10.7 (debug)
  for the first. A batch that jumps between large documents costs what the
  same commands cost one by one (1,000 jumps between two markdown files of
  5,000 lines: 14 s); accepted.
* **Not covered:** what a job makes (the file finder's list, for one) comes
  at a turn of the loop, so a later command of the request does not see it.

**Verified (orchestrator, 2026-12-24):** one branch for reload-then-command and
reopen-in-one-request-stale: `xtask red` passed; full `xtask ci` passed. The
acceptance tests are unchanged by the implementer; the diff was read by the
orchestrator. An opus review (about 155,000 fuzz cases, one by one against a
batch) found a column cursor on old search marks, events blamed on the wrong
hook and unbounded nesting: fixed, red tests first. Accepted: a batch that
jumps between large documents costs what the commands cost one by one (1,000
jumps between two 5,000-line markdown files about 14 s), and keys wait for it.
