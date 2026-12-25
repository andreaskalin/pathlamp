# Programs are found by name on Windows

As a reader on Windows
I want `notepad`, `nvim` and `git` to be found as in my shell
so that the editor and git work with no configuration.

## Refinement

* **Found 2026-12-25** by the review of the Windows viewer's merge (31f5db72), by reading.
* `which::find_in_dirs` (pathlamp-platform) looks for a file named exactly as the program,
  so `git` never finds `git.exe`. With no `VISUAL` or `EDITOR`, `user.open_editor` fails
  with `editor.none` on every Windows machine; the git commands are off; the example
  `[open_with.js] run = "notepad"` in `docs/configuration.md` fails, which is what is left
  of windows-open-executables. Known for git since git 1's and git 2's notes.
* The viewer's test gives the editor as an absolute path, so it did not see it.
* On Windows a bare name is tried with `PATHEXT`'s extensions in each directory, before
  the file without one (VS Code has a shell script `code` beside `code.cmd`). Still never
  through the working directory. A `.cmd` or `.bat` gets its arguments through
  `std::process::Command`, which quotes or refuses them: a file name from a repository
  must not become a command; test it with `&`, `%` and quotes.

## Acceptance criteria

- [x] The candidate names are a pure function of the name, `PATHEXT` and the system.
- [x] On the Windows runner: `notepad` and `git` are found; a program in the working
      directory is not; a `.cmd` editor gets a file name with `&`, `%` and spaces whole,
      or a clear error, and runs nothing else.
- [x] On the Windows runner: `user.open_editor` with neither `VISUAL` nor `EDITOR` set
      starts Notepad, or a stand-in found by name.
- [x] `git.blame` answers in a repository on the Windows runner.

## Execution notes

* **Crates:** pathlamp-platform, pathlamp-core. **Split roles** (P100).
* **Points:** 3. **Model:** opus. Before 0.2.0.

## As built (2026-12-25)

* `which::program_names_on` (public as `spawn::program_names_on`) gives the names;
  `spawn::resolve` and `clipboard::find_on_path` both use it. `PATHEXT` is read in
  `which::pathext`, also for `runs_as_program`.
* Unlike the refinement says, a file without an extension is not tried last but never:
  Windows cannot start it. Of `PATHEXT` only `.com`, `.exe`, `.bat` and `.cmd` count, and
  all four when it lists none of them.
* A candidate that is not absolute is passed over: a directory joined with `c:tool` is the
  working directory's file on that drive.
* The arguments of a `.cmd` go through `std::process::Command`, with nothing of our own.
* `codegraph` stays unused on Windows, as code milestone 3 decided (its question 15, in
  `plan/code/milestone-3-external-indexes/notes.md`), now by a check of its own, since its
  `codegraph.cmd` would be found: npm's script starts `node` by name, and `cmd` looks in the
  working directory first. An editor or user command that is such a script has the same
  weakness, by the reader's own choice of program.
* The Windows CI job runs `programs_found` and `windows_programs`. No command's description
  changed.

**On Windows (orchestrator, 2026-12-25):** on the red commits neither `git` nor `notepad` was
found and `git.blame` failed (run 51744988950); with the implementation every test passes
(run 51746240227), `git.blame` too: Git for Windows takes `-C` with the extended form of a path.

**Verified (orchestrator, 2026-12-25):** `xtask red` passed; full `xtask ci` passed on 3def2bd6,
where the day's stories were merged together.
