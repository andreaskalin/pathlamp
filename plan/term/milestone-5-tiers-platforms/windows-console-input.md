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

- [ ] The pure function: letters, å ä ö, a character of two halves (also split over
      reads), key-up records, repeat counts, Alt and the keypad, sequences, a resize
      between keys. A property test: any records give valid UTF-8 and never a panic.
- [ ] In a pseudo-console on the Windows runner: keys, an arrow, Escape, a bracketed
      paste and a resize arrive as on Linux; a document on standard input does not
      disturb them.
- [ ] Linux and macOS behave as before.

## Execution notes

* **Crates:** pathlamp-platform, pathlamp-term. **Split roles** (P100).
* **Red on Windows:** a test that runs only there is shown to fail by a run of the
  `windows` job on the red commit; `xtask red` on Linux covers the platform-free ones.
* **Points:** 5. **Model:** sonnet (writer), opus (implementer). After windows-console-modes.
