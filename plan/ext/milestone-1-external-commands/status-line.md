# Output in the status line

As a reader
I want to see what a user command said, and whether it failed, in the
status line
so that a `stdout = "status"` script and a script that writes to stderr
are useful in the viewer, not only through `--wait`.

## Refinement

* The viewer shows, in the status line's message slot, what a finished
  user command or hook came to: for `exit` 0, the result's `status`
  when there is one (a `status`-mode command), else nothing new; for a
  nonzero `exit`, `user.<name>: exit <n>` followed by the first line of
  stderr when there is one; for a `commands`-mode result with failed
  lines, `user.<name>: <k> lines failed` with the first failure's
  message; for a 1005, `user.<name>: timed out`. A hook's name is
  `hook:<event>`.
* Stderr of a command that exited 0 is shown too, alone, since it is
  the channel that is never ignored (output-handling).
* The text is program output: it goes through the status line's
  existing `clean` (control and bidi characters replaced) and is cut to
  the room as every message is; a multi-line message is its first line.
* The message replaces the one shown, as a reload's does, and the next
  key's command clears it as today (`front_end.rs::keys_ran`).
* No key, no widget beyond the message slot that exists: this is the
  viewer reading an event, as it reads `doc.reloaded`.

## Adjusted (2026-10-18, against the code)

Added to the milestone on 2026-10-18: the demo's last line ("the
status line shows `128 words`") has no client that would show it
without this story (question 12 of the milestone).

* **What exists and is reused.** `crates/codeless-tui/src/reload.rs`
  is the pattern exactly: `subscribe` once with
  `bus().subscribe_in_process("doc.reloaded")` into a field of
  `ViewState`, `refresh` drains the receiver in `FrontEnd::dispatched`
  (`front_end.rs`) and sets the message with `ViewState::set_message`;
  `status.rs::clean` and `draw` cut and clean every message. The event
  is `user.finished` (`jobs/mod.rs::publish_finished`), whose `data` is
  the job's `Status` (`command`, `state`, `result?`, `error?`), the
  result being output-handling's `{exit, stdout, stderr, truncated,
  status?, commands?}`. `view.render` on `Client::new_virtual` is how
  the tui's tests read the screen (`crates/codeless-tui/tests/*.rs`).
* **Files touched:** `crates/codeless-tui/src/user_output.rs` (new),
  `view.rs` (the field), `front_end.rs` (the refresh call), tests in
  `crates/codeless-tui/tests/`, `docs/configuration.md` (one paragraph
  in "User commands").
* **Split roles:** none (`clean` is not changed).
* **Points:** 2.
* **Model:** sonnet.

## Acceptance criteria

- [x] After a `stdout = "status"` fixture command finishes in a session
      with a virtual client, `view.render`'s status row shows its
      trimmed stdout (`128 words`), and a following key's successful
      command clears it.
- [x] A fixture that exits 1 with a line on stderr shows `user.<name>:
      exit 1: <stderr line>`; a fixture that exits 0 with stderr shows
      the stderr line alone.
- [x] A `commands`-mode fixture with one failed line shows
      `user.<name>: 1 line failed: <message>`; one with no failures
      shows nothing new.
- [x] A status text holding an escape sequence and a bidi control is
      shown with those characters replaced, never written raw to the
      screen (the rendered row holds no control character).
- [x] A timed-out `filter` fixture shows `user.<name>: timed out`.

## Execution notes

* **Crates:** codeless-tui.
* **Commands:** none new.
* **Depends on:** output-handling.
* **Model:** sonnet.

## As built (2026-10-29)

* `crates/codeless-tui/src/user_output.rs`, after `reload.rs`'s pattern:
  the client subscribes to `user.finished` once and, after each
  dispatch (`FrontEnd::dispatched`), takes the last event with something
  to say; a pure `message(&Value)` makes the text. The text is cut to
  its first line and goes through `ViewState::set_message`, so
  `status::clean` replaces control and bidi characters, and the status
  line cleans and cuts it again.
* **What is said**, in this order: a timeout (`user.timeout`)
  `<command>: timed out`; a nonzero exit `<command>: exit <n>[: <first
  stderr line>]`; a signal `<command>: ended by a signal`; failed
  `commands` lines `<command>: <k> line(s) failed: <first message>`;
  exit 0 with stderr, that line alone (so stderr hides a `status`:
  "stderr is never ignored"); else the `status`. Other errors,
  cancellation and an empty result leave the message as it was.
* **Hooks** are told the same way, by the job's command:
  `hook:doc.opened: exit 2: …`.
* **Verified by the orchestrator:** red 1 of 1, fmt, clippy, deny; the
  suite green but the six file-watch targets (inotify held by another
  project's codegraph server).
