# Ask again when the index is there

As a reader
I want the viewer to ask for the definition again by itself once the
index it started has been built, when I have done nothing meanwhile
so that I see the whole answer without pressing the key a second time,
and am never moved while I am reading or moving on.

## Refinement

* **From P56 (3)** (`docs/decisions.md`, 2026-10-13): a single
  candidate is followed also when the answer is not complete, and the
  client says `not indexed yet: there may be more definitions`. This
  story makes the client ask again when the `sym.index` job that ask
  started has finished, unless a key was pressed meanwhile. It is
  client behaviour in `codeless-tui`: the commands do not change, and
  a script keeps `complete` and `sym.finished` as its signal.
* **What is recorded.** In `front_end::keys_ran`, when a key's last
  command was `sym.definition` or `sym.references` and its result has
  `complete: false`, whatever `followed` says: the command, the
  result's `name`, the path of the document the view showed when the
  key was pressed (the view has not followed the session yet in
  `keys_ran`: its current document is the one the reader was in), the
  session's location right after the command (`session.info`:
  `location`'s path and line), and **the index job**: the `sym.index`
  job `job.list` shows running then. There is one at most: a session
  indexes one root at a time (`start_index` cancels the job before),
  and `ensure_index` starts none when that root's job runs, so a
  second key records the same job. The result carries no job id and
  gets none: that would be a contract change, and `job.list` is a
  table read on the main thread. A record replaces the one before.
  The record lives next to the `indexing…` state in
  `crates/codeless-tui/src/indexing.rs`, which already subscribes to
  `sym.*` and sees every `sym.finished` in `refresh`.
* **The record is dropped** by every key the loop delivers after the
  one that made it, resolved or pending (`keys_ran` is called for
  each, and for the key timeout), and by every mouse gesture the
  client handles (`FrontEnd::gesture`): both are the reader acting,
  and a reader who scrolled, searched, opened a pane or went back
  is not moved under their hands. A resize does not drop it: the
  terminal did that, not the reader, and a multiplexer resizes on
  attach. A resume after a suspend does not either: the suspend was a
  key, and dropped it then. A command from a script (`ctl`, the
  socket) does not drop it by itself, see the next bullet. The record
  is also dropped by `sym.finished` for the recorded job in state
  `cancelled` or `error`, with no re-ask: cancelled is the reader's or
  a script's doing (`job.cancel`, or a `sym.index` of another root,
  which cancels the running job), and the message line keeps what it
  says; `error` shows the job's error message as a key's failure is
  shown, since the index the reader was promised will not come.
* **The re-ask.** On `sym.finished` for the recorded job in state
  `done`, when the session's location is still at the place the
  answer left it (`session.info`: same path, same line, as
  `nav.history` compares places; so a script that jumped, scrolled by
  `nav.goto` or closed the document meanwhile makes no re-ask), the
  client dispatches the recorded command again with `name=<name>
  path=<the reader's document>`: the same name, the same root and
  the same ranking as the key's ask, read from nothing on screen. It
  runs in the turn that collects the job, in `dispatched`, and before
  `view::follow` there, so the frame of that turn shows the answer.
  It is one command, costing what the key cost. Asked once: a re-ask
  whose answer is still `complete: false` (a new job was started
  meanwhile) is not recorded again; the reader presses the key.
* **What the re-ask does to the screen**, by the commands as they
  are, nothing new in them:
  * `sym.definition`, one candidate again: the command jumps to where
    the reader already is. The history stores consecutive entries at
    the same place once (`HistoryStack::push`), so `nav.back` still
    returns to where the key was pressed, in one step; the `'` mark
    is the same place. The message line says `indexed: no other
    definition`.
  * `sym.definition`, several now: the ranked `results` document
    becomes current, a jump, as the key would have made it; the
    reader sees the full answer, which is what P56 asks. `nav.back`
    returns to the definition that was followed, then to where the
    key was pressed. Message `indexed: N definitions`.
  * the key's answer was a list already (`followed: false`,
    `complete: false`), of `sym.definition` or `sym.references`: the
    re-ask builds the list afresh under the same id (`jump_derived`
    replaces a derived document of the same path) at its first line,
    where the reader still is, so the history has no new entry and
    `nav.back` leaves to where the key was pressed. The `(indexing…)`
    notice line of find-references goes with the rebuild. Message
    `indexed: N references`, or `indexed: no references`, or
    `indexed: N definitions`.
  * an error from the re-ask (a `name` with control characters is
    re-asked as `flat` made it, and may be 1001) shows its message as
    a key's failure is shown.
* **`sym.references`** (find-references, being built on its own
  branch) gets the same re-ask with the same rules: its answer is
  always a list, so only the list case above applies. Its criterion
  below is written for that story as planned; if find-references is
  not on `main` when this story is dispatched, that criterion waits
  for it and is the last to be ticked, with its test added when both
  are on `main`.
* **Not re-asked**: a `sym.definition` or `sym.references` a script
  ran through `ctl` or the socket (`keys_ran` never sees it; the
  script has `complete`); under `codeless run` there is no loop and
  no job; a key whose answer was complete; a key whose answer was
  1001 `sym.not_found` with `complete: false` (changed by P64,
  2026-10-18: this one is now asked again; release 2's reask-not-made)
  (the reader was not
  moved, and the message says the project is not indexed: the reader
  presses the key again when `indexing…` is gone; a re-ask that could
  jump from a place the reader kept reading is the one thing this
  story must not do).
* **Where the client learns of keys**: `keys_ran` is the only call
  the loop makes for a key, and `gesture` for the mouse: the record
  and its dropping live in `front_end.rs` and `indexing.rs`, nothing
  in `codeless-core`'s loop changes.
* **Docs**: `docs/configuration.md`, the go to definition section
  ("Ask again when it is gone" becomes: the viewer asks again by
  itself when the index is there, unless a key was pressed; what the
  message line then says). The generated command reference is
  unchanged. **Contract**: none. The commands, their parameters and
  results, the events and the document model are as they are;
  `job.list`, `session.info` and `sym.finished` give the client what
  it needs.
* **Tests** drive the loop with the virtual client as
  `crates/codeless-tui/tests/cursor_definition.rs` does: a project of
  its own (a `.git` directory, no cache directory), the name defined
  once in the open file and once in another file, keys sent as
  `Event::Key`, the loop turned until a predicate holds, never a
  sleep. **Ordering is made deterministic by the channel**: a key or
  command sent before the turn that runs `g d` is in the loop's
  channel before the job is spawned, so before its `JobFinished`;
  tests of "meanwhile" send `g`, `d` and the key or command together,
  then turn. The state of the record (noted, dropped by a key, by a
  gesture, by `cancelled`, by `error`; re-asked once on `done`) is a
  pure piece of client state with a unit test module of its own, so
  the `error` case needs no failing job.

## Acceptance criteria

- [x] In a fresh session on the fixture, the column cursor on a call
      of a name the open file defines once and another file defines
      too, `g d` (vi) follows the open file's definition with
      `not indexed yet: there may be more definitions` on the status
      line; the loop turned until `sym.finished` has been collected,
      with nothing else sent, has the `results` document
      `results:sym.definition:<name>` current with both candidates,
      the message `indexed: 2 definitions`, and `nav.history` is where
      the key was pressed, the definition followed, the list, with the
      list current; `nav.back` twice is back at the start.
- [x] The same with a name defined only in the open file: after
      `sym.finished` the session is at the definition, `nav.history`
      has the entries it had right after `g d` and no more, and the
      message reads `indexed: no other definition`.
- [x] `g`, `d` and `j` sent together, then the loop turned until
      `sym.finished` has been collected: the current document is the
      definition's file, no `results` document is open, and the message
      line is clear (as `j` leaves it). The same with a mouse wheel
      tick in place of `j`, and with `g` alone (a pending key).
- [x] `g`, `d` and an `Event::Resize` sent together: after
      `sym.finished` the list is current, as with nothing sent.
- [x] `g`, `d` and `Event::Command { "sym.index", path = another
      directory }` sent together (the running job is cancelled and a
      job for the other root started): after both jobs have finished
      no `results` document is open, the session is still at the
      definition, and the message still reads `not indexed yet: there
      may be more definitions`.
- [x] `g`, `d` and `Event::Command { "nav.goto", line = another line
      of the definition's file }` sent together: after `sym.finished`
      nothing was re-asked, as above.
- [x] Stability: the loop turned on, after the re-ask, with
      `sym.finished` of a later `sym.index` (started by a command with
      `rebuild=true`) makes no second re-ask: the current document and
      `nav.history` are as the first re-ask left them.
- [x] `sym.definition name=<name>` sent as `Event::Command` (a
      script's ask, not a key's) with the session not indexed: after
      `sym.finished` nothing is re-asked.
- [x] Unit tests of the record: noted; dropped by a key, by a gesture,
      by `sym.finished` in state `cancelled` and in state `error`;
      a `sym.finished` of another job changes nothing; `done` for the
      recorded job yields the re-ask once and leaves nothing recorded.
- [x] With find-references on `main`: `g r` on the name before the
      index is there gives the list with its `(indexing…)` notice;
      after `sym.finished`, the list is rebuilt with every reference
      and no notice, the message reads `indexed: N references`,
      `nav.history` has one entry more than before `g r` and
      `nav.back` returns to where the key was pressed.
- [x] `docs/configuration.md` says what the viewer does when the index
      is there; `cargo xtask ci`, `cargo xtask stress` and the keymap
      lint pass.

## Execution notes

* **Crates:** codeless-tui (`indexing.rs`: the record and the re-ask;
  `front_end.rs`: `keys_ran` and `gesture` note and drop it), docs.
  Nothing in codeless-core.
* **Commands:** none new. sym.definition and sym.references (re-asked
  by the client), job.list and session.info (read by the client).
* **Depends on:** goto-definition; the last criterion on
  find-references.
* **Model:** sonnet. **Split roles** (`CLAUDE.md`, the main loop): one
  agent writes the `red:` commits, the orchestrator runs `cargo xtask
  red` on them, a second agent implements on the same branch without
  changing those tests; `cargo xtask stress` before the merge.
* **Points:** 3.

## As built

* **Where.** `crates/codeless-tui/src/indexing.rs`: `Asked` (command,
  name, the reader's document id, the session's place, the job), the
  state machine in `Indexing` (`note`, `forget`, `ended`, `due`) with
  its unit tests, `keys_ran` (notes) and `reask` (acts). In
  `front_end.rs`: `keys_ran` calls `indexing::keys_ran` first (so
  every key, resolved or pending, and the key timeout, drops what was
  noted), `gesture` drops it when the gesture was handled, and
  `dispatched` calls `indexing::reask` before `help::fit` and
  `view::follow`. Nothing in `codeless-core`; no contract changed.
* **The job.** `job.list` runs in `keys_ran` and collects finished
  jobs, so the job may be `done` already when the key's answer is
  looked at (a small project): the last `sym.index` job that is
  `running` or `done` is recorded, and its `sym.finished` is then
  already in the client's queue, so the re-ask happens in the same
  dispatch. A job that is `cancelled` or `error` at that point
  records nothing.
* **The reader's document** is the view's active document id, which
  for a file is its path.
* **Messages.** `indexed: N definitions` (from the result's
  candidates), `indexed: no other definition` (`followed`),
  `indexed: N references` / `no references` (links of the rebuilt
  list), with singular for one. A re-ask whose answer is not complete
  again sets no message and is not noted.
* **Limit.** The location rule does not prevent a re-ask when the
  recorded job was already `done` before a script's `sym.index` of
  another root cancelled it: the job then really finished and the
  answer asked again is for the key's root. Only a test that sends
  that command right behind `g d` on a tiny project can meet it.
* **Test cost.** `a_later_index_job_makes_no_second_re_ask` indexes
  the working directory with `rebuild=true` (the current document is
  the list, so the root falls back to the working directory), which
  takes over a minute in a debug build.
