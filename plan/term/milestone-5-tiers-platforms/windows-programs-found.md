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

- [ ] The candidate names are a pure function of the name, `PATHEXT` and the system.
- [ ] On the Windows runner: `notepad` and `git` are found; a program in the working
      directory is not; a `.cmd` editor gets a file name with `&`, `%` and spaces whole,
      or a clear error, and runs nothing else.
- [ ] On the Windows runner: `user.open_editor` with neither `VISUAL` nor `EDITOR` set
      starts Notepad, or a stand-in found by name.
- [ ] `git.blame` answers in a repository on the Windows runner.

## Execution notes

* **Crates:** pathlamp-platform, pathlamp-core. **Split roles** (P100).
* **Points:** 3. **Model:** opus. Before 0.2.0.
