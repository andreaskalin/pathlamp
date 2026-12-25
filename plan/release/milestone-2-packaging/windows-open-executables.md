# The Windows opener runs what a file's type says

As a reader on Windows
I want `user.open_with` to refuse a file that Windows would run
so that opening `build.js` from a repository I cloned never runs it.

## Refinement

* **Found 2026-11-14** in windows-opener's review. The shell's `open`
  (`ShellExecuteW`, P83) closes the name injection, but Windows' `open`
  verb *runs* a file whose type is a program or a script: `.exe`,
  `.com`, `.bat`, `.cmd`, `.ps1` (by policy), `.js`, `.jse`, `.vbs`,
  `.vbe`, `.wsf`, `.wsh` (Windows Script Host, with the reader's
  rights), `.hta`, `.msi`, `.msc`, `.cpl`, `.scr`, `.lnk`, `.url`,
  `.scf`, `.pif`, `.reg`, `.application`, `.appref-ms`. A developer
  reading a repository expects `.js` to open in an editor.
* **Decided by Andreas, 2026-11-14 (P85): refuse unless a rule names
  the type.** With no `[open_with.<ext>]` rule for the extension, a
  file is refused when its extension (case-insensitive) is in
  `PATHEXT` or in the fixed list above; a rule for the extension opens
  it as the rule says. A file with no extension is opened as now.
* **Where.** The list and the check are `pathlamp-platform`'s (only it
  knows the OS); `PATHEXT` is read there. The decision is a pure
  function of (extension, `PATHEXT` value, OS), tested on every
  platform. On Linux and macOS nothing changes.
* **The result.** Not a job: the command fails before starting
  anything, with an error the status line shows, e.g. 1003
  `open_with.executable` "`.js` files run as programs on Windows; add
  an `[open_with.js]` rule to open them in a program of your choice".
  The error code and kind are a contract change the orchestrator makes
  (`docs/command-signatures.md`, `user.open_with` row;
  `docs/configuration.md`, the opener section).
* **Split roles:** none. **Points:** 2. **Model:** opus (security).

## Acceptance criteria

- [x] On Windows, with no rule, a file whose extension is in `PATHEXT`
      or the fixed list is refused with the error above; nothing is
      opened (command test, the shell's open replaced by a fake that
      fails the test if called).
- [x] A rule for the extension opens it as the rule says.
- [x] The check is a pure function tested for every listed type, case
      variants, a `PATHEXT` with extra and missing entries, no
      extension, and Linux/macOS (never refused).
- [x] `cargo check --target x86_64-pc-windows-gnu` for the changed
      crates passes.
- [x] ⚠️ Andreas, on Windows: `user.open_with path=build.js` is refused;
      with an `[open_with.js]` rule naming his editor, it opens there.

## Execution notes

* **Crates:** pathlamp-platform (`spawn.rs`), pathlamp-core
  (`commands/open_with.rs`).
* **Depends on:** windows-opener (merged).
* **Model:** opus.

## As built

* **Platform.** `pathlamp_platform::spawn::runs_as_program_on(os,
  name, pathext)` is the pure check: on Windows only, the file name's
  last extension as Windows sees the name (trailing dots and spaces
  dropped, a `:stream` suffix ignored, so `build.js.` and
  `build.js::$DATA` are `.js`; `.js` alone is `.js`), compared without
  regard to case with `PATHEXT`'s entries (trimmed, dot optional, empty
  ones ignored) and the fixed list `spawn::RUN_BY_OPEN`. It returns the
  extension, lower case, or `None`; a name with no extension is `None`.
  `spawn::runs_as_program(path)` applies it on this platform with this
  process's `PATHEXT`. No `cfg` was needed: the OS is a parameter.
* **The fixed list** is the story's, plus four more the shell's `open`
  also runs: `.ws` (Windows Script Host), `.msp` (Windows Installer
  patch), `.jar` (where Java is installed), `.settingcontent-ms` (a
  known code-running shortcut type). A rule opens any of them.
* **Core.** The `Opener` slot also holds the check (default
  `runs_as_program`); `Opener::install_runs_as_program(fn)` replaces
  it, so command tests decide as Windows does on any platform. With no
  rule for the extension (looked up as before), a file the check
  names fails with 1003 `open_with.executable`, the message "`.js`
  files run as programs on Windows; add an `[open_with.js]` rule to
  open them in a program of your choice", and `path` in the error's
  data; no job is started. The check applies whatever the opener is.
* **Tests.** The pure check in
  `crates/pathlamp-platform/tests/spawn_opener.rs`; the command in
  `crates/pathlamp-core/tests/open_with.rs` (refused with the shell's
  open a recording fake that must stay uncalled; a `[open_with.js]`
  rule runs; `Makefile` and `.md` open; off Windows `build.js` opens).
* **Description.** `user.open_with`'s description names the refusal
  and the error; `docs/commands.md` regenerated.
* **Windows check.** `cargo check --target x86_64-pc-windows-gnu -p
  pathlamp-platform -p pathlamp-core` passes.

**Tried by Andreas, 2026-12-25,** on Windows 11 with a binary of 6461f1ba:
`user.open_with path=build.js` was refused with 1003 `open_with.executable`, and the script
did not run. Left of the criterion: the same with an `[open_with.js]` rule.
That too was tried the same evening (108d807a): Notepad opened the file.
