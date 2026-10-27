# Plain output when not a terminal

As a script author
I want codeless to just print rendered content when its output isn't
a terminal
so that `codeless README.md | head` or piping into another tool works
like any other well-behaved Unix command, with no interactive UI
getting in the way.

## Refinement

* Tier D applies whenever standard output is not a tty, or
  `TERM=dumb` is set, matching the `render` row of the process-model
  table in `architecture.md`: codeless behaves like `cat` with
  rendering — it writes the fully rendered document to stdout and
  exits, with no alternate screen, no raw mode, no terminal queries,
  and no interaction of any kind.
* Detection reuses `Caps` from `env-caps`/`query-engine`: a `Caps`
  resolved to tier D (no tty, or `TERM=dumb`) is what selects this
  code path, so there is one detection mechanism, not a special case
  duplicated in the CLI's argument parsing.
* `--color=always` (as in the milestone demo,
  `TERM=vt100 codeless render README.md --color=always`) forces ANSI
  output even when the automatic detection would otherwise produce
  plain text, for callers who want colour in a pipeline (for example
  piping into `less -R`). Without it, tier D output has no escape
  sequences at all.
* No terminal is entered at all in this path: `enter()`/`leave()` from
  `lifecycle` are never called, so there is nothing to restore and no
  risk of leaving a non-terminal stream in an unexpected state.
* Out of scope: the interactive fallback UI for tier C (`tier-c`);
  tier D has no UI whatsoever, interactive or degraded.

## Adjusted (2026-10-18, against the code)

* **What exists and is reused.** Tier D is built, by markdown 4's
  render-ansi (P41) and the viewer: `codeless FILE` goes to the viewer
  only when `render::stdout_is_interactive()` holds (standard output a
  terminal and `TERM` not `dumb`, `crates/codeless/src/render.rs`),
  else `main.rs::print_rendered`, which is `codeless render`: no
  `lifecycle::enter`, no `query::arm`, nothing written to the
  terminal, `COLUMNS` or the terminal's width or 80. `--color`
  (`codeless_term::ColorMode`, `output_depth`) gives `always` at least
  16 colours whatever `NO_COLOR` and `TERM` say, and `auto` colours only
  a terminal. Tests already pass for most of the criteria:
  `crates/codeless/tests/render.rs` (`term_dumb_takes_the_plain_path_too`,
  `a_tty_with_term_dumb_renders_plain`,
  `a_piped_codeless_file_equals_render_at_the_inherited_width`) and
  `render_color.rs` (`always_beats_a_monochrome_term_and_no_color_with_16_colours`,
  `auto_piped_is_never`).
* **What the story got wrong or left open.**
  * "Detection reuses `Caps` resolved to tier D": there is no tier in
    `Caps`, and none is added (question 4 of the milestone). The one
    gate is `stdout_is_interactive`; `Caps` still decides the colour
    depth of `--color=always`. The story is verification and two gaps.
  * Gap 1, the bytes. `a_tty_with_term_dumb_renders_plain` checks the
    exit status only. The harness test asserts on `Harness::output()`:
    no `ESC` byte at all under `TERM=dumb` on a PTY, so no query, no
    mode switch, no SGR; and the screen rows are the `codeless render`
    lines.
  * Gap 2, the closed pipe. `codeless big.md | head -1` ends with a
    `BrokenPipe` from `write_text`; `main.rs::exit_code` turns every
    error into status 1, silently. `cat` dies of `SIGPIPE` there, which
    Rust ignores by default. Tier D treats a broken pipe on standard
    output as a normal end: status 0, nothing on standard error
    (question 3). A test reads one line of a long rendering and closes
    the pipe.
  * The demo line `TERM=vt100 codeless render README.md --color=always`
    is tested already; the criterion stays as a check, not new work.
* **Files touched:** `crates/codeless/src/main.rs` (the broken-pipe
  exit), `crates/codeless/tests/render.rs` (the two tests).
* **Split roles:** none.
* **Points 3 → 2**: the behaviour exists; two tests and one exit path.
* **Model:** sonnet.

## Acceptance criteria

- [ ] `codeless README.md | head` (stdout piped) produces the
      rendered document as plain text with no escape sequences,
      verified on the captured bytes; it is byte for byte
      `codeless render README.md` (exists:
      `a_piped_codeless_file_equals_render_at_the_inherited_width`).
- [ ] `TERM=dumb codeless README.md`, run with stdout attached to a
      real tty, writes the plain rendering and not one `ESC` byte,
      asserted on the harness's raw output; so no query, no mode
      switch and no SGR under tier D.
- [ ] `TERM=vt100 codeless render README.md --color=always` produces
      ANSI colour codes, 16-colour ones, even though the default
      tier-D path would omit them (exists:
      `always_beats_a_monochrome_term_and_no_color_with_16_colours`).
- [ ] Tier-D output exits with status 0 and does not hang waiting for
      any key or terminal reply; when the reader closes the pipe early
      (`codeless big.md | head -1`) codeless ends with status 0 and
      nothing on standard error.

## Execution notes

* **Crates:** codeless (mode selection, the exit path); nothing in
  codeless-term or codeless-core changes.
* **Commands:** none.
* **Depends on:** term/milestone-2.
* **Model:** sonnet.

## As built (2026-10-27)

* Verification plus two gaps, as adjusted. No drift.
* Gap 1: `term_dumb_on_a_tty_writes_no_escape_byte` (render.rs) spawns
  `codeless prompt.md` on a PTY with `TERM=dumb`, and asserts the raw
  output has no `ESC` byte and equals `codeless render` (CRLF folded).
  It passed at once: the behaviour existed.
* Gap 2: `a_reader_that_closes_the_pipe_early_ends_codeless_with_status_zero_and_a_quiet_stderr`
  reads one line of a 20,000-paragraph file and closes the pipe, for
  `codeless FILE` and `codeless render FILE`: status 0, empty stderr.
  Fix: `main.rs::exit_code` maps `BrokenPipe` to 0 (P71).
