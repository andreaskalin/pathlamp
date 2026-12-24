# The Windows console gives its size and goes raw and back

As a reader on Windows
I want the terminal taken over and given back whole
so that my shell works as before when pathlamp ends.

## Refinement

* `crates/pathlamp-platform/src/tty.rs`: the Windows `size`, `raw_mode` and
  `discard_input` answer `Unsupported` today. They become calls of the console
  functions of `windows-sys` (there already, for the named pipe).
* Raw mode: input without line, echo and processed input, with window events; output
  with virtual terminal processing. Both old modes come back when the guard is dropped.
* The console handles are opened by name (`CONIN$`, `CONOUT$`), since standard input
  may be a pipe with the document.
* A console that cannot process virtual terminal sequences keeps the refusal of today.

## Acceptance criteria

- [ ] In a pseudo-console on the Windows runner: the size is the one it was made with;
      after raw mode is dropped, also by a panic, both modes are as before.
- [ ] Without a console every function says so with an error and changes nothing.
- [ ] Linux and macOS behave as before.

## Execution notes

* **Crates:** pathlamp-platform. **Split roles** (P100).
* **Red on Windows:** a test that runs only there is shown to fail by a run of the
  `windows` job on the red commit; `xtask red` on Linux covers the platform-free ones.
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).
