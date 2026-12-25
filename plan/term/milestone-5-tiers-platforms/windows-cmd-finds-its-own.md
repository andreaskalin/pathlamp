# A script pathlamp starts on Windows runs nothing from the project

As a reader on Windows
I want an editor or a command that is a `.cmd` to find its programs on `PATH` only
so that a repository I cloned cannot give it a `node.exe` of its own.

## Refinement

* **Found 2026-12-25** by the implementer of windows-programs-found, by reading; not tried.
* pathlamp finds a program through `PATH` only, but `cmd` looks in the working directory
  first when a `.cmd` calls another program by its bare name (npm's scripts call `node`).
  pathlamp may be started in a repository, and its children get that directory.
* Windows has a variable for it, `NoDefaultCurrentDirectoryInExePath`: set it in the
  environment of every program pathlamp starts (`spawn::apply_env` and the other ways to
  start one), unless the reader has it already. See on the runner that `cmd` honours it for
  a call inside a script.
* When it holds, codegraph may be used on Windows (question 15 of code 3's notes): that
  stays a decision for Andreas.

## Acceptance criteria

- [ ] On the Windows runner: a `.cmd` on `PATH` that calls `tool`, started by pathlamp with a
      `tool.cmd` in the working directory and another on `PATH`, runs the one on `PATH`; the
      control, without the variable, runs the other.
- [ ] The same for each way pathlamp starts a program: `async`, `filter`, `foreground`, the
      editor, git.

## Execution notes

* **Crates:** pathlamp-platform. **Split roles** (P100).
* **Points:** 2. **Model:** opus (security). Before 0.2.0.
