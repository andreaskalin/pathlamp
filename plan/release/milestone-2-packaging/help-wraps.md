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
