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

- [ ] Each survivor is killed by a test or shown equivalent (reason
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
