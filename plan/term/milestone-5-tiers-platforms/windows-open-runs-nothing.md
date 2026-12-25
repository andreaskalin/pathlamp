# Opening a file on Windows never runs the program beside it

As a reader on Windows
I want `user.open_with` to open only what I named
so that a repository I cloned cannot run a program that way.

## Refinement

* **Found 2026-12-25** by the review of the Windows viewer's merge (31f5db72), by reading;
  our side is confirmed, Windows' is not tried.
* Windows' shell completes a name without an extension. With `docs` and `docs.exe` side by
  side, opening the folder `docs` can run `docs.exe` (Raymond Chen, 2004-11-18; Mozilla
  bug 211894). For a plain file (`LICENSE` beside `LICENSE.exe`) the only source is Wine's
  `SHELL_FindExecutable`: try it on the runner. `spawn::runs_as_program_on` passes every
  name without an extension, and folders.
* Direction: refuse when a file of the same name with an extension that runs lies beside
  it, with P85's error in words that name that file; a trailing `\` for a folder. The look
  in the directory is I/O; the decision on the names found is a pure function.
* **More types in `RUN_BY_OPEN`** (P85's "script and shortcut types"): `.py`, `.pyw`,
  `.pyz`, `.pyc` (the Python launcher), `.sh` (Git for Windows), `.rb`, `.pl`, `.chm`,
  `.appinstaller`, `.msix`, `.diagcab`. A rule `[open_with.py]` opens them. The test in
  `tests/spawn_opener.rs` that has `script.py` opened changes with it. Taken by the
  orchestrator under P85, reported to Andreas.

## Acceptance criteria

- [ ] The pure function: a name with no extension, also with trailing dots, and a folder,
      each beside every kind of type that runs; siblings that do not run change nothing;
      other systems never refuse.
- [ ] On the Windows runner: `a` and a folder `b` beside an `a.cmd` and a `b.cmd` that
      write a marker file; opening them leaves no marker.
- [ ] The new types are refused with no rule and open with one; `docs/configuration.md`
      is true.

## Execution notes

* **Crates:** pathlamp-platform, pathlamp-core. **Split roles** (P100).
* **Points:** 3. **Model:** opus (security). Before 0.2.0.
