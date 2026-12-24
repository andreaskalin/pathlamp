# `pathlamp FILE` opens the viewer on Windows

As a reader on Windows
I want `pathlamp FILE` to open the viewer
so that I do not need WSL to read.

## Refinement

* `viewer::run` starts when the parts below it no longer say `Unsupported`. To go
  through: `lifecycle::guard` without signals, Ctrl-C as a key, the window closed while
  reading (the control pipe and the search history), `suspend` (1004 with its message),
  the handover to an editor and back, paths with drive letters and backslashes.
* ⚠️ **Checkpoint for Andreas,** as soon as open, scroll, resize and quit work, before
  the rest is built: he tries it in Windows Terminal. If it goes badly, 0.2.0 is
  published without the Windows viewer and these stories move to the next release.
* Before the viewer is published on Windows, his checks of windows-opener and
  windows-open-executables (release 2) are made: a viewer makes opening files easy.

## Acceptance criteria

- [ ] A test in a pseudo-console in the `windows` job of CI: open a file, scroll,
      search, resize, quit; the screen is right and the shell's modes are back.
- [ ] An editor opened from the viewer gets every key, and the viewer is drawn again.
- [ ] Ctrl-Z says that there is no suspend; Ctrl-C does as on Linux.
- [ ] No condition on the platform outside pathlamp-platform.
- [ ] ⚠️ The checkpoint: tried by Andreas on Windows 11.

## Execution notes

* **Crates:** pathlamp-platform, pathlamp-term, pathlamp, pathlamp-ptytest. **Split roles** (P100).
* **Red on Windows:** a test that runs only there is shown to fail by a run of the
  `windows` job on the red commit; `xtask red` on Linux covers the platform-free ones.
* **Points:** 5. **Model:** sonnet (writer), opus (implementer). After windows-console-input and windows-caps.
