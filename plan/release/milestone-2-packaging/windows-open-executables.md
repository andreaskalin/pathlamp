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
* **Where.** The list and the check are `codeless-platform`'s (only it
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

- [ ] On Windows, with no rule, a file whose extension is in `PATHEXT`
      or the fixed list is refused with the error above; nothing is
      opened (command test, the shell's open replaced by a fake that
      fails the test if called).
- [ ] A rule for the extension opens it as the rule says.
- [ ] The check is a pure function tested for every listed type, case
      variants, a `PATHEXT` with extra and missing entries, no
      extension, and Linux/macOS (never refused).
- [ ] `cargo check --target x86_64-pc-windows-gnu` for the changed
      crates passes.
- [ ] ⚠️ Andreas, on Windows: `user.open_with path=build.js` is refused;
      with an `[open_with.js]` rule naming his editor, it opens there.

## Execution notes

* **Crates:** codeless-platform (`spawn.rs`), codeless-core
  (`commands/open_with.rs`).
* **Depends on:** windows-opener (merged).
* **Model:** opus.
