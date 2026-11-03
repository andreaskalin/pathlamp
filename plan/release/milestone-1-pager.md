# Milestone 1 — Pager integration

Goal: make codeless usable as `$PAGER`, `MANPAGER` and git's pager —
the everyday role a human reviewing agent output actually reaches for
first — with the command-line conventions `less` users already know,
and fast enough to start that using it never feels like a tax.

Phase: 4
Depends on: markdown/milestone-5, term/milestone-5.

Demo:
```
git log --color | codeless
PAGER=codeless man ls
codeless -F short-file.md         # prints and exits when it fits on one screen
```

## Design notes (apply to all stories)

* Input that already carries colour (ANSI SGR sequences, as `git log
  --color` or `man` produce) is passed through as styles, not
  re-highlighted — the markdown/source highlighting pipeline from
  `markdown/milestone-5` does not run over content that is already
  styled. `docs/research/web-and-navigator-ux.md` (section B3) names
  this as what matters most for `git` and `man` use, alongside `-F`
  and `-R` behaviour.
* Start-up budget: first frame within 50 ms for a file of ordinary
  size, treated as a target to measure rather than a hard cap.
  Highlighting and indexing are lazy — they run after the first frame
  is on screen, not before it.
* Several files on the command line behave like `less`'s `:n`/`:p`:
  next file and previous file, not one document containing all of
  them concatenated.
* When stdout is not a tty, or `TERM=dumb`, codeless behaves like
  `cat` (`docs/architecture.md`, terminal support tier D) — this
  applies here because a pager is frequently the end of a pipe.

## Adjusted (2026-10-19, against the code)

Each story carries its own section. What applies to the milestone:

* **The design notes, corrected.** Most of the milestone is built, by
  earlier stories.
  * *Coloured input* is markdown 5's ansi-input (P58). A file or a
    pipe whose first 4 KiB hold an SGR sequence is parsed by
    `codeless_source::parse_ansi` (routed by
    `commands/doc.rs::parse_text`) into `text` lines whose spans carry
    a `style`; a `text` document gets no highlighting job
    (`highlight.rs` resolves a language for `source` only), so nothing
    is highlighted twice and no flag is involved: `git log --color |
    codeless` is coloured today, and Andreas ran it in markdown 5's
    demo (2026-10-17). `man`: man-db (2.12 here) sends SGR (`ESC[1m`,
    `ESC[4m`) to its pager, checked under a pseudo-terminal, so
    `PAGER=codeless man ls` is coloured input too; mandoc (BSD, macOS)
    sends backspace overstrikes (`c^Hc`, `_^Hc`), which show as `^H`
    today (question 12).
  * *Standard input* is markdown 5's stdin-input and stdin-streaming:
    no FILE with a piped stdin is `-` (`opening::parse`), the keys
    come from `/dev/tty` (term 1), a pipe still being written grows
    the document (`crates/codeless-core/src/stream.rs`).
  * *Tier D* is built: `main.rs::view` prints through `print_rendered`
    (which is `codeless render`) unless `render::stdout_is_interactive()`
    (a terminal and not `TERM=dumb`); tests
    `render.rs::a_piped_codeless_file_equals_render_at_the_inherited_width`
    and `term_dumb_takes_the_plain_path_too`. term 5's tier-d adds a
    bytes check and the broken-pipe exit; nothing here waits for it.
  * *`CODELESS`* is core 3's environment layer
    (`crates/codeless-config/src/env.rs`, `Options::apply_env_flags`):
    `LESS`-style clusters, `-N -S -i -R -F -X`, mapped to
    `view.line_numbers`, `view.wrap`, `search.case`,
    `view.raw_control`, `term.quit_if_one_screen`,
    `term.alternate_screen`; layer 5 of `docs/configuration.md`, under
    `--set`. Tested in `codeless-config/tests/env.rs`,
    `codeless-core/tests/config.rs` and
    `codeless/tests/run.rs::raw_control_flag_does_not_let_an_escape_through`.
    What does not exist: the letters as command-line flags (clap knows
    `-V` and `-h` only; `codeless -F x.md` is "unexpected argument",
    status 2) and the effect of three options, registered "not yet in
    effect": `term.quit_if_one_screen`, `term.alternate_screen`,
    `view.raw_control`.
  * *`+N`, `+/PATTERN`, `FILE:LINE[:COL]`* are built
    (`crates/codeless/src/opening.rs`, `viewer.rs::place`; seventeen
    tests in `crates/codeless/tests/open_at.rs`). `+G` is refused
    ("expected +LINE or +/PATTERN") and a second FILE is refused
    ("only one FILE is allowed"), both checked on the built binary.
  * *Start-up* is already first frame first: the viewer opens the
    document, enters the terminal and draws (`Runtime::run`) before any
    event; highlighting, the implicit-link check and the index are
    jobs started at the open, the layout is a window with a height
    pass (P59), the query batch goes out after the first frame. Floor
    today, process start included: `codeless render` of a 70 KiB Rust
    file about 17 ms in release, 75 ms in debug (Andreas's machine).
* **What the milestone got wrong.** `-R` has nothing left to switch:
  coloured input is coloured whatever the flag (P58), so `-R` is
  accepted for `less` compatibility and does nothing (question 2).
  Several files are not "`:n`/`:p`": `:` opens the command prompt in
  every profile, and this milestone binds no key (questions 6 and 7).
  The dependency line: markdown 5 is built (its mutants run is
  bookkeeping, not a dependency); of term 5 only tier-c matters, and
  only to the alternate screen, which is split out of pager-mode
  (questions 1 and 13).
* **term 5, precisely.** tier-c makes `lifecycle::take_over` and
  `restore` honour `caps.alternate_screen` and `caps.bracketed_paste`
  through a switch set before `enter`, as `mouse::allow` is (term 5's
  question 5, a default its section says the orchestrator can dispatch
  on; tier-c itself is not blocked by Andreas, only the macOS and
  Windows jobs are). That switch is what `-X` and `term.alternate_screen`
  need; nothing else in this milestone touches `codeless-term`. So
  pager-mode (the flags and `-F`), less-arguments and startup-budget
  can go now, and alternate-screen goes after tier-c, or, if tier-c has
  not been dispatched by then, builds the switch itself as tier-c
  describes it, and tier-c then only feeds it from `caps`.
* **Waves.**
  * Wave 1, parallel worktrees: pager-mode (`main.rs`'s `Cli` and
    `view`, `viewer.rs`, `codeless-config`, `doc.rs`/`stream.rs`) and
    less-arguments (`opening.rs`, `viewer.rs::place`, `main.rs`'s
    `view`, a codeless-core builder). Both touch `main.rs::view` and
    `viewer.rs`, in different functions; the second to merge rebases,
    as markdown 5's wave 1 did.
  * Wave 2: startup-budget, once search 2's search-budget has merged
    `cargo xtask bench` (both add to that sub-task in
    `xtask/src/main.rs`). It touches no file of wave 1 and can run
    beside it if search-budget is in by then.
  * Wave 3: alternate-screen, after pager-mode (`-X` on the command
    line) and tier-c (or in its place).
* **Split roles:** none of the four. No sanitising, no source mapping,
  no main-loop change: the `-F` decision and its printing happen before
  `Runtime::run`, the list of files is a results document built as
  P57's is, the alternate-screen switch is the lifecycle's (term 5
  ruled it "not the main loop" for tier-c), the bench is a test.
* **Contracts.** No command, namespace, parameter or crate dependency
  is added. One cell, by the orchestrator, if question 5 is answered
  as recommended: `doc.info`'s result gains `complete` for a stream
  (P57 gave `doc.links` the same word). The results document for
  several files (question 6) uses what P57 and P63 use and adds
  nothing. The `Depends on` line above is left as written; question 13
  says what it should read.
* **The demo.** Line 1 is built (ansi-input, stdin-input); line 2
  likewise, with man-db; line 3 is pager-mode's `-F`. A fourth line,
  `git log --color | codeless -X` then `q`, shows alternate-screen.
* **Decided by Andreas on 2026-10-25: all thirteen as recommended (P65 in `docs/decisions.md`); startup-budget merges without its factor-of-three criterion, which moves to the backlog (P66).**
* **Open questions for Andreas** (recommended defaults in brackets):
  1. Split pager-mode into the flags and `-F` (now) and
     alternate-screen (`-X`, the option in effect; after term 5's
     tier-c, or building the one switch itself) [yes]. Does not block.
  2. `-R` is accepted and inert: coloured input is always shown in
     colour (P58), there is no `^[[31m` mode behind a flag;
     `view.raw_control` stays registered and its description says so
     [yes]. Does not block.
  3. `-N`, `-S` and `-i` are accepted on the command line as `-F`,
     `-X` and `-R` are, from the one table `CODELESS` uses
     (`codeless_config::env::flag` made public), as global flags, a
     flag winning over `CODELESS`; `-S` and `-i` set options not yet in
     effect and the help says so [yes]. Does not block.
  4. `-F`: "fits" is the plain rendering at the terminal's width
     having at most rows − 1 lines (less's rule); then the rendering
     is printed as `codeless render` prints it, in colour as a terminal
     gets under `--color=auto`, the terminal is never entered, status
     0; a directory is never printed [yes]. Does not block.
  5. `-F` on a pipe: as less, decide when the stream has ended or
     holds more than rows − 1 lines, whichever comes first, waiting
     without a bound before the terminal is entered (Ctrl-C ends the
     wait); to know the stream has ended, `doc.info` of `-` gains
     `complete` (false until EOF), one cell of
     `docs/command-signatures.md`, the orchestrator's edit [yes].
     Alternative: decide on what the first read brought (no contract
     touch; a short, fast producer may still get the viewer because
     EOF came a moment after its bytes). **Blocks one criterion of
     pager-mode** (the pipe); the rest of the story goes.
  6. Several files: `codeless a.md b.md` makes a `results` document
     of the names (`results:args`, as a name with several matches makes
     one, P57), opens the first on top of it, so `nav.back` shows the
     list and `enter` opens the next; stepping without the list is
     tui 7's `view.goto target=result direction=next` when it lands;
     no new command and no key here; `+N`, `+/PATTERN` and `+G` apply
     to the first file only; `-` among several files is refused [yes].
     Alternative: new commands `doc.next`/`doc.prev` over the argument
     list (two catalogue rows, a key in three profiles). Does not block
     on the default.
  7. `:n`, `:p` and `:e` are not keys; `:` stays the command prompt in
     every profile, and the shipped profiles are unchanged by this
     milestone [yes]. Does not block.
  8. `+/PATTERN` goes through `search.start` and `search.accept`
     instead of `text.search`, so `n` and `N` continue the pattern as
     in less; the no-match message stays [yes]. Does not block.
  9. startup-budget's thresholds: the test in `cargo xtask ci` (debug)
     asserts 2 s so a loaded runner never fails on it; `cargo xtask
     bench` runs it on a release build and asserts 200 ms; 50 ms is
     the target, measured on Andreas's machine and recorded in the
     story, as search-budget does (P60, 9) [yes]. Does not block.
  10. "Ordinary size" is 100 KiB, about 2 000 lines, for a markdown and
      a Rust fixture generated deterministically by the test at run
      time (and by `cargo xtask gen-large --kind`), not committed
      [yes]. Does not block.
  11. The "test double that sleeps" is replaced by a proof by size: a
      2 MB Rust fixture's first frame stays within the threshold and
      within three times the 100 KiB fixture's, while `codeless render
      --color=always` of it (which waits for the whole highlighting
      job) takes longer; no hook is added to the binary [yes]. Does not
      block.
  12. Overstrike input (`c^Hc` bold, `_^Hc` underline: mandoc's output,
      and groff's with `MANROFFOPT=-c`): a backlog story "Overstrike
      input" (a sibling of `parse_ansi` in `codeless-source`, split
      roles, needed when macOS is first-class), not this milestone;
      Linux man-db sends SGR [backlog]. Does not block.
  13. The `Depends on` line reads "markdown/milestone-5 (built);
      term/milestone-5 tier-c, for alternate-screen only" [yes]. Does
      not block.
  Only 5 blocks, and only one criterion of one story; 5 and 6 are the
  two real choices, the rest are defaults.
* **Points 11 → 15**: pager-mode 5 → 4 + alternate-screen 3 (new,
  split), less-arguments 3 → 4, startup-budget 3 → 4. Models: sonnet
  for pager-mode and less-arguments; opus for alternate-screen (the
  restore routine) and startup-budget (timings, the xtask). The
  track's README (`plan/release/README.md`: 11 pts, 58 in all) is the
  orchestrator's to update.

## Stories

Adjusted against the code on 2026-10-19 (each story file has an
"Adjusted" section): the alternate screen split out of pager-mode,
`-R` made inert, `+G` and the list of files spelled out, the bench
given two thresholds. In dependency order:

* [x] [Pager mode: the less flags and `-F`](milestone-1-pager/pager-mode.md) — 4 pts
* [x] [Arguments in the manner of less](milestone-1-pager/less-arguments.md) — 4 pts
* [x] [Start-up within budget](milestone-1-pager/startup-budget.md) — 4 pts
* [x] [In place: no alternate screen](milestone-1-pager/alternate-screen.md) — 3 pts
* [x] [In place: the status line goes at quit](milestone-1-pager/clear-status-on-quit.md) — 1 pt (added 2026-10-27, P77)
* [x] [Piped colour stays colour](milestone-1-pager/stream-keeps-colour.md) — 2 pts (from the demo, 2026-10-31)

Total: 18 pts

## Milestone end

* **Mutants (2026-10-26):** 89 mutants on the files release 1's
  commits changed: 70 caught, 13 unviable, 6 missed by the mutated
  crate's own tests (`Stream::is_complete`, `Session::open_list`,
  `jump_list`, one `==` in `doc.rs`'s `register`); all 6 are caught
  with `--test-workspace` (the `codeless` crate's tests exercise
  them). No gap.
* **Demo:** waits for Andreas (the three lines above, plus `codeless
  -X` leaving its last screen).

* **Demo (Andreas, 2026-10-31, kitty → zellij → bash, a release build
  of `main`):** `codeless -F` on a short file printed it (heading in
  colour) and exited; `codeless -X` left the last screen without the
  status line, as `less` does. `git log --color | codeless` and
  `PAGER=codeless man ls` showed their colours for a moment, then the
  escapes as text: story stream-keeps-colour. The milestone is ticked
  after it.
