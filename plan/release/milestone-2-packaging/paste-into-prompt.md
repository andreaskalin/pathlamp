# Pasting into a prompt

As a reader typing into a prompt (`/`, `:`, the finders)
I want the terminal's paste (`ctrl+shift+v`, middle click) to land in
the prompt
so that I can search for or run what I copied.

## Refinement

* **Andreas, 2026-12-10**, in the demo of paste-scan-linear: in kitty,
  inside and outside zellij, a paste into the `/` prompt does nothing,
  not even a short text. "I want to be able to paste input."
* **Cause:** the viewer turns bracketed paste on and the decoder reads
  pastes (`codeless-term`'s `input/decode.rs`, made linear by
  paste-scan-linear), but the tui drops them:
  `crates/codeless-tui/src/input.rs` says "pastes are not used yet and
  are dropped".
* **The change, Claude's defaults (Andreas may change them):**
  * A paste while a prompt is open is `prompt.edit action=insert
    text=<the paste>` (an existing command), so it is the same as
    typing it and scriptable.
  * The text is sanitised first: control characters are removed
    (hard rule: nothing a paste holds reaches the terminal as an
    escape), and each line break (`\r\n`, `\n`, `\r`) becomes one
    space, since every prompt is one line.
  * At most 64 KiB is inserted; a longer paste is cut there, and the
    status line says so.
  * A paste with no prompt open is dropped, as today (a read-only
    viewer has nowhere to put it).
* Touches the main loop's input and sanitising: **split roles** (one
  agent writes the `red:` tests, a second implements without editing
  them).
* **Points:** 3. **Model:** opus.

## Acceptance criteria

- [ ] With the `/` prompt open, a bracketed paste of `hello world`
      (fed through the PTY harness, `codeless-ptytest`) puts
      `hello world` in the prompt; Enter searches for it (red before
      the change).
- [ ] A paste holding line breaks inserts them as spaces; one holding
      `ESC [ 2 J` or other control characters inserts none of them,
      and the screen is not cleared.
- [ ] A paste over 64 KiB inserts the first 64 KiB, cut at a character
      boundary, and the status line says it was cut.
- [ ] A paste with no prompt open changes nothing.
- [ ] The same in the `:` prompt and a finder (`g f`).

## Execution notes

* **Files:** `crates/codeless-tui/src/input.rs` (the paste event), the
  loop's prompt handling, `codeless-text`'s `sanitise`; tests in
  `crates/codeless-tui/tests/` and `crates/codeless/tests/` (PTY).
* **Depends on:** nothing.
