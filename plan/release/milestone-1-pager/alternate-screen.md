# In place: no alternate screen

As a reader
I want `-X` (and `term.alternate_screen = false`) to leave what
codeless drew on the terminal's normal screen when it quits
so that the last screen of `git log` or `git diff` stays in the
scrollback, as it does with `less -X`.

Split from pager-mode on 2026-10-19, when release 1 was adjusted
against the code: the alternate screen is the one part of the
milestone that needs something term 5 builds (the lifecycle switch of
tier-c), so it is kept apart from the flags, which can go now.

## Refinement

* `less -X` does not switch to the alternate screen, so the content
  stays visible after it quits. codeless does the same when the option
  `term.alternate_screen` is false, which `-X` and `CODELESS=-X` set
  (pager-mode).
* Without the alternate screen the frame is drawn on the main screen
  as it is drawn on the alternate one (the full screen, from its top
  row; what the shell showed scrolls away, as with `less -X`); on quit
  the drawing stays, the cursor goes to the last row and a newline
  follows, so the shell prompt starts below the last frame.
* `-F` with `-X`: when `-F` prints and quits, no terminal is entered
  at all (pager-mode), so `-X` is moot there.

## Adjusted (2026-10-19, against the code)

* **What exists and is reused.**
  * The lifecycle (`crates/codeless-term/src/lifecycle.rs`):
    `take_over` always writes `EnterAlternateScreen`, `Hide` and
    `EnableBracketedPaste`, `restore` their reverse; suspend and resume
    go through the same two routines (`suspend.rs`). `Caps` has
    `alternate_screen` (false for the console class and for `TERM`
    unset, `caps.rs::Rules`), with no consumer.
  * The option `term.alternate_screen`, default true, registered "not
    yet in effect" (`crates/codeless-config/src/lib.rs`), set to false
    by `CODELESS=-X` (`env.rs`) and, after pager-mode, by `-X` on the
    command line.
  * The viewer's set-up (`crates/codeless/src/viewer.rs::run`): the
    capabilities are read, `mouse::allow(caps.mouse && uses_mouse())`
    decides the mouse from `caps` and the option `term.mouse` before
    `lifecycle::enter`; the same place and pattern serve this story.
  * The harness reports the modes a shell would notice
    (`codeless_ptytest::Modes`: `raw`, `alternate_screen`,
    `cursor_visible`, `bracketed_paste`) and the raw bytes
    (`Harness::output`); `crates/codeless/tests/lifecycle.rs` and
    `suspend.rs` assert the alternate screen today and keep doing so
    for the default.
* **What term 5 builds, and this story needs.** tier-c makes
  `take_over` and `restore` honour `caps.alternate_screen` and
  `caps.bracketed_paste` through a switch set before `enter`, as
  `mouse::allow` is (`lifecycle::configure(alternate_screen,
  bracketed_paste)` or the like; term 5 question 5, a default the
  orchestrator can dispatch on), and without the alternate screen
  `leave` leaves what is drawn and puts the cursor on the last row.
  This story sets that switch to `caps.alternate_screen && option`,
  read with `config.get` when the viewer starts (as `term.mouse` is;
  a later `config.set` applies from the next `enter`, after a
  suspend). If tier-c has not been dispatched when this story is
  reached, this story builds the switch itself, exactly as tier-c
  describes it, and tier-c then only feeds it from `caps`; the two
  must not build it twice.
* **What the story got wrong or left open.** The original criterion
  ("checking the screen buffer is not the alternate screen after the
  process exits") is `Harness::modes().alternate_screen` plus the
  absence of a `1049` sequence in the raw bytes; the screen check is
  that the document's last frame is still on the harness's screen
  after the exit, with the cursor on the last row.
* **Files touched:** `crates/codeless/src/viewer.rs` (the switch from
  the option), `crates/codeless-term/src/lifecycle.rs` (only if
  tier-c has not built the switch), `crates/codeless-config/src/lib.rs`
  (the description: in effect), tests
  `crates/codeless/tests/alternate_screen.rs` (new, harness),
  `docs/configuration.md` (the `-X` row and the option).
* **Split roles:** none (the lifecycle is not the main loop, as term 5
  ruled for tier-c; no sanitising, no source mapping).
* **Points:** 3 (new, from pager-mode's 5).
* **Model:** opus (the restore routine).

## Acceptance criteria

- [x] Harness: `codeless -X FILE`, `j`, `q`: the raw output holds no
      `1049` mode sequence; after the exit `Harness::modes()` shows no
      alternate screen and no raw mode, the screen still shows the
      document's last frame, the cursor is on the last row, and the
      exit status is 0.
- [x] `CODELESS=-X` (through `sh -c`) and `--set
      term.alternate_screen=false` do the same; with the default the
      alternate screen is entered and left as today
      (`lifecycle.rs::entering_sets_raw_mode_alternate_screen_hidden_cursor_and_bracketed_paste`
      and `q_leaves_the_terminal_restored_and_exits_0` still pass).
- [x] Under a job-control shell with `-X`: Ctrl-Z gives the terminal
      back without a `1049` sequence, `fg` redraws in place, and the
      modes after the resume are raw mode on and no alternate screen
      (the pattern of `suspend.rs`).
- [x] `TERM=vt100` with the option true still enters no alternate
      screen: the capabilities and the option are one switch (tier-c's
      criterion, kept here as a check).
- [x] `codeless run config.get name=term.alternate_screen` is `true`
      by default and the option's description no longer says "not yet
      in effect"; `codeless -X run config.get name=term.alternate_screen`
      is `false`.

## As built (2026-10-26)

* tier-c had not been dispatched, so this story built its switch:
  `codeless_term::lifecycle::configure(alternate_screen,
  bracketed_paste)`, both true until called. `take_over` records what it
  wrote and `restore` undoes exactly that, so a `configure` while
  entered applies from the next take-over (an `enter`, or the resume
  after a suspend). In place, entering writes one newline per row
  (what the shell showed goes to the scrollback, the screen is blank)
  and leaving puts the cursor on the last row and writes a newline.
  Tested on `codeless-term-fixture` (new steps `in-place`, `no-paste`,
  `print`) in `crates/codeless-term/tests/lifecycle.rs`.
* `viewer::run` calls `configure(caps.alternate_screen &&
  term.alternate_screen, true)` once, when it starts: bracketed paste
  stays on until tier-c feeds it from `caps`. A `config.set` of the
  option during a session is not applied.
* The cursor criterion is checked by the shell around codeless
  printing a mark after it exits: the mark lands on the last row,
  under the last frame scrolled up by one row.
* Also touched: `crates/codeless/src/main.rs` (the `-X` help no longer
  says "not in effect yet"), `crates/codeless-term/src/suspend.rs` (a
  doc paragraph), the fixture `crates/codeless-term/src/bin/fixture.rs`.

## Execution notes

* **Crates:** codeless (the viewer's set-up), codeless-term (only if
  the switch is not there yet), codeless-config (a description).
* **Commands:** none.
* **Depends on:** term/milestone-5 tier-c (the lifecycle switch), or
  builds it; pager-mode (`-X` on the command line).
* **Model:** opus.
* **Points:** 3.
