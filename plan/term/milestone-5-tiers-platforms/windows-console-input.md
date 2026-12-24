# Keys, pastes and resizes come from the Windows console

As a reader on Windows
I want every key I type to arrive, and the view to follow the window
so that the viewer can be used there.

## Refinement

* The largest risk of the Windows viewer. The console delivers records, not bytes:
  `ReadConsoleInputW` gives keys, resizes, focus and mouse. `open_input` returns a
  `File` and `wait_readable` waits for bytes; a wait on the console handle ends also
  for records that hold no key, and a read would then block.
* Direction: with virtual terminal input on, the records carry the characters of the
  sequences a terminal sends. A pure function turns records into bytes and resizes,
  platform-free, so it is tested on every system; only the reading is Windows'. The
  `Decoder` stays as it is, and a reply to a query is still no keystroke.
* UTF-16: a character outside the first plane comes as two records.
* A resize comes from the records, in place of `SIGWINCH`.
* `pause` and `resume` keep their promise: keys typed meanwhile reach the other program.

## Acceptance criteria

- [x] The pure function: letters, å ä ö, a character of two halves (also split over
      reads), key-up records, repeat counts, Alt and the keypad, sequences, a resize
      between keys. A property test: any records give valid UTF-8 and never a panic.
- [x] In a pseudo-console on the Windows runner: keys, an arrow, Escape, a bracketed
      paste and a resize arrive as on Linux; a document on standard input does not
      disturb them.
- [x] Linux and macOS behave as before.

## Execution notes

* **Crates:** pathlamp-platform, pathlamp-term. **Split roles** (P100).
* **Red on Windows:** a test that runs only there is shown to fail by a run of the
  `windows` job on the red commit; `xtask red` on Linux covers the platform-free ones.
* **Points:** 5. **Model:** sonnet (writer), opus (implementer). After windows-console-modes.

## Test writer's notes

* The pure function is `pathlamp_platform::console::Translator::feed`, a stub. Red on
  every system (`red:` commit): `crates/pathlamp-platform/tests/console.rs` (each
  rule, two properties) and `crates/pathlamp-term/tests/console.rs` (the bytes decode
  to the same keys as the terminal's own). How bytes are cut into pieces is free; a
  resize keeps its place among them.
* Red on Windows only (`red:` commit): `crates/pathlamp-term/tests/console_input.rs`,
  through `Reader` in the fixture's new `keys` step. The case without a document also
  runs on Linux and passes there, so the expectations are what Linux does. The case
  with a document on standard input is Windows only.
* The fixture takes raw mode with `tty::raw_mode` and turns bracketed paste on.
* `Reader::open` also asks `signals::listen` for `SIGWINCH`, which answers
  `Unsupported` on Windows: that has to go for the test to pass.
* Microsoft's KEY_EVENT_RECORD page contradicts none of the rules; it does not
  describe the character on the release of Alt, which crossterm relies on too.
* "Unit 0 gives nothing" may lose Ctrl+Space, a NUL byte on Linux. Not tried: what
  record the console makes of it with virtual terminal input on. No test pins a
  unit 0 record of virtual key 0.
* Not tested: `pause` and `resume`, `quiesce` and `discard` on Windows, mouse reports,
  replies to queries, what a resize between the two halves of a character does,
  a paste larger than one read of records.
* Never run on Windows. Unsure: whether the runner's console host passes `ESC [ 200 ~`
  through to the program (the current source of Windows Terminal does with virtual
  terminal input on; the runner's inbox host may be older), whether a lone `ESC` from
  the pseudo-console's terminal arrives at once, and whether a resize of the
  pseudo-console gives a window size record.

## Implementer's notes

* The one shape is `tty::InputDevice`: `wait` (at most a time, takes nothing) and `read`
  (bytes and resizes in order, perhaps none; the end is an error). Two calls rather than
  one, so that the reader still looks for a pause between them, as before.
* `wait_readable` is now for a Unix only; the tests of `foreground.rs` use it.
* `spawn::Input::Terminal` opens the device as a file, so on Windows a program can be
  given `CONIN$`. Not tried there.
* `Reader::open` starts no resize thread where `SIGWINCH` is `Unsupported`.
* Own tests, Windows only: `crates/pathlamp-platform/tests/console_records.rs` (waiting
  takes nothing from another reader; discarded keys are never read), with a line in the
  `windows` job. Never run.
* From microsoft/terminal's sources (main, not the runner's version): with virtual
  terminal input on, characters come as key-down records of virtual key 0, one per
  UTF-16 unit; repeats are only merged outside surrogates.
* A NUL (Ctrl+Space) comes there as a key-down with unit 0, which the rules drop: the
  key is lost on Windows. `Key` would need the control state to tell it apart.
* A read can block, holding the pause's lock, if another program takes the records
  between the count and the read. Only one that reads the console at the same time can.

## On GitHub's Windows (2026-12-24)

* Red in run 51660613076 (on the tests alone: "terminal control is not supported on
  Windows yet"), green in run 51661590405, both stories, the first time it ran: a letter,
  å, a character of two halves, an arrow, a lone Escape, a bracketed paste, a resize,
  also beside a document on standard input; the size; both modes back after a drop and
  a panic. A temporary branch, `ci-windows-console`, runs these tests only, in about a
  minute.
* Merged together with windows-viewer: with this alone `pathlamp FILE` would open a
  half-working viewer there.

**Verified (orchestrator, 2026-12-24):** every red commit fails: seven by `xtask red` on
Linux, the ones that only Windows can show in runs 51660613076, 51663552025, 51665767658,
51665771375, 51665776057 and 51673421755. All tests of the console, the capabilities and
the viewer pass on GitHub's Windows (run 51665763716). Full `xtask ci` passed on Linux
(950 groups of tests). On an Intel Mac the tests of pathlamp-platform, pathlamp-term and
pathlamp-ptytest and the binary's terminal tests passed, 634 (run 51673401290). The
orchestrator read the diffs; no other review. One writer and one implementer had two
stories at a time, in one branch, since they had to be merged together.
