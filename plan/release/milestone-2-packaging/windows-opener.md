# The Windows opener runs what a file name says

As a reader on Windows
I want a file opened in its program and nothing else
so that a file name in a repository I cloned can never run a command.

## Refinement

* **Found 2026-11-04** by the review of ext 2 open-with. On Windows
  `user.open_with` hands a file with no `[open_with.<ext>]` rule to
  `cmd /c start "" <path>` (`pathlamp_platform::spawn::opener_for`).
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
* **Where.** `pathlamp-platform` alone (hard rule: the one crate that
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
  `pathlamp-platform` row in `docs/architecture.md` when the story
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

- [x] On Windows no path reaches `cmd.exe`: the opener calls
      `ShellExecuteW`; `opener_for` no longer names `cmd`.
- [x] The job's result for the Windows opener is `exit` 0 for a
      return value above 32 and nonzero with the reason in `stderr`
      otherwise; tested as a pure function on every platform.
- [x] Linux and macOS behave as before (the binary test of
      `crates/pathlamp/tests/open_with.rs` passes unchanged).
- [x] `cargo check --target x86_64-pc-windows-gnu` passes, or the
      story says why the target could not be added.
- [x] ⚠️ Andreas, on Windows: `user.open_with path=a&calc.txt` opens
      the file and starts no calculator.

## Execution notes

* **Crates:** pathlamp-platform (the call), pathlamp-core
  (`commands/open_with.rs`, the result).
* **Commands:** changes user.open_with's opener on Windows.
* **Depends on:** ext 2 open-with (merged).
* **Model:** opus.

## As built

* **Platform.** `pathlamp_platform::spawn::opener_for(Os::Windows)` is
  empty: Windows has no opener program, and `cmd` is named nowhere.
  `spawn::shell_open(path)` opens a file there: on Windows
  `ShellExecuteW(null, "open", path, null, null, SW_SHOWNORMAL)` with
  the path as NUL-terminated UTF-16 (a path holding a NUL is refused
  before the call), COM initialised on the calling thread first
  (`CoInitializeEx`, apartment-threaded, OLE1 DDE off; uninitialised
  after when it succeeded), as the function's documentation asks for
  shell extensions. Elsewhere it returns an error and is never reached.
  The `cfg(windows)` code is a private module of `spawn.rs`.
* **The result, a pure function.** `spawn::shell_execute_result(isize)`
  is `Ok(())` above 32, else `Err("<reason> (ShellExecuteW returned
  <n>)")`: 0 out of memory or resources, 2 file not found, 3 path not
  found, 5 access denied, 8 not enough memory, 11 not a valid program,
  26 sharing violation, 27 association incomplete or invalid, 28 DDE
  time-out ("did not answer in time"), 29 DDE failed, 30 DDE busy, 31
  "no program is associated with this file", 32 DLL not found; any
  other value up to 32 (also negative) "the shell could not open the
  file". Tested in `crates/pathlamp-platform/tests/spawn_opener.rs` on
  every platform.
* **Core.** The `Opener` slot holds a program (`install(words)`) or a
  shell's open (`install_shell(fn)`); the default is the platform's
  opener, or `shell_open` when that is empty. The shell's open is
  called on the job's worker (`Jobs::spawn`), so a slow shell never
  holds up the main loop, and the job finishes when it returns. Its
  result is built by the same `user_output` interpreter as an `async`
  program's with ignored output: `{"exit": 0, "stdout": "", "stderr":
  "", "truncated": false}`, or `exit` 1 with the reason in `stderr`.
  Unit tests in `commands/open_with.rs` replace the shell's open with a
  fake on every platform (a file named `a&calc.txt` reaches it as it
  is). The `user.open_with` contract is unchanged apart from the
  opener list in its description (`docs/commands.md` regenerated).
* **Dependency.** `windows-sys` 0.61 (the version crossterm already
  brings, so no second copy), Windows-only, in pathlamp-platform,
  features `Win32_System_Com`, `Win32_UI_Shell`,
  `Win32_UI_WindowsAndMessaging`; declared in the workspace's
  dependencies. `THIRD-PARTY.md` already listed `windows-sys 0.61.2`
  (MIT OR Apache-2.0) as a transitive dependency; its table does not
  mark direct ones, so it is unchanged.
* **Windows check.** `rustup target add x86_64-pc-windows-gnu` worked
  (no sudo). `cargo check --target x86_64-pc-windows-gnu -p
  pathlamp-platform -p pathlamp-core` and `cargo clippy --target
  x86_64-pc-windows-gnu -p pathlamp-platform --all-targets -- -D
  warnings` pass; so does `cargo check --target x86_64-pc-windows-gnu
  --workspace --no-default-features`. The whole workspace with default
  features does not build here: the tree-sitter grammars' build
  scripts need a C cross-compiler (`x86_64-w64-mingw32-gcc`), which
  this machine lacks.

**Verified by the orchestrator, 2026-11-14:** `cargo xtask ci` (with
an empty `XDG_CONFIG_HOME`, see tests-read-user-config), red 2 of 2,
contract rows changed (`docs/command-signatures.md`,
`docs/architecture.md`, `docs/configuration.md`). Merged with the last
criterion open: it waits for Andreas on Windows. Found on the way, not
this story's: `cargo clippy --target x86_64-pc-windows-gnu -p
pathlamp-core` fails on `drop(ignored)` in `commands/user.rs`
(`clippy::drop_non_drop`: `Interrupts` has no `Drop` on Windows); it
fails the same on `main` and is for term 5's Windows stories.

**Tried by Andreas, 2026-12-25,** on Windows 11 with a binary of 6461f1ba:
`pathlamp run --wait user.open_with 'path=a&calc.txt'` opened the file in a new tab of
Notepad, answered `exit` 0, and no calculator started.
