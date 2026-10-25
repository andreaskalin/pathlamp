# Pager mode: the less flags and `-F`

As a reader
I want codeless to behave correctly when invoked as `$PAGER`,
`MANPAGER` or git's pager
so that I can set it once and have `git log`, `git diff`, `man` and
any other pager-driven tool use it without special-casing each one.

## Refinement

* Adds `-F`, `-X` and `-R` flags, matching `less`: `-F` quits at once
  (content stays in normal scrollback) if it fits on one screen,
  instead of the full-screen view; `-X` disables the alternate-screen
  switch on exit, so output stays visible after codeless quits; `-R`
  passes raw ANSI colour/style escapes through instead of escaping
  them as text.
* Reads from standard input when no file is given and stdin is not a
  tty — what makes `git log --color | codeless` and `PAGER` invocation
  work, since both pipe content on stdin rather than naming a file.
* Input already carrying ANSI SGR sequences (`-R`, and any `--color`
  output) converts to the document model's styles directly, not
  through `codeless-highlight` a second time — double highlighting
  would waste the start-up budget and could conflict with colours the
  source tool chose deliberately.
* Recognises a `CODELESS` environment variable, analogous to `less`'s
  `LESS`, carrying default flags applied unless overridden on the
  command line — what lets `PAGER=codeless` and `MANPAGER=codeless`
  work with preferred defaults set once in the shell.
* Honouring `LESSOPEN` is deliberately out of scope: the research
  notes it "has security history," and the read-only, zero-config
  stance does not need it.
* When stdout is not a tty, or `TERM=dumb`, codeless writes plain
  output like `cat` instead of entering pager mode — this story wires
  that check into the pager entry point; the general tier-D behaviour
  is a `term`-track contract this story relies on, not duplicates.

## Adjusted (2026-10-19, against the code)

Split on 2026-10-19: the alternate screen (`-X`, and the option
`term.alternate_screen` taking effect) is its own story,
alternate-screen, because it needs the lifecycle switch that term 5's
tier-c builds. This story is the flags on the command line and `-F`.

* **What exists and is reused.**
  * `CODELESS` and its six flags: `codeless_config::env::flag` and
    `Options::apply_env_flags` (`crates/codeless-config/src/env.rs`)
    read `CODELESS` as `LESS`-style clusters (`-FX` is `-F -X`), map
    `-N -S -i -R -F -X` to `view.line_numbers`, `view.wrap`,
    `search.case`, `view.raw_control`, `term.quit_if_one_screen` and
    `term.alternate_screen`, and report an unknown letter once. It is
    layer 5 of `docs/configuration.md`, under `--set` and over the
    files, read by `term_commands::session()` for every mode of the
    binary. Tests: `crates/codeless-config/tests/env.rs`,
    `crates/codeless-core/tests/config.rs` (the issue text, the reload),
    `crates/codeless/tests/run.rs::raw_control_flag_does_not_let_an_escape_through`.
    So the criterion "`CODELESS=-R codeless` behaves as if `-R` were
    passed" holds today; nothing to build for it.
  * Coloured input, standard input and tier D are built (the
    milestone's section): `codeless_source::parse_ansi` through
    `commands/doc.rs::parse_text`, `opening::parse` giving `-` for no
    FILE with a piped stdin, `main.rs::view` printing through
    `print_rendered` unless `render::stdout_is_interactive()`. Fixtures:
    `fixtures/ansi/git-diff.txt`, `fixtures/hostile/escape-sequences.txt`
    (an SGR line and other sequences) and
    `escape-sequences-no-sgr.txt`. Tests:
    `crates/codeless/tests/render_color.rs` (render on the fixtures),
    `viewer.rs::a_file_s_escape_sequences_never_reach_the_terminal`,
    `render.rs::a_piped_codeless_file_equals_render_at_the_inherited_width`,
    `stdin_input.rs`.
  * The command line (`crates/codeless/src/main.rs`, clap): the only
    short flags are `-V` and `-h`; `codeless -F x.md` is "unexpected
    argument '-F'", status 2 (checked on the built binary). `--keys`
    and `--mouse` show the pattern for a flag that stands for a `--set`
    assignment (`KeysProfile::assignment`, `MouseWhen::assignment`,
    pushed onto `set` before `term_commands::set_set_flags`).
  * The printing: `main.rs::print_rendered` (`render::render_file`
    plain, `render_file_styled` in colour; the width from
    `render::resolve_width`, the depth from `ColorMode::output_depth`,
    which colours a terminal under `auto`); `codeless_platform::tty::size()`
    gives the rows. `codeless_layout::render_plain` lays a document
    the session holds out to plain lines (`render.rs` uses it).
  * The stream (`crates/codeless-core/src/stream.rs`): in the viewer's
    session `doc.open path=-` returns after the first read (at most
    `DEBOUNCE`, 100 ms), `doc.reload path=-` takes what has arrived,
    `Stream` keeps a private `ended` flag; `doc.info` (`DocInfo`:
    `path`, `kind`, `revision`, `blocks`) does not report it.
  * The options `term.quit_if_one_screen` and `view.raw_control` are
    registered in `crates/codeless-config/src/lib.rs`, both described
    as "not yet in effect".
* **What the story got wrong or left open.**
  * `-R` has nothing left to switch. P58 decided, and ansi-input built,
    that a file or pipe holding an SGR sequence is coloured input, with
    its other sequences skipped and never shown raw; `-R` off cannot
    mean "show `^[[31m`" without undoing that. The criterion "without
    `-R` the same file's escape bytes are shown as sanitised text" is
    dropped. `-R` is accepted on the command line and sets
    `view.raw_control` as `CODELESS=-R` does; the option's description
    changes to say it is accepted for `less` compatibility and that
    coloured input is shown in colour whatever its value (milestone
    question 2).
  * `-X` moves to alternate-screen.
  * The flags: `-F`, `-X`, `-R`, and `-N`, `-S`, `-i` with them, as
    global clap short flags (so they are accepted before or after FILE
    and before `run`, and a cluster `-FX` is split by clap), each
    standing for the assignment its `CODELESS` letter stands for, from
    the one table (`codeless_config::env::flag` made `pub`), applied as
    the command-line layer, so a flag wins over `CODELESS` (question
    3). `-S` and `-i` set options that are not yet in effect; the help
    text of each flag says what it sets and, for those two, that it is
    not in effect.
  * `-F` takes effect (question 4). In `main.rs::view`, when
    `term.quit_if_one_screen` is true (`config.get` on the session the
    viewer builds) and the path is a file: lay it out as `render_file`
    does at the terminal's width; if that gives at most rows − 1 lines
    (less's rule: the shell prompt then follows without scrolling the
    first line away), print them as `print_rendered` does, in colour
    as a terminal gets under `--color=auto`, and exit 0 without
    `lifecycle::enter`; otherwise the viewer as today. The viewer then
    parses the file once more; parsing is cheap (markdown 5's
    measurement, 2026-10-12) and a path that hands the parsed document
    to the view is not worth building. `-X` is moot when `-F` prints.
    A directory is never printed by `-F`.
  * `-F` on `-` (question 5). `doc.parse path=-` would read the stream
    to its end and leave nothing for the viewer, so the decision is
    taken in `viewer::run` after `event_loop.open`, before the terminal
    is entered and without the loop: while the stream has not ended and
    the document's layout lines (the height pass, `lines_upto(rows)`,
    or `render_plain` on the current document) are at most rows − 1,
    dispatch `doc.reload path=-` every 100 ms; then decide as for a
    file, printing `render_plain` of the document the session holds,
    not standard input again. As less does, the wait has no bound
    (Ctrl-C ends codeless as it ends any waiting program: the terminal
    is still cooked). To know the stream has ended, `doc.info` of `-`
    gains `complete`: `false` while the reader thread has not seen EOF,
    `true` after; a file document has no such field. That is one cell
    of `docs/command-signatures.md`, the orchestrator's edit, and the
    one contract touch of the milestone; the pipe criterion waits on
    it, the rest does not.
  * The "no `token.*` classes" criterion holds by construction: a
    `text` document gets no highlighting job (`highlight.rs` resolves a
    language for `source` only). It is kept as a command-level check
    and a screen check in the harness, not reworked.
  * The non-tty criterion is tier D and has its test; `-F` there
    changes nothing, which is one more assertion in the existing test.
* **Files touched:** `crates/codeless/src/main.rs` (the short flags in
  `Cli`, `view`'s `-F` path), `crates/codeless/src/viewer.rs` (the `-F`
  decision for `-`), `crates/codeless-config/src/env.rs` (`flag` made
  `pub`), `crates/codeless-config/src/lib.rs` (two descriptions),
  `crates/codeless-core/src/commands/doc.rs` and `stream.rs`
  (`complete`); tests: `crates/codeless/tests/pager_flags.rs` (new;
  black box and PTY), `stdin_streaming.rs` (`complete`),
  `render.rs` (one assertion); `docs/configuration.md` (the flags table
  says the letters are command-line flags too); the generated
  reference.
* **Split roles:** none (the printing uses the renderer as it is; no
  sanitising, no source mapping, no main-loop change: everything here
  happens before `Runtime::run`).
* **Points 5 → 4**: `-X` left; `-F` on a pipe and `complete` came.
* **Model:** sonnet.

## Acceptance criteria

Revised on 2026-10-19: `-X` moved to alternate-screen, `-R` is
accepted and inert, `-F` and `-F` on a pipe spelled out.

- [x] `codeless -F FILE` in the harness (80×24) with a file whose
      rendering is 23 lines or fewer prints the rendering on the main
      screen and exits 0 without a key: the rows are `codeless render
      FILE --width 80`'s, in colour, the raw output holds no `1049`
      mode sequence and no raw-mode switch (`Harness::modes()` after
      the exit: nothing set); with a file of 24 lines or more the
      viewer runs and `q` is needed. `CODELESS=-F` does the same (set
      through `sh -c`, as `open_at.rs` sets `XDG_RUNTIME_DIR`), and
      `--set term.quit_if_one_screen=true` too. A directory is shown
      in the viewer whatever `-F` says.
- [x] `-F` on a pipe: `printf 'a\nb\n' | codeless -F` prints the two
      lines and exits 0; a producer that writes one line and keeps the
      pipe open gets no frame and no terminal switch until it closes
      (then the line is printed) or has written a screenful (then the
      viewer). `codeless run doc.info` cannot see it, so the check is
      over the socket: `doc.info path=-` reports `complete: false`
      while the producer is open and `true` after it closes, and a file
      document's `doc.info` has no `complete`. (Milestone question 5,
      decided P65.)
- [x] `-N`, `-S`, `-i`, `-R`, `-F` and `-X` are accepted on the command
      line, singly, clustered (`-FX`) and before or after FILE, and set
      the option each `CODELESS` letter sets, over `CODELESS`: with
      `CODELESS=-N`, `codeless -S run config.get name=view.line_numbers`
      is `true` and `name=view.wrap` is `false`; the help lists each
      flag with the option it sets.
- [x] Coloured input in the viewer: `fixtures/ansi/git-diff.txt` on
      standard input, in the harness, shows the fixture's words in the
      fixture's colours (the screen model's cell colours), with and
      without `-R`; at the command level `doc.open path=-` of the
      fixture gives `line` blocks whose spans carry `style` and no
      `token.*` class, and no highlighting job is started.
- [x] With standard output not a terminal, `codeless FILE` writes the
      plain rendering and exits 0 (exists:
      `render.rs::a_piped_codeless_file_equals_render_at_the_inherited_width`);
      `codeless -F FILE` there writes the same.
- [x] `CODELESS=-R codeless run config.get name=view.raw_control` is
      `true` and no escape byte reaches the output (exists:
      `run.rs::raw_control_flag_does_not_let_an_escape_through`); the
      option's description no longer says "no effect on terminal
      output yet" but that coloured input is shown in colour whatever
      the value.

## Execution notes

* **Crates:** codeless (the flags, the `-F` path), codeless-config
  (`flag` public, two descriptions), codeless-core (`complete` on
  `doc.info` for `-`).
* **Commands:** none new; `doc.info` gains `complete` for a stream
  (milestone question 5, one cell).
* **Depends on:** none (markdown 5 is built). alternate-screen depends
  on this story for `-X` on the command line.
* **Model:** sonnet.
* **Points:** 4.

## As built

* `crates/codeless/src/main.rs`: `-N -S -i -R -F -X` are global clap
  short flags, split from clusters by clap, each pushed onto `set` as
  the assignment `codeless_config::flag` gives its letter (after
  `--set`, `--keys` and `--mouse`, so a flag wins). The help text of
  each names its option; `-S`, `-i` and `-X` say "not yet in effect".
  `view` calls `print_if_it_fits` on a terminal: with
  `term.quit_if_one_screen` true and a file (not a directory, not `-`),
  it lays the file out plain at the terminal's width; at most rows - 1
  lines are printed through `print_rendered` (in colour as a terminal
  gets under `--color=auto`) and the exit is 0, without
  `lifecycle::enter`; otherwise, or if the file cannot be rendered, the
  viewer runs (and reports an unreadable file as before). The plain
  count comes first so a long file is not highlighted for nothing.
* `crates/codeless-config`: `env::flag` is `pub`, re-exported as
  `codeless_config::flag` (one line in `lib.rs`, beside the existing
  `pub use`); the descriptions of `view.raw_control` and
  `term.quit_if_one_screen` changed. `docs/configuration.md`: the flags
  are command-line flags too, and the two table rows say what is in
  effect. There is no generated option reference file in the tree;
  `config.list` and `--help` are generated from the registry and clap.
* Tests, `crates/codeless/tests/pager_flags.rs` (new): flags set their
  options singly, clustered, after the command or a file, over
  `CODELESS` and `--set`, and in `--help`; `-F` prints a file of 23
  rendered lines with no mode set and no `1049`, runs the viewer at 24
  and for a directory, by flag, `CODELESS=-F` and `--set`; the two
  descriptions; coloured input in the viewer with and without `-R`
  (cell colours from `vt100` over the harness's raw output, so the
  harness is unchanged) and `doc.parse path=-` with no `token.` class.
  `render.rs`: `-F` piped writes the rendering.
* Red commits: the flags, `-F` printing, and the descriptions. The
  coloured-input and non-tty criteria and the `-R` command-level
  criterion needed no new behaviour (they hold since ansi-input and
  tier D), so their tests were added green. "No highlighting job is
  started" holds by construction (a `text` document gets none) and is
  not separately observable at the command level, so it is covered by
  the no-`token.` assertion.
* The pipe criterion (P65), `-F` on `-`: `viewer::run` decides after
  `event_loop.open` and `place`, before `lifecycle::enter`, in
  `print_pipe_if_it_fits`: with `term.quit_if_one_screen` true it asks
  `doc.info path=-` (`complete`), runs `doc.reload path=-` and lays the
  held document out (`render::render_current`, new: `doc.parse path=-`
  would read the stream to its end), every 100 ms with no bound, until
  the layout is `rows` lines or more (the viewer runs, on the
  session's document) or the stream has ended (printed, plain or
  styled by `--color`, exit 0). `complete` is asked before the reload
  so what ended the stream is in the reload. `viewer::run` gained a
  `color` parameter for that. Core: `doc.info` returns `complete` for
  `-` (`Stream::is_complete`), none for a file.
  Tests: `pager_flags.rs` (closed pipe prints; an open fifo shows no
  output and no mode until it closes; a screenful starts the viewer)
  and `stdin_streaming.rs` (`complete` false then true over the
  socket; none for a file). The streams of this test use paragraphs:
  the kind is found on the first chunk, and "first\nline 2" would be one
  markdown paragraph. Red commit: both files in one.