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

- [x] On the Windows runner: a `.cmd` on `PATH` that calls `tool`, started by pathlamp with a
      `tool.cmd` in the working directory and another on `PATH`, runs the one on `PATH`; the
      control, without the variable, runs the other.
- [x] The same for each way pathlamp starts a program: `async`, `filter`, `foreground`, the
      editor, git.

## Execution notes

* **Crates:** pathlamp-platform. **Split roles** (P100).
* **Points:** 2. **Model:** opus (security). Before 0.2.0.

## As built (2026-12-25)

* `spawn::added_env_on` decides, as a pure function; `spawn::apply_env` applies it, and
  every program the product starts goes through that: `start`, `run` and
  `clipboard::spawn`. The variable is set to `1`.
* It is left alone when the reader has it, also when empty, or when the call names it.
* No value turns it off: `cmd` asks `NeedCurrentDirectoryForExePath`, which by Microsoft's
  documentation checks that the variable exists and not its value. A reader who wants the
  working directory searched removes it in the script or at the prompt; pathlamp has no
  setting for it. `docs/configuration.md`, "Programs on Windows", says so.
* A file opened through Windows' own `open` (`spawn::shell_open`) does not get the variable.
  Accepted by the orchestrator: that program is the reader's association, not a script
  pathlamp starts.
* The Windows CI job runs `cmd_finds_its_own`.

**On Windows (orchestrator, 2026-12-25):** on the red commits the script ran the working
directory's tool with every form of the call and every way to start it (run 51747980607);
with the variable it runs the one on `PATH` (run 51748164966).

**Verified (orchestrator, 2026-12-25):** `xtask red` passed; full `xtask ci` passed on 3def2bd6,
where the day's stories were merged together.
