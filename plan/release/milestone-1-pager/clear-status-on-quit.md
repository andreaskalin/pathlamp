# In place: the status line goes at quit

As a reader
I want `codeless -X` to leave only the document on the terminal when
it quits, without its status line
so that the last screen looks like plain output in the scrollback, as
it does after `less -X`.

Decided on 2026-10-27 (P77), after alternate-screen was built:
`less -X` erases its prompt line at quit, and codeless left its status
line on screen.

## Refinement

* Only in place (`term.alternate_screen` false, or a terminal without
  an alternate screen). With the alternate screen nothing changes: the
  shell's screen comes back as today.
* At quit, `restore` puts the cursor at the start of the last row and
  erases that row, then writes no newline: the shell's prompt starts
  on the row the status line held, as after `less -X`. The rows above
  keep the document's last frame.
* Suspend (Ctrl-Z) in place does the same, so the shell's prompt
  does not sit under a stale status line; `fg` redraws as today.
* The erasing is `codeless-term`'s (only it writes escape sequences),
  in the in-place branch of `lifecycle.rs`'s `restore`.

## Acceptance criteria

- [ ] Harness: `codeless -X FILE`, `j`, `q`: after the exit the
      screen's last row is empty, the rows above it show the
      document's last frame without the status line, and the cursor is
      at column 0 of the last row; exit status 0.
- [ ] The shell around codeless prints a mark after it exits: the mark
      is at the start of the last row (replacing alternate-screen's
      criterion "under the last frame scrolled up by one row").
- [ ] Under a job-control shell with `-X`, Ctrl-Z leaves the last row
      empty before the shell's prompt; `fg` redraws in place with the
      status line back.
- [ ] Without `-X` the alternate screen is entered and left exactly as
      today (the existing lifecycle tests pass unchanged).

## Execution notes

* **Crates:** codeless-term (`lifecycle.rs`), codeless (tests),
  `docs/configuration.md` (the `-X` row says the status line goes).
* **Commands:** none.
* **Depends on:** alternate-screen (merged).
* **Model:** sonnet.
* **Points:** 1.

## As built (2026-10-27)

* `give_back_screen` in `crates/codeless-term/src/lifecycle.rs`: the
  in-place branch writes `MoveTo(0, last)` and `Clear(CurrentLine)`
  instead of `MoveTo(0, last)` and `\r\n`. Suspend goes through the
  same restore, so it needed no code, only its doc line in `suspend.rs`.
  With the alternate screen the bytes are unchanged (test
  `leaving_the_alternate_screen_writes_no_erase`).
* Tests: `in_place_leave_erases_the_last_row_and_keeps_the_rows_above`
  (fixture, new step `frame`: `frame` on row 2, `status` on the last
  row) in `crates/codeless-term/tests/lifecycle.rs`; the five `-X`
  tests in `crates/codeless/tests/alternate_screen.rs` now expect the
  rows above the last unchanged (no scroll), and the mark at the start
  of the last row; the Ctrl-Z test checks that no row equals the status
  line while stopped and that `fg` brings it back on the last row.
* `docs/configuration.md`: the `-X` row says without its status line.
