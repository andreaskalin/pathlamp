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

- [x] With the `/` prompt open, a bracketed paste of `hello world`
      (fed through the PTY harness, `codeless-ptytest`) puts
      `hello world` in the prompt; Enter searches for it (red before
      the change).
- [x] A paste holding line breaks inserts them as spaces; one holding
      `ESC [ 2 J` or other control characters inserts none of them,
      and the screen is not cleared.
- [x] A paste over 64 KiB inserts the first 64 KiB, cut at a character
      boundary, and the status line says it was cut.
- [x] A paste with no prompt open changes nothing.
- [x] The same in the `:` prompt and a finder (`g f`).

## Execution notes

* **Files:** `crates/codeless-tui/src/input.rs` (the paste event), the
  loop's prompt handling, `codeless-text`'s `sanitise`; tests in
  `crates/codeless-tui/tests/` and `crates/codeless/tests/` (PTY).
* **Depends on:** nothing.

## As built

* `codeless_text::paste_line` (`sanitise.rs`): each line break
  (`\r\n`, `\n`, lone `\r`) becomes one space; every other character
  `is_unsafe` holds is removed; the cleaned text is cut at the last
  character that fits in `PASTE_LIMIT` (64 KiB), `cut` saying so. Two
  defaults of the orchestrator's, for Andreas to confirm: **tab is
  removed** (not turned into a space), and **bidi embedding, override
  and isolate characters and tag characters are removed** (as every
  other `is_unsafe` character).
* The loop: `runtime::Event::Paste(String)` carries a paste as the
  terminal sent it, and `FrontEnd::paste` takes it, as a mouse gesture
  is taken (`None` when it ran nothing, so nothing is presented; the
  default drops it). `codeless-tui`'s `input::event` turns crossterm's
  `Event::Paste` into it.
* The tui front end (`prompt::paste`): with a prompt open it dispatches
  `prompt.edit action=insert text=<paste_line text>` and sets the
  status message to "paste cut to 64 KiB" when cut (else clears it, as
  a key does); with no prompt open it runs nothing. No new command.
  The cut message is made from `PASTE_LIMIT`.
* A paste ends a half-typed key sequence (`g`, a paste, `g` is not
  `g g`), prompt open or not: `Session::reset_keys`, and the loop drops
  the key timeout. Test: `crates/codeless-tui/tests/paste_breaks_key_sequence.rs`.
* `prompt.edit action=insert` was quadratic (one `tui-input` insert
  per character, each a pass over the line): 64 KiB of `é` took
  8.4 s in a debug build. It now builds the line once and sets the
  cursor after the text: 19 ms. Bounded by
  `crates/codeless-tui/tests/prompt_insert_budget.rs` (1.5 s).
* Tests: `crates/codeless-text/tests/paste_line.rs`,
  `crates/codeless-core/tests/runtime_paste.rs`,
  `crates/codeless-tui/tests/paste_into_prompt.rs` (all criteria on
  the virtual client, `/`, `:` and `g f`),
  `crates/codeless/tests/paste_into_prompt.rs` (PTY: bracketed paste
  into `/`, Enter searches; `ESC [ 2 J` reaches neither prompt nor
  screen); `crates/codeless-tui/tests/input.rs` now expects a paste to
  become a loop event (it asserted that pastes were dropped).
* Docs: `docs/configuration.md`, after the finders, including that
  this needs bracketed paste (without it a paste arrives as keys).
