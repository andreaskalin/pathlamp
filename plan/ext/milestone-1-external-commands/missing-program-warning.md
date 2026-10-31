# A missing program is reported, never silent

As a reader who declares hooks and user commands
I want a program that is not there reported, with the file and line
that names it
so that a typo in my configuration never fails in silence.

## Refinement

* **Decided** by Andreas in ext 1's demo (2026-10-31): "Yes! No silent
  errors." Today a hook whose program is not there does not run, and
  nothing reports it (`docs/configuration.md`, Hooks). A user command
  whose program is missing fails with 1004 `user.program_missing` when
  called, which is not silent, but nothing says so at load.
* **Wanted:**
  * At load and at `config.reload`: a hook or a user command whose
    `run` program cannot be found (not on `PATH`, not there, not
    executable) is a configuration issue, as an unknown field is: a
    warning with its file and line, shown where configuration issues
    are shown today (`config.sources`, the viewer's start-up message).
    It is still registered: the program is looked up each time it
    runs, and may be installed later.
  * When a hook is triggered and its program is missing: the viewer
    says so in the status line, as for a user command that failed
    (`hook:<event>: program missing`), at most once per hook until the
    configuration is reloaded, so a hook on a frequent event does not
    fill the line.
* `docs/configuration.md` (User commands, Hooks): replace "nothing
  reports it" with what is reported.
* Test first: `red:` commits, then the fix.
* **Split roles:** none. **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [x] A hook and a user command whose program is missing each give one
      configuration warning naming the file and line, at load and
      after `config.reload`; both are still registered.
- [x] A triggered hook whose program is missing puts
      `hook:<event>: program missing` in the status line once, and not
      again for the same hook until `config.reload`.
- [x] A program that is there gives no warning.

## Execution notes

* **Crates:** codeless-ext (`hooks.rs`, user command loading),
  codeless-core (`commands/hooks.rs`), codeless-tui (`user_output.rs`).
* **Commands:** none new.
* **Depends on:** none.
* **Model:** sonnet.

## As built

* One lookup: `found(declaration)` in `commands/user.rs` calls
  `spawn::resolve` with the inputs a run uses, and `program()` uses it,
  so load and run cannot disagree. `declared_by` (shared by user
  commands and hooks) parses and merges the layers and adds a warning
  for each declaration in effect whose program is not found, with the
  winning file and the table's line (`Declarations.lines`, new in
  `codeless-ext/src/declare.rs`). A declaration replaced by a later
  layer gets none; every declaration stays registered.
* Warning: ``warning: `commands.gone`: no program `<program>` (a bare
  name is looked up on PATH); it is kept, and looked up each time it
  runs`` (`` `hooks."doc.opened"` `` for a hook). `config.reload`
  counts it among its `failures`, as the unknown-event warning.
* A triggered hook whose program is missing publishes `user.finished`
  (`command: "hook:<event>"`, `state: "error"`, the 1004 error, no
  `job`) once per hook until the next install; the viewer shows
  `hook:<event>: program missing`. A hook on `user.finished` may run for
  it, bounded by the once-per-hook rule.
* Gap, moved to hook-on-every-open: the viewer subscribes to
  `user.finished` after the first open, so the first file's hook
  message is not shown (the start-up warning is).
* `docs/configuration.md` (User commands, Hooks) says what is reported.
  `user_foreground.rs`'s test now expects the one warning.
* Verified by the orchestrator: `cargo xtask ci` green, red 1 of 1,
  `cargo xtask stress` 10 of 10.
