# ext 3's surviving mutants

As a developer
I want ext 3's code tested where mutation testing found it untested
so that a broken pane list or session server cannot pass the suite.

## Refinement

* **Found by ext 3's milestone-end mutants run** (2026-12-16, on
  `main` a293fa45, `--in-diff` over the lines of its ten stories'
  commits, each crate with its own tests and the binary's). Done:
  `pathlamp-ext` 8 missed of 163, `pathlamp-rpc` 3 of 30,
  `pathlamp-config` and `pathlamp-command` none. Still to run:
  platform, term, core, tui, pathlamp; their survivors are added here.
* **Where:** `pathlamp-ext` `panes.rs` `number` (a pane id must be
  digits: the guard always true, `&&` → `||`), `rows_for` (`==` →
  `!=`; the empty-rest guard), `parse_tmux` (a division and an
  addition in the pane geometry); `send.rs` `address_error` (`||` →
  `&&`). `pathlamp-rpc` `Server::bind_free` (only `AddrInUse` moves on
  to `NAME-2`), `Handle::rename` (`>` → `>=`), `Server::shutdown` (a
  `!` deleted).
* **Rule:** tests through the public API or dispatch, asserting what a
  reader or script notices; a test failing on today's code is a bug:
  stop and report it.

## Acceptance criteria

- [x] Each survivor is killed by a test or shown equivalent (reason
      here); the orchestrator reruns `cargo mutants --iterate` on the
      crates.

## Execution notes

* **Crates:** pathlamp-ext, pathlamp-rpc (tests). No behaviour: one
  agent. **Points:** 3. **Model:** sonnet.

## First part, as built (2026-12-16)

Tests in `pathlamp-ext` (`tests/panes.rs`, `panes_tmux.rs`, `send.rs`)
and `pathlamp-rpc` (`tests/names.rs`) kill 10 of the 11: a pane id
`+5` (which `u64::parse` takes) is no pane; only the paired pane is
marked; `~` and `~/devel` for panes in and below home; tmux records
with and without the last line feed; an empty `to` or one with a
control character; `bind_free` returns an I/O error, not a fallback,
for a directory that does not exist; a socket path of exactly the
maximum length works on rename and one more byte does not.
Equivalent: `Server::shutdown`'s `!` (it matters only when the accept
thread does not end within a second, which no test can cause through
the public API; the extra `remove` is a no-op on a file that is no
longer the server's). The story stays open for the crates still to
run (platform, term, core, tui, pathlamp).

### Rerun (2026-12-17)

`--iterate` at main 39b09d51: `pathlamp-ext` no survivors;
`pathlamp-rpc` one, `Server::shutdown`'s `!` (equivalent above). The
first part is verified; `pathlamp-platform`, `-term`, `-core`, `-tui`
and `pathlamp` run next.

### Second part: `pathlamp-platform` (2026-12-17)

First run at main 39b09d51: 39 mutants, 25 caught, 7 unviable, 7
missed, all in `crates/pathlamp-platform/src/ipc.rs` (the Unix `imp`):
`listening` replaced by `Ok(true)` and by `Ok(false)` (line 95);
`Endpoint::rename` `>` → `>=` (231, the path-length check);
`imp::listening` `<` → `==` and `<` → `<=` (471);
`imp::Listener::bind_first` `>` → `>=` (681) and its match guard
`AddrInUse | AlreadyExists` → `true` (687). Same rule as above.

#### As built (2026-12-17)

All seven killed, each checked by applying the mutant by hand, seeing
a test fail and reverting. No test failed on today's code.

* `listening` → `Ok(true)` / `Ok(false)`: `tests/ipc_listening.rs`
  calls `ipc::listening` on a socket someone listens at (true), on a
  stale socket file (false) and on a path with no file (false).
  `Ok(true)` is also caught by the stale and missing cases, `Ok(false)`
  by the live one.
* `Endpoint::rename` `>` → `>=`: `ipc_names.rs`, a rename to a path of
  exactly `max_path_len()` bytes works and the socket accepts there
  (the old test only had a path one byte or more over).
* `imp::listening` `<` → `==` and `<` → `<=` (line 471 is the check of
  `socket(2)`'s result, `fd < 0`): `tests/ipc_descriptors.rs`, one test
  in a binary of its own. With standard input closed the probe's
  socket is descriptor 0, and a live socket must still read `true`
  (kills `<=`, which called a valid descriptor 0 an error). With
  `RLIMIT_NOFILE` lowered to 0 the probe fails with `EMFILE` (kills
  `==`, which went on with descriptor -1).
* `bind_first` `>` → `>=` (681): `ipc_names.rs`, a list with one path of
  exactly `max_path_len()` bytes binds it; the mutant passed it over
  and returned `AddrInUse`.
* `bind_first` guard → `true` (687): `ipc_names.rs`, a stale socket in
  a directory that cannot be written (mode 0500, its `.lock` file
  already there) makes `bind_first` return `PermissionDenied` and not
  go on to a free path in another directory (skipped as root).

### Third part: `pathlamp-term` (2026-12-17)

First run at main 39b09d51: 20 mutants, 17 caught, 1 timeout
(`title.rs` `sequence` `-=` → `/=`, loops: caught), 1 unviable, 1
missed: `src/bin/fixture.rs` line 101, the guard `title=` → `true`.
Not product code: the test fixture's usage message for an unknown step,
which no test sends; left without a test (a test of a test tool).

### Fourth part: `pathlamp-core` (2026-12-17)

First run at main 39b09d51: 154 mutants, 117 caught, 30 unviable, 7
missed: `commands/send.rs` `terminal_number` `||` → `&&` (line 382);
`unreadable`'s guard `tool == Tool::Tmux` → `true`, → `false`, and
`==` → `!=` (454); `pair` `!=` → `==` (610); `commands/user.rs`
`run_calls_chained`'s guard `cleanup` → `true` and → `false` (838).
Same rule as above.

#### As built (2026-12-17)

All seven killed, none equivalent; each checked by applying the mutant
by hand, seeing a test fail and reverting. No test failed on today's
code. The tests are on the binary (`pathlamp ctl` against a real
`serve --headless` and a stub `zellij` or `tmux`), because the programs
a send starts are on its `PATH`. Line numbers are those of the file as
it is now.

* `terminal_number` `||` → `&&` (382): `crates/pathlamp/tests/send_panes.rs`,
  `an_own_pane_that_is_no_number_is_no_pane_a_send_could_be_refused_for`.
  With `ZELLIJ_PANE_ID` set to `+2` (which `u64::parse` takes, a
  zellij id it is not) pairing `2` must work; the mutant read the own
  pane as 2 and refused with 1001 `send.own_pane`. An empty string
  needs no case: `parse` fails on it either way.
* `unreadable` guard (454), `true`, `false` and `!=`:
  `send_panes.rs`, `a_list_that_is_not_json_says_so_and_names_no_other_tool`
  (zellij's message is "not the JSON expected" and does not name tmux;
  kills `true` and `!=`), and `send_panes_tmux.rs`,
  `a_tmux_list_that_is_not_the_one_asked_for_says_so_and_a_list_over_the_limit_says_how_big`
  (tmux's message is "not the one tmux was asked for"; kills `false`;
  it also checks the over-the-limit message, which names neither).
* `pair` `!=` → `==` (610, `slot.recorded.retain(|(t, _)| *t != tool)`):
  `send_panes_tmux.rs`, `pairing_zellij_keeps_the_command_recorded_for_tmux`.
  It needs two tools paired at once: tmux is paired, then zellij (a
  stub `zellij` beside the stub `tmux`); the mutant dropped tmux's
  recorded command, so a send to tmux after its pane ran another
  command was not refused with 1004 `send.pane_changed`.
* `run_calls_chained` guard `cleanup` (`user.rs` 838), `true` and
  `false`: `send_panes_tmux.rs`,
  `a_send_whose_next_call_cannot_start_is_1004_program_missing` (tmux is
  gone after `load-buffer`, so `paste-buffer` cannot start; must be 1004
  `user.program_missing`; kills `true`, which ended it as a success) and
  `a_send_whose_cleanup_call_cannot_start_ends_with_the_failure_that_called_for_it`
  (`paste-buffer` fails and tmux is gone, so `delete-buffer` cannot
  start; the result is the paste's exit 1 and not a missing program;
  kills `false`). A cleanup call is run only after a failure, so a
  successful send never reaches it; the first try had no failure and
  did not kill `false`.

### Fifth part: `pathlamp-tui` (2026-12-17)

First run at main 39b09d51: 11 mutants, 9 caught, 2 timeouts
(`client.rs` `Client::titles` replaced by an empty or one-title list:
the tests wait for a title that never comes; caught). No survivors.
`pathlamp` (the binary) runs last.

## Verified (2026-12-17)

`cargo mutants --iterate` at main 9a9bb222, with the second and fourth
parts' tests merged: `pathlamp-platform` no missed mutants;
`pathlamp-core` 8 tested, 8 caught. With the first part (ext, rpc:
only the listed equivalent), the third (term: the test fixture's line)
and the fifth (tui, pathlamp: none), every crate of ext 3's diff is
done. Ticked.
