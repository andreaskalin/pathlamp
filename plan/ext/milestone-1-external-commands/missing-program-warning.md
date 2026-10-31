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

- [ ] A hook and a user command whose program is missing each give one
      configuration warning naming the file and line, at load and
      after `config.reload`; both are still registered.
- [ ] A triggered hook whose program is missing puts
      `hook:<event>: program missing` in the status line once, and not
      again for the same hook until `config.reload`.
- [ ] A program that is there gives no warning.

## Execution notes

* **Crates:** codeless-ext (`hooks.rs`, user command loading),
  codeless-core (`commands/hooks.rs`), codeless-tui (`user_output.rs`).
* **Commands:** none new.
* **Depends on:** none.
* **Model:** sonnet.
