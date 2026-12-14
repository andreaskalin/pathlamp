# `--help` wraps to the terminal's width

As a reader who runs `pathlamp --help`
I want the help's paragraphs wrapped to my terminal
so that I can read them without scrolling sideways.

## Refinement

* **Found by Andreas 2026-12-14**: "Lines are very long." The workspace
  builds `clap` without its `wrap_help` feature (`Cargo.toml`: features
  `std`, `derive`, `help`, `usage`, `error-context`, `suggestions`), so
  clap prints each help paragraph as one line, whatever the width. The
  FILE argument's paragraph is over 900 characters.
* The fix: the `wrap_help` feature, which wraps to the terminal's width
  (it brings `terminal_size`; record it and what it pulls in, in
  `THIRD-PARTY.md`, and check `cargo deny` and the no-C check). With no
  terminal (help piped), clap's default width applies; cap the width at
  100 columns (`max_term_width`) so a wide terminal still reads well.
* The man pages and completions are generated from the same command
  definition: check `cargo xtask docs --check` stays clean (clap_mangen
  does its own layout).

## Acceptance criteria

- [ ] `pathlamp --help` and `pathlamp help <command>` wrap at the
      terminal's width, at most 100 columns (a test of the rendered
      help at a set width: no line longer than the width).
- [ ] `THIRD-PARTY.md` lists the new crates; `cargo deny check` and the
      no-C check pass.
- [ ] `cargo xtask ci` passes.

## Execution notes

* **Crates:** pathlamp (the CLI), workspace `Cargo.toml`.
* **Points:** 1.
* **Model:** haiku.

## As built

* `clap` gains the `wrap_help` feature (workspace `Cargo.toml`); the
  command caps the width with `max_term_width(100)` (`cli_command()`
  in `main.rs`, used at every runtime call site, not by the man-page
  generator). Clap's width is `COLUMNS`, else the terminal, else 100,
  then the cap.
* New crate: `terminal_size` 0.4.4, MIT OR Apache-2.0, pure Rust over
  `rustix` (already in the tree). Recorded in `THIRD-PARTY.md`; the
  acknowledgements file regenerated. `cargo deny check` passes.
* clap does not wrap the usage line, which was 86 columns. It is now
  written by `override_usage` in two lines that fit 80 columns. This
  also changes the man page's SYNOPSIS (regenerated; the options stay
  in its OPTIONS section).
* Tests: `help_lines_fit_the_terminal_width` (unit, `term_width(80)`,
  top level and every subcommand) in the red commit; `tests/help_width.rs`
  sets `COLUMNS` for the cap (at most 100 on a wide terminal, and the
  help does use more than 80 there) and the 80-column case through the
  binary.
* Checks: `cargo xtask docs` regenerated the man page; fmt, clippy,
  deny and `cargo xtask ci` passed (log in the worktree's
  `target/ci-help-wraps.log`).
