# Arguments in the manner of less

As a reader
I want the `+N`, `+/pattern` and `+G` conventions, and to move between
several files on the command line
so that habits built from years of `less` carry over without
relearning anything.

## Refinement

* `+N` opens at line `N` (1-based, matching `docs/architecture.md`'s
  `line`/`col` convention). `+/pattern` opens with the first match of
  `pattern` (a `text.search` call under the hood) already found and
  the view positioned there. `+G` opens at the end of the file, the
  same target `G` reaches interactively.
* These are parsed at the CLI layer and translated into the same
  commands a key binding or script would issue — `view.goto`,
  `search.start`/`search.accept`, and `view.goto` at end-of-file
  respectively — so the CLI does not gain a second way of moving the
  cursor that key bindings do not share.
* Several files on the command line (`codeless a.md b.md c.md`)
  behave like `less`: the first opens, and next/previous file
  commands (`:n`/`:p` in `less`'s own vocabulary, reachable in
  codeless through existing navigation commands operating over the
  file list) move between the rest without re-invoking the binary.
  Reaching the end of the last file with `+G`-style "quit at end"
  behaviour is out of scope here; that is `less -e`-style
  auto-quit, which this story does not add unless requested.
* `+cmd` for an arbitrary command string, beyond the three named
  forms, is out of scope for this story — only `+N`, `+/pattern` and
  `+G` are implemented.
* A `+/pattern` with no match in the target file opens the file at
  the top and reports that nothing matched, rather than failing to
  open the file at all.

## Adjusted (2026-10-19, against the code)

* **What exists and is reused.**
  * `+N`, `+/PATTERN` and `FILE:LINE[:COL]`: `crates/codeless/src/opening.rs`
    (`parse`, `plus_target`, `Request::locate` through `fs.resolve`)
    and `crates/codeless/src/viewer.rs::place`, which puts the view at
    the line, or at the first hit of `text.search` (`mode=regex`),
    with `view.goto target=line value=N`; a pattern with no match
    leaves the view at the top and says `pattern not found: …` in the
    status line; a pattern that does not compile is a usage error
    before the terminal is touched; a directory ignores the place.
    Seventeen black-box tests in `crates/codeless/tests/open_at.rs`
    (`plus_n_opens_with_the_cursor_on_line_n`,
    `plus_slash_opens_at_the_first_match`,
    `plus_slash_is_a_regular_expression`,
    `plus_slash_with_no_match_opens_at_line_1_and_says_so`,
    `a_line_past_the_end_opens_on_the_last_line`,
    `a_position_on_a_directory_is_ignored`, the usage errors, …) and
    the unit tests in `opening.rs`. Three of the five criteria are
    built.
  * `view.goto target=line` with no `value` is the last line
    (`docs/command-signatures.md`, conventions); `G` is bound to it in
    all three profiles. That is `+G`.
  * `search.start pattern= mode= case= word= direction=` and
    `search.accept` (search 1) make a pattern the current search, so
    `n` and `N` (`search.next`, `search.prev`) continue it.
  * `results` documents: `commands/search.rs::results_document(id,
    entries)` builds one (`line` blocks of `link` spans), used for
    `search.filter_lines`, `sym.definition` with several candidates
    and `sym.references`; `nav.rs` builds `results:nav.follow:<name>`
    for a name with several matches (P57); `Open::jump` makes a
    document current and pushes history. `enter` (`view.follow`) on a
    line follows its link, `nav.back` returns.
  * Tier D: `main.rs::view` prints through `print_rendered` when
    standard output is not a terminal.
* **What is missing.** `+G` is refused (`+G: expected +LINE or
  +/PATTERN`, status 2) and a second FILE is refused (`only one FILE
  is allowed`), both checked on the built binary.
* **What the story got wrong or left open.**
  * `+/PATTERN` is built with `text.search` plus `view.goto`, not
    `search.start`/`search.accept`, so after `codeless +/needle f.md`
    the key `n` has no search to continue (error in the status line).
    less continues the pattern with `n`. Revised: `place` goes through
    `search.start … direction=forward` and `search.accept`, so the
    pattern is the current search and `n`/`N` work; the no-match case
    keeps its message (milestone question 8).
  * `+G`: `plus_target` accepts `G` alone as a third `Target`,
    `End`; `place` dispatches `view.goto target=line` with no value.
    On `-` with a stream still open it is the end of what has arrived
    (no follow mode, P58). `+G1`, `+g` and `+GG` stay usage errors.
  * Several files (milestone question 6). There is no `:n`/`:p`: `:`
    opens the command prompt in every profile, and no key is bound in
    this milestone. The list of names is a `results` document,
    `results:args`, one entry per name as written (a `:LINE[:COL]`
    suffix kept in the entry, as a search result's `path:line` is, so
    following it lands on the line), made current as a jump by a
    `pub` function of codeless-core next to the P57 builder (a crate
    API, not a command; the binary already uses crate APIs such as
    `Session::highlight`), and then the first file is opened on top
    of it. So the history is list → first file, `nav.back` shows the
    list, `j` and `enter` open the next, and when tui 7's
    `view.goto target=result direction=next` lands it steps through
    this document as through any results document, with no work here.
    `+N`, `+/PATTERN` and `+G` apply to the first file only. A missing
    first file ends the run as today (status 1, terminal untouched);
    a missing later file reports `doc.not_found` when followed. `-`
    among several files is a usage error (one stream, and a stream
    once read cannot be shown again from the list).
  * Not a terminal with several files: like `cat`, the renderings one
    after the other in the order given; a file that fails prints its
    error to standard error and the rest still print, status 1 at the
    end.
  * The alternative, two new commands `doc.next`/`doc.prev` over the
    argument list, needs two catalogue rows and a key in three
    profiles; not recommended while the results document does it with
    what exists.
* **Files touched:** `crates/codeless/src/opening.rs` (`Target::End`,
  several files), `crates/codeless/src/viewer.rs` (`place` through
  `search.start`; the list), `crates/codeless/src/main.rs` (the
  `file` argument's help, `view` for several files when piped),
  `crates/codeless-core/src/commands/nav.rs` or `search.rs` (the
  list builder made reachable), tests `crates/codeless/tests/open_at.rs`
  (`+G`, `n` after `+/`), `crates/codeless/tests/file_list.rs` (new;
  harness and `ctl`), the unit tests of `opening.rs`; the help text is
  the documentation until release 2's man page.
* **Split roles:** none.
* **Points 3 → 4**: `+G` is small; the list document and the piped
  form are most of the story.
* **Model:** sonnet.

## Acceptance criteria

Revised on 2026-10-19: three criteria exist and stay as checks; `+G`,
`n` after `+/`, the list document and the piped form are the work.

- [x] `codeless +42 fixture.md` opens with the cursor on line 42
      (exists: `open_at.rs::plus_n_opens_with_the_cursor_on_line_n`).
- [x] `codeless +/needle fixture.md` opens at the first match of
      `needle`, the same line `codeless run text.search path=fixture.md
      pattern=needle mode=regex` gives first (exists:
      `plus_slash_opens_at_the_first_match`); new: `n` then moves to
      the second match and `N` back, read through `view.info` over
      `codeless ctl`.
- [x] `codeless +G fixture.md` opens with the cursor on the last line
      (`view.info`'s `cursor` is the file's line count), the same as
      opening the file and typing `G`; `fixture.md +G` is the same;
      `+G` on a directory is ignored; `+G1` and `+g` are usage errors,
      status 2.
- [x] `codeless a.md b.md`: the viewer shows `a.md`; `codeless ctl
      nav.back` lands on a `results` document (`doc.info` kind
      `results`) listing `a.md` and `b.md`; `j`, `enter` opens `b.md`;
      `nav.history` holds the list, `a.md`, `b.md`. `codeless a.md:5
      b.md` opens `a.md` at line 5 and the list's entry keeps `:5`.
      `codeless a.md -` and `codeless - b.md` are usage errors.
- [x] `codeless +/missing fixture.md` opens at the top and says the
      pattern was not found (exists:
      `plus_slash_with_no_match_opens_at_line_1_and_says_so`).
- [x] Not a terminal: `codeless a.md b.md | cat` prints `codeless
      render a.md` then `codeless render b.md`, status 0; with a
      missing file between them its error goes to standard error, the
      others print, status 1.

## As built

* `Target::End` (`+G`) in `opening.rs`; only a capital `G` alone is
  accepted, `+g`, `+GG`, `+G1` stay usage errors. `place` in
  `viewer.rs` dispatches `view.goto target=line` with no value for it.
* `+/PATTERN` goes through `search.start mode=regex direction=forward`
  and `search.accept`, then `codeless_tui::view::follow` so the view
  shows the new location; `n`/`N` continue it. No match: `search.abort`
  and the message `pattern not found: …`, the view at the top. An
  invalid pattern is still a usage error (status 2).
* `Request.files` is a list; `Request::locate` returns one `Opening`
  per file, the `+` argument on the first only. `-` among several is a
  usage error.
* codeless-core: `Session::open_list(id, entries)` (a crate API, not a
  command) over `nav.rs::jump_list`, next to the P57 builder; it makes
  the `results` document a jump. Each entry is `(text, target)`; the
  binary passes the name as written and its absolute path (a
  `:LINE[:COL]` suffix kept).
* `viewer::run` takes the list: it opens `results:args`, follows its
  first link (`doc.links`, `nav.follow`), so the history is the list,
  then the first file; a missing first file is the `nav.follow` error
  on stderr, status 1, terminal untouched. Then the usual `Viewing::open`
  and `place`.
* `main.rs::view` prints each rendering in turn when not on a terminal,
  errors on stderr, the highest status at the end; `-F` applies to one
  file only (the code path is otherwise untouched).
* Tests: `open_at.rs` (`+G`, `n`/`N` after `+/`), new `file_list.rs`,
  unit tests in `opening.rs`.
* Deviations from the criterion text. (1) `j` then `enter` does not
  open `b.md`: `enter` is `view.follow`, which follows only a link
  focused with `tab` (error 1002 `view.no_link` otherwise). The test
  uses `tab`, `tab`, `enter` after `nav.back`. `view.follow` is not
  changed (a proposal waits for Andreas). (2) After `nav.back` and
  following `b.md`, `nav.history` is the list and `b.md`: a jump from
  the middle of the history discards the entries after it, so `a.md` is
  gone. Right after the start the history is the list, then `a.md`.
* Fixtures are `.txt`: in a `.md` file consecutive lines are one
  paragraph, one line of the view, so a cursor line is not testable.

## Execution notes

* **Crates:** codeless (the parsing, the place, the list), codeless-core
  (the list builder made reachable; no new command).
* **Commands:** none new; `search.start`, `search.accept`, `view.goto`
  and the results document serve it.
* **Depends on:** none that is not built (search 1, nav 1, P57's
  results documents). tui 7's `view.goto target=result` later steps
  through the list; not needed here.
* **Model:** sonnet.
* **Points:** 4.
