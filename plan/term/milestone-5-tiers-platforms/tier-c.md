# Old terminals

As a reader
I want codeless to still work, in a reduced but honest way, on an old
terminal or the Linux console
so that I can read a file on a machine where nothing better than
`TERM=linux` or `TERM=vt100` is available.

## Refinement

* Tier C covers the Linux console (`TERM=linux`) and the vt100/vt220
  class: 16 colours or mono, ASCII or basic glyphs (from `glyph-sets`),
  keyboard only, no clipboard, no hyperlinks, alternate screen
  optional. All of this already falls out of `Caps` correctly filled
  by `env-caps`/`colour-detection`/`glyph-sets` and consumed by
  `degrade`; this story is mainly about proving the combination is
  correct end to end, and closing any gap those stories left.
* The Linux console maps 256 and 24-bit colour to 16 basic colours (8
  for background) and simulates italic, underline and dim with colour
  rather than true attributes (`[V]` `console_codes(4)`); `degrade`'s
  mono/16-colour cascade already produces compatible output, so this
  story asserts that behaviour against `TERM=linux` specifically
  rather than re-implementing it.
* vt100/vt220 hardware behaviour is not verified in the research
  (`[U]`): no colour, mouse or alternate screen; unknown private modes
  should be ignored rather than causing visible corruption; UTF-8 box
  drawing is unusable, so ASCII glyphs are required, not just
  preferred. Because real hardware cannot be tested, correctness here
  is defined as "the harness, under `TERM=vt100`, sends no colour
  sequences, no mouse mode requests and no OSC sequences" — a
  byte-level contract, not a claim about how real vt100 hardware would
  render it.
* Mouse is not requested at all under tier C: `mouse-modes` must
  observe `caps.mouse` being false for `TERM=linux`/`vt100` and skip
  sending the SGR mode sequences, rather than sending them and hoping
  they are ignored.
* Out of scope: any new terminal capability specific to tier C; this
  story is verification and gap-closing across capabilities already
  built, not new functionality.

## Adjusted (2026-10-18, against the code)

* **What exists and is reused.**
  * The capabilities: `codeless_term::detect` (`crates/codeless-term/src/caps.rs`,
    `Rules::for_term`, `color_from_env`, `is_vt`). `TERM=vt100`,
    `vt220` and `dumb` give colour `none`; `linux` and `ansi` give
    `16`; the console class (`linux`, `ansi`, `vt<digit>*`) gives no
    mouse, no alternate screen, no bracketed paste, glyphs `ascii`
    whatever the locale, and leaves italic, strikethrough, underline,
    OSC 52 and OSC 8 to the defaults (`false`, `none`). Tested in
    `crates/codeless-term/tests/caps.rs` and `crates/codeless/tests/caps.rs`.
  * No query on these terminals: `query::asks` (`query.rs`) is false
    for `linux`, `ansi`, `dumb` and `vt*`, so the viewer calls
    `query::skip` and no DA1, DECRQM or OSC 11 goes out, with or
    without `--no-query`.
  * The cascade: `degrade` (`degrade.rs`) drops the foreground at
    `none` and maps `Rgb` and `Indexed` to the nearest of the 16 named
    colours at `16`; italic is dropped where `caps.italic` is false,
    strikethrough becomes `~...~`. `frame::Frame::put_run` degrades
    every run to the client's `Caps` (`Client::terminal(caps)` in
    `crates/codeless-tui/src/client.rs`), so the vt100 viewer writes
    no colour SGR today.
  * The mouse: `viewer::run` calls `mouse::allow(caps.mouse && ...)`,
    so under the console class no mouse mode is ever written
    (`mouse::transition` is only called with `state.mouse` false).
  * Glyphs: `caps.glyphs` is `ascii` for the console class and
    `viewer::run` lays out with `render::layout_glyphs(caps.glyphs)`.
  * Hyperlinks: `hyperlink::enclose` writes no byte of an OSC 8 when
    `caps.osc8` is false; `render_file_styled` and `Client` both go
    through it.
* **What the story got wrong or left open.**
  * **The alternate screen and bracketed paste are written whatever
    `Caps` says.** `lifecycle::take_over` (`lifecycle.rs`) always
    writes `EnterAlternateScreen`, `Hide` and `EnableBracketedPaste`,
    and `restore` their reverse; `caps.alternate_screen` and
    `caps.bracketed_paste` have no consumer. The research says a vt100
    ignores unknown private modes, but tier C's contract here is the
    bytes: the story makes `lifecycle` honour both fields, decided
    before `enter` as `mouse::allow` decides the mouse
    (`lifecycle::configure(alternate_screen, bracketed_paste)` or the
    like, read by `take_over` and `restore`; suspend and resume go
    through the same two routines and need nothing more). Without the
    alternate screen, `leave` leaves what is drawn and puts the cursor
    on the last row, as `less -X` does (question 5). `TERM` unset also
    gets neither, since `Rules::for_term(None)` assumes nothing; the
    research says that is right. Release 1's pager-mode (`-X`, the
    option `term.alternate_screen`, today "not yet in effect") later
    sets the same switch from the option; this story does not read
    the option.
  * **Named colours are `38;5;n` on the screen.** `frame.rs::set_style`
    goes through crossterm's `SetForegroundColor`, which writes every
    one of the 16 named colours as `38;5;N`; `sgr.rs::foreground`
    writes `30`–`37` / `90`–`97` for `codeless render`. The Linux
    console takes `38;5;N` (and maps it to 16), a 16-colour terminal
    of the `ansi` class may not; the journal (`plan/journal.md`) noted it for this
    milestone. The story makes `sgr.rs`'s parameter builder
    `pub(crate)` and has `frame.rs` write one `ESC [ params m` per run
    through it, so the TUI and the renderer write the same SGR and
    `Indexed` only appears at depth 256 (question 6). The harness's
    `vt100` model shows `Idx(1)` for both forms, so the criterion must
    be on the raw bytes: `38;5;` absent under `TERM=linux`.
  * **`clip.copy` sends OSC 52 whatever `Caps` says.**
    `clip_commands.rs::copy` goes to `codeless_term::clipboard::copy`
    for `osc52` and `osc52+native`, and `auto` resolves to `osc52` on a
    Unix with no display, a serial console included. `caps.osc52` is
    false both for a terminal known to lack it and for one nobody has
    vouched for (xterm, tmux, where OSC 52 works with configuration),
    so gating on the value alone would break the tmux chain. The story
    makes the console class and `dumb` say *no* from the environment
    (`Rules` gives `osc52: Some(false)` and `osc8: Some(false)`, source
    `env`) and `clip.copy` refuses the OSC 52 leg with 1004
    `clip.osc52_unsupported` when `caps.osc52` is false **with source
    `env`**, through `term_commands::caps()` (question 7). False by
    default keeps sending, as today. In `osc52+native` the refusal is
    the leg's `failed` entry. The new error kind is one cell of
    `command-signatures.md`'s `clip.copy` row, the orchestrator's edit.
  * The keyboard criterion as written ("identically under `TERM=vt100`
    and `xterm-256color`") cannot compare screens: the glyph sets
    differ. It compares the cursor's line through `nav.location` (or
    the text of the row the cursor is on) after the same keys, over
    `codeless ctl` or a document whose rows hold no frame or rule.
  * Behaviour on hardware stays unverified; every criterion is bytes
    in the harness.
* **Note (2026-10-26):** the switch exists (release 1 alternate-screen): `lifecycle::configure(alternate_screen, bracketed_paste)`; tier-c only feeds `caps.bracketed_paste` to it in `viewer::run`.
* **Files touched:** `crates/codeless-term/src/lifecycle.rs`,
  `frame.rs`, `sgr.rs`, `caps.rs`; `crates/codeless/src/viewer.rs`
  (configures the lifecycle from `caps`), `clip_commands.rs`;
  tests in `crates/codeless-term/tests/{lifecycle,frame,sgr,caps}.rs`,
  `crates/codeless/tests/` (a new `tier_c.rs` on the harness;
  `lifecycle.rs` and `suspend.rs` where they assume the alternate
  screen; `clip.rs`); `docs/command-signatures.md`'s `clip.copy` cell
  (orchestrator).
* **Split roles:** none (the lifecycle is not the main loop; no
  sanitising, no source mapping).
* **Points 5 → 6**: three gaps are real changes (lifecycle, frame
  colours, the OSC 52 refusal), not verification only.
* **Model:** opus (the restore routine, the frame writer, an error
  contract).

## Acceptance criteria

- [x] Harness test: `TERM=vt100 codeless README.md` (queries on, not
      only `--no-query`) sends no colour SGR parameter (`3x`, `9x`,
      `38;`), no OSC sequence of any kind, no mouse mode, no
      alternate-screen mode (1049) and no bracketed-paste mode (2004),
      asserted on the raw bytes; `j`, `G` and `q` still work, and the
      PTY is left in cooked mode with what was drawn still on the main
      screen and the cursor on the last row.
- [x] Harness test: `TERM=linux codeless README.md` writes a themed
      heading's colour as one of `30`–`37` / `90`–`97`, and the raw
      bytes hold no `38;5;` and no `38;2;`; `codeless render
      --color=16` writes the same parameters for the same heading (one
      SGR writer for the screen and the renderer).
- [x] Harness test: `TERM=vt100` renders frames and rules with ASCII
      only (no UTF-8 box-drawing bytes in the output), with
      `LANG=C.UTF-8`.
- [x] Under `TERM=vt100` (and `linux`, `dumb`), `term.caps` reports
      `osc52: false (env)` and `osc8: false (env)`; `clip.copy` with
      policy `osc52` is refused with 1004 `clip.osc52_unsupported` and
      no OSC 52 is written, under `osc52+native` the OSC 52 leg is the
      `failed` entry; a link is drawn with no OSC 8. Under
      `TERM=xterm-256color` (`osc52: false (default)`) `clip.copy`
      still sends OSC 52.
- [x] A keyboard-only interaction (the same keys moving down a
      document) leaves the cursor on the same line under `TERM=vt100`
      and `TERM=xterm-256color` in the harness, read back through
      `nav.location` over `codeless ctl`.

## As built (2026-10-27)

* **Lifecycle.** The switch was release 1's (alternate-screen):
  `viewer::run` now calls `lifecycle::configure(caps.alternate_screen
  && term.alternate_screen, caps.bracketed_paste)`, so the console
  class, `dumb` and an unset `TERM` get no `2004`. In place, leaving
  erases the last row (P77), unchanged. `lifecycle::entered()` is new
  (public, one line), for `clip.copy`.
* **One SGR writer.** `sgr::parameters` is `pub(crate)` and
  `frame.rs`'s `set_style` writes one `ESC [ params m` per run from it,
  after the reset; crossterm's colour and attribute commands and the
  `term_color` table are gone from the frame. Named colours are
  `30`–`37` / `90`–`97` at every depth, `38;5;N` only for an indexed
  colour. Tests: `crates/codeless-term/tests/frame.rs`
  (`named_colours_are_written_as_the_16_colour_parameters`,
  `a_styled_run_is_one_sgr_sequence`, and the property
  `a_run_on_the_screen_is_set_as_sgr_line_sets_it` over every style and
  caps).
* **Tests that read the old bytes**, updated: `codeless-tui`'s
  `client.rs` (`\x1b[1;31mR`), `document_view.rs` (the true-colour and
  16-colour headings are one sequence with bold now; the hostile-file
  test forbade `ESC [ 31 m` anywhere, which codeless now writes itself
  for the file's ANSI red run, so it forbids the file's own bytes in
  context, `colour: ESC [ 31 m`), and `crates/codeless/tests/query.rs`
  (the heading SGR `1;4;36` / `1;4;34`).
* **OSC 52 / OSC 8.** `Rules::for_term` gives the console class
  `osc52` and `osc8` `Some(false)` (source `env`); `dumb` already did.
  `clip.copy`'s OSC 52 leg (`clip_commands::osc52`) checks, in order,
  the cap (1003), then whether a terminal is entered (1006 as before, so
  a headless session or `codeless run` is unchanged whatever `TERM`
  says), then `term_commands::caps()`: `osc52` false with source `env`
  is 1004 `clip.osc52_unsupported` and nothing is written. Under
  `osc52+native` it is the leg's `failed` entry. The command's
  description (the generated reference) says so. A `false` from an
  override is not refused (the story names `env` only).
* **Keyboard criterion:** there is no `nav.location`; the test reads
  `view.cursor` (no parameters) over `codeless ctl` after
  `jjjjjjjjjjkkk5j`, once row 13 is at the top, and compares the two
  terminals.
* **Tests**, all in the new `crates/codeless/tests/tier_c.rs`:
  `a_vt100_gets_no_colour_osc_mouse_alternate_screen_or_bracketed_paste_and_keys_still_work`
  (queries on; every CSI parsed: no colour SGR parameter, no mouse,
  47/1047/1049 or 2004 mode, no OSC; `j`, `G`, `q`; modes restored, the
  last frame on the main screen and the shell's mark on the last row),
  `the_linux_console_gets_the_heading_colour_as_a_16_colour_parameter_as_render_writes_it`,
  `a_vt100_draws_frames_and_rules_in_ascii_with_a_utf8_locale` (with an
  xterm control that does draw box drawing),
  `term_caps_says_no_osc_52_and_no_osc_8_from_the_environment`,
  `clip_copy_by_osc_52_on_a_vt100_is_refused_with_1004_and_writes_no_osc_52`,
  `clip_copy_both_ways_on_a_vt100_goes_natively_and_names_the_osc_52_leg_failed`,
  `clip_copy_by_osc_52_on_an_xterm_still_sends_it`,
  `the_same_keys_leave_the_cursor_on_the_same_line_on_a_vt100_and_an_xterm`;
  and `the_console_class_and_dumb_say_no_to_osc_52_and_osc_8_from_the_environment`
  in `crates/codeless-term/tests/caps.rs`.
* **Not done here:** `docs/command-signatures.md`'s cell (the
  orchestrator's), and a sentence in `docs/configuration.md`'s
  Clipboard section that `osc52` is refused on the console class (that
  file is another story's in this wave).

## Execution notes

* **Crates:** codeless-term, codeless (the viewer's lifecycle set-up,
  `clip.copy`).
* **Commands:** `clip.copy` (adds the refusal `clip.osc52_unsupported`).
* **Depends on:** term/milestone-2, tier-d.
* **Model:** opus.
