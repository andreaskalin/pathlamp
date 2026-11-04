# The Windows opener runs what a file name says

As a reader on Windows
I want a file opened in its program and nothing else
so that a file name in a repository I cloned can never run a command.

## Refinement

* **Found 2026-11-04** by the review of ext 2 open-with. On Windows
  `user.open_with` hands a file with no `[open_with.<ext>]` rule to
  `cmd /c start "" <path>` (`codeless_platform::spawn::opener_for`).
  `cmd.exe` parses its command line again: Rust quotes an argument
  only when it holds a space or a tab, so a path such as
  `C:\repo\a&calc` reaches cmd as `start "" C:\repo\a&calc`, and cmd
  runs `calc` as a second command. `|`, `<`, `>` and `^` misbehave the
  same way, and `%VAR%` is expanded even inside quotes. Linux
  (`xdg-open`) and macOS (`open`) take the path as one argument and
  are not affected.
* **Decided by Andreas, 2026-11-04 (P83): `ShellExecuteW`.** On
  Windows the opener is no program but a call to the shell's own
  "open this file" function, `ShellExecuteW` with the verb `open`,
  through `windows-sys` (already in `Cargo.lock` through crossterm;
  MIT or Apache-2.0, no C). No command line is built, so nothing can
  be injected. Not taken: `rundll32 url.dll,FileProtocolHandler`
  (undocumented, reports success when nothing opens), refusing names
  with cmd's metacharacters (some files could not be opened), and
  `explorer.exe` (always exits 1).
* **Where.** `codeless-platform` alone (hard rule: the one crate that
  knows the operating system): a function that opens a path with the
  platform's default program, which is `ShellExecuteW` on Windows and
  starts `xdg-open` or `open` elsewhere as today. Core's
  `commands/open_with.rs` keeps its shape for a rule; for the opener
  on Windows there is no child process, so the job's result has to be
  made from the call's return value: `exit` 0 when `ShellExecuteW`
  returns a value above 32, else a nonzero `exit` with the error
  named in `stderr` (for example "no program is associated with this
  file"), so that the status line shows it as it shows `xdg-open`'s
  exit 3. How the result is reached through the runner (a job that
  finishes at once, as `foreground` does) is the story's to design
  without changing the `user.open_with` contract beyond the row's
  opener list.
* **Contract**: the orchestrator changes the `user.open_with` row in
  `docs/command-signatures.md` ("`cmd /c start ""`" becomes "the
  shell's `open` (`ShellExecuteW`) on Windows") and the
  `codeless-platform` row in `docs/architecture.md` when the story
  merges; `THIRD-PARTY.md` records `windows-sys` as a direct
  dependency.
* **Testing.** This machine has no Windows target installed and the
  Windows CI job waits (P71), so nothing here can run the Windows
  path. The pure part (the result made from a return value) is tested
  on every platform; the call itself is checked by `cargo check
  --target x86_64-pc-windows-gnu` if the target can be added with
  `rustup` (no sudo), and by Andreas on Windows (⚠️ human dependency:
  a file named `a&calc.txt` opens in its editor and runs nothing).
* **Split roles:** none. **Points:** 3. **Model:** opus (security,
  and a platform API that cannot be run here).

## Acceptance criteria

- [ ] On Windows no path reaches `cmd.exe`: the opener calls
      `ShellExecuteW`; `opener_for` no longer names `cmd`.
- [ ] The job's result for the Windows opener is `exit` 0 for a
      return value above 32 and nonzero with the reason in `stderr`
      otherwise; tested as a pure function on every platform.
- [ ] Linux and macOS behave as before (the binary test of
      `crates/codeless/tests/open_with.rs` passes unchanged).
- [ ] `cargo check --target x86_64-pc-windows-gnu` passes, or the
      story says why the target could not be added.
- [ ] ⚠️ Andreas, on Windows: `user.open_with path=a&calc.txt` opens
      the file and starts no calculator.

## Execution notes

* **Crates:** codeless-platform (the call), codeless-core
  (`commands/open_with.rs`, the result).
* **Commands:** changes user.open_with's opener on Windows.
* **Depends on:** ext 2 open-with (merged).
* **Model:** opus.
