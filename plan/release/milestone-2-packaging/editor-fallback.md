# The editor without `$EDITOR`

As a reader on a stock Ubuntu or Debian
I want the editor key to open an editor without my setting `$EDITOR`
so that the handoff works with zero configuration, as git's does.

## Refinement

* **Found 2026-11-14** by Andreas in ext 2's demo: `user.open_editor`
  answered `editor.none`, because Ubuntu sets neither `$VISUAL` nor
  `$EDITOR`; it chooses the editor with the `editor` alternative
  (`/usr/bin/editor`, `update-alternatives`).
* **Decided by Andreas, 2026-11-14 (P84).** After `$VISUAL`, `$EDITOR`
  and the option `editor.command`, the platform's default editor:
  `editor` when it is on `PATH`, else `vi`; on Windows `notepad`.
  `editor.none` (1004) only when none of them is found on `PATH`, and
  its message names what was tried. The default's name is
  `codeless-platform`'s to know (hard rule: the one crate that knows
  the operating system), as the opener's is (P55).
* **The editor table.** `editor` is a symlink to whichever editor the
  alternative names, so its line form is unknown: it gets the `+LINE`
  fallback (P54), which nano, vim and the other Debian alternatives
  accept. `vi` and `notepad` have rows already.
* **Contract**: the orchestrator changes the `user.open_editor` row in
  `docs/command-signatures.md` and the resolution list in
  `docs/configuration.md` when the story merges.
* **Split roles:** none. **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [x] With none of `$VISUAL`, `$EDITOR`, `editor.command` set and an
      `editor` on `PATH`, `user.open_editor` runs `editor +LINE FILE`;
      without `editor` but with `vi`, it runs `vi` in vi's form
      (command tests with a fake `PATH`; no real editor starts).
- [x] With none found, 1004 `editor.none`, the message naming
      `VISUAL`, `EDITOR`, `editor.command`, `editor` and `vi`.
- [x] The platform's default list is a pure function of the OS, tested
      for each.
- [x] `user.open_editor`'s description says that the editor has exited
      when the command answers and the job is `done` at once
      (`job.status`), though the handle says `running` as every handle
      does (found in the same demo; the reference is generated).

## Execution notes

* **Crates:** codeless-platform (the default list), codeless-core
  (`commands/editor.rs`).
* **Depends on:** none.
* **Model:** sonnet.

## As built

* `codeless-platform/src/editor.rs`: `default_editors_for(os)` (pure:
  Windows `["notepad"]`, else `["editor", "vi"]`) and `default_editors()`
  for the current OS.
* `user.open_editor` looks `PATH` up through the same `EditorEnv` slot as
  `VISUAL` and `EDITOR` (so tests give a fake `PATH`), finds the first
  default with `clipboard::find_on_path`, and runs it by the absolute path
  found. `editor.none` (1004) names `VISUAL`, `EDITOR`, `editor.command`
  and the defaults tried.
* The description's claim: the editor has exited when the command answers.
  `job.status` does NOT say `done` at once: the job is finished by a worker
  thread, so the first `job.status` can still say `running`. The
  description therefore says `job.wait` returns at once and `job.status`
  says `done` as soon as the job has been collected.
* `editors.rs` and its table are unchanged (`editor` uses the `+LINE` row).

**Verified by the orchestrator, 2026-11-15:** criterion 4's premise did
not hold (`job.status` can say `running` until the job is collected), so
the description says what does hold: the editor has exited, the result
is settled and `job.wait` returns it at once. The `editor.none` message
was reworded to "there is no `editor` or `vi` on `PATH` either".
