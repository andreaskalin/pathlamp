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

- [x] A test in a pseudo-console in the `windows` job of CI: open a file, scroll,
      search, resize, quit; the screen is right and the shell's modes are back.
- [x] An editor opened from the viewer gets every key, and the viewer is drawn again.
- [x] Ctrl-Z says that there is no suspend; Ctrl-C does as on Linux.
- [x] No condition on the platform outside pathlamp-platform.
- [x] ⚠️ The checkpoint: tried by Andreas on Windows 11.

## Execution notes

* **Crates:** pathlamp-platform, pathlamp-term, pathlamp, pathlamp-ptytest. **Split roles** (P100).
* **Red on Windows:** a test that runs only there is shown to fail by a run of the
  `windows` job on the red commit; `xtask red` on Linux covers the platform-free ones.
* **Points:** 5. **Model:** sonnet (writer), opus (implementer). After windows-console-input and windows-caps.

## Test writer's notes

* All Windows only: `crates/pathlamp/tests/windows_viewer.rs`, over
  `tests/pseudo_console/mod.rs`. Two `red:` commits: open, scroll, resize, quit; then
  the rest.
* The harness starts the test executable as a shell (`child_shell`): no `TERM`,
  `COLORTERM` or `LANG`, line input and no virtual terminal processing; it runs the
  built `pathlamp`, then writes the status and the modes. "As before" is the modes
  exactly equal, the shell's line back on the screen and the document gone.
* New in the harness: `Options::bare`, `Options::env`, `Harness::close_console`.
  New dev-dependency of pathlamp on Windows: `windows-sys`.
* The expectations for keys were tried on Linux with a temporary copy of the tests
  in a PTY (with `TERM` set), and passed; on Linux Ctrl-Z had the message for no shell.
* `j` once changes nothing visible at the start: the heading held at the top covers
  it. The tests type it five times.
* To watch: crossterm on Windows switches virtual terminal processing on for good the
  first time it asks whether ANSI works; a command of it before `tty::raw_mode` reads
  the old modes would leave it on, which the modes check catches.
* Unix: no guard added for `cat x | pathlamp`; `pager_flags.rs` already runs the viewer
  with a FIFO on standard input and quits it with `q`.
* Not tested: a relative path with backslashes, the search history when the window is
  closed, the mouse, mouse reports, the title.
* Never run on Windows. Unsure: what the runner's console host does with the
  alternate screen (the shell's screen coming back), whether the colour that marks a
  match comes through it, `PgDn` as a sequence, and how it ends a program whose
  pseudo-console is closed.

## Implementer's notes

* First part (open, scroll, resize, quit): `lifecycle` holds a `tty::RawMode`. The old
  one is given back before a new one is taken, raw mode is taken before the first
  crossterm command, and it is given back last, with its error reported as before.
* On a Unix `tty::raw_mode` now does what crossterm did: standard input's terminal, else
  `/dev/tty` (`crates/pathlamp-term/tests/raw_mode_beside_a_document.rs`).
* `lifecycle::hold` (a debug hook) still reads keys through crossterm.
* On GitHub's Windows: run 51663552025 on the tests alone (red), run 51664409568 with the
  first part (green but for the editor test, whose helper took the editor's own
  `test result:` for the shell's end; mended in 051c28e5).
* Second part. Windows Terminal has no title stack, so `lifecycle` reads the console's
  title when it takes over and puts it back on leaving
  (`crates/pathlamp-term/tests/console_title.rs`, Windows only). An empty title is not
  put back; one over 4095 UTF-16 units is cut.
* The refusal of the viewer says that the console does not process escape sequences, its
  one cause left. `xtask smoke` never named it.
* Open: Ctrl-Break is a signal also in raw mode, and ends the viewer at once with the
  console's modes and the alternate screen left as they are. Nothing handles it.

**Verified (orchestrator, 2026-12-24):** every red commit fails: seven by `xtask red` on
Linux, the ones that only Windows can show in runs 51660613076, 51663552025, 51665767658,
51665771375, 51665776057 and 51673421755. All tests of the console, the capabilities and
the viewer pass on GitHub's Windows (run 51665763716). Full `xtask ci` passed on Linux
(950 groups of tests). On an Intel Mac the tests of pathlamp-platform, pathlamp-term and
pathlamp-ptytest and the binary's terminal tests passed, 634 (run 51673401290). The
orchestrator read the diffs; no other review. One writer and one implementer had two
stories at a time, in one branch, since they had to be merged together.

Merged with the checkpoint open: Andreas has the install command for the branch
`windows-viewer` (d75caa5a). If his try goes badly, the viewer is refused on Windows again
for 0.2.0. Ctrl-Break is windows-ctrl-break, the paths are windows-plain-paths.

**The checkpoint, 2026-12-25:** Andreas tried a binary of `main` (6461f1ba, built on GitHub's
Windows, run 51733637732, static C runtime) on his Windows 11 laptop: scrolling with keys
and the wheel, a resize, a search for a word with å, ä or ö and `n`, a click, and `q` with
the prompt as before. All five were right. The Windows viewer goes into 0.2.0.
