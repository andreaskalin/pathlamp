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
