# Release milestone 2 — notes

Working notes: review findings and adjustment reports, beside the
story files.

## Refactoring review (Antigravity, 2026-12-05)

An external review of the workspace, 21 suggestions, read and checked
against the code by the orchestrator. Andreas asked for stories for
those to do in the near term.

**Taken, as release 2 stories:** the after-steps a key skips
(key-turn-settle: `feed_key` and `key_timeout` do not run `follow_up`
and `grow`, confirmed); table borders measured without the builder's
width options (table-ambiguous-width, confirmed); the quadratic scan
for a paste's end (paste-scan-linear, confirmed); seven hand-written
unsafe-character lists (sanitise-line, confirmed; the toc and history
lists are tui 12's pane-rows); the two `PATH` lookups (platform-which,
both safe today, in separate code); small duplicates in rpc, command,
term and xtask (small-duplicates-2; `scripts::binary` lacks `.exe` on
Windows).

**Not taken:**

* Remove the frozen oracle of the window tests (suggestion 1). The
  oracle is frozen on purpose: it is an independent whole-document
  implementation the windowed view must agree with. Testing the live
  view in whole-document mode would test it against itself. It stays
  until windowing has been stable for a long time.
* The large decompositions (`view.rs`, `commands/doc.rs`, `Open`,
  `prompt.rs`, `selection.rs`, `sym.rs`) and the key-context
  reconciliation: real, but large and without a bug behind them; done
  piecewise when a story next works in those files (backlog,
  Internals).
* One language and extension table for source, highlight and fs:
  confirmed drift (`mts`, `hxx`, `ksh`, `mk` known to source only;
  `vue`, `nix`, `proto`, `tf` to fs only), with little effect on
  reading; backlog, before the next language is added.
* Performance items without a measurement (`nav.follow` parsing
  twice, `link_code`'s linear search, layout's `assemble`, the keymap
  lint, re-parsing the built-in themes): backlog, measured first.
* The error-mapping helper is already a backlog entry ("One
  file-access error helper").

## Temp directories in tests (2026-12-09)

The convention for the five stories split from
[test-temp-dirs](test-temp-dirs.md): [temp-dirs-core](temp-dirs-core.md),
[temp-dirs-tui](temp-dirs-tui.md),
[temp-dirs-binary](temp-dirs-binary.md),
[temp-dirs-rest](temp-dirs-rest.md) and
[temp-dirs-guard](temp-dirs-guard.md).

**The survey (2026-12-09).** About 298 source files in 15 crates build
a temp path by hand, as
`std::env::temp_dir().join(format!("codeless-...-{pid}-{n}"))`, and
nothing removes it: `codeless-core` about 85 files (tests and `src`),
`codeless-tui` about 84, the `codeless` binary crate about 75 (tests
with `tests/common`, and `src/opening.rs`), the smaller crates
(`codeless-fs`, `-platform`, `-index`, `-rpc`, `-term`, `-ptytest`,
`-ext`, `-search`) about 45, xtask about 15. The tests run with plain
`cargo test --workspace`: one process per test binary, the tests of a
binary as threads in it.

**The convention.**

* **One helper: `tempfile`.** It is already in `Cargo.lock` and
  recorded in `THIRD-PARTY.md` (MIT OR Apache-2.0). It becomes a
  workspace dependency, taken as a dev-dependency by each crate whose
  tests need it; `cargo deny check` is run after the change. No helper
  of our own beside it.
* **A test holds a `tempfile::TempDir`,** made by
  `tempfile::Builder::new().prefix("codeless-<test-name>-").tempdir()`.
  The directory is removed when the handle is dropped: after a pass,
  after a panic (the unwind drops it), and after each case of a
  property test, when the handle is made inside the case.
* **A helper that returned a `PathBuf` returns the `TempDir`.** Callers
  use `.path()` and keep the handle alive as long as they use the
  directory. A handle dropped too early (`tempdir().path().to_owned()`)
  removes the directory at once: bind it to a name.
* **A process-wide static fixture** (a `static`, `OnceLock` or
  `LazyLock`, shared by the tests of one binary; about five test
  files) is never dropped, so a `TempDir` in it would leak. It goes
  under `env!("CARGO_TARGET_TMPDIR")` with a fixed name per test
  binary: built in a sibling temp directory there, then renamed into
  place, so that two processes building it at once are safe (the
  loser of the rename removes its own copy and uses the winner's).
  It is overwritten in place run after run and removed by
  `cargo clean`. Cargo sets `CARGO_TARGET_TMPDIR` for integration
  tests only; a unit test in `src` uses a `TempDir` per test.
* **Production uses of the temp directory stay:** the socket-directory
  fallback `/tmp/codeless-<uid>` when `XDG_RUNTIME_DIR` is not set,
  and xtask's runtime directories that already clean up after
  themselves.
* **A name is never `codeless-<digits>`:** that is the socket
  directory of running viewers, which the clean-up of 2026-12-08
  spared by that pattern. The prefix always has a test name in it.

**Red commits.** The four conversion stories (core, tui, binary, rest)
change no behaviour: `cargo xtask red --allow-none`. The guard story
has real red commits.

**Learned in the conversions (2026-12-09).** A background job,
watcher or child that writes into the directory must have finished
before the `TempDir` drops, or it recreates the directory. A directory
made unreadable gets its mode back in a drop guard. A `TempDir` that
holds a Unix socket gets a short prefix `cl-<2-4 letters>-` (macOS's
path limit). `fresh_home()` in the binary crate's tests stays a path,
under `CARGO_TARGET_TMPDIR`, because the processes it is given to can
outlive any handle. A static fixture that is changed after it is
built has a per-process name and sweeps its day-old siblings.

**Order.** The workspace entry for `tempfile` was added to the root
`Cargo.toml` with this split, so core, tui, binary and rest are
independent and run in any order; temp-dirs-guard last, when the four
are merged.

## record-selection plan (2026-12-12)

An opus agent read the code for [record-selection](record-selection.md)
and proposed the plan below; the orchestrator took its defaults and
split the story ([record-cursor](record-cursor.md) first, 4 points;
record-selection, 5 points).

**Findings.**

* F1: a selection is one source range (`Selection{anchor, free}` in
  `crates/codeless-tui/src/selection.rs`; `sel.get` → `range`,
  `sel.set` takes one, `drag_range` returns one). A label shows the
  header row's source, so labels cannot share a one-range selection
  with values: hence "values only".
* F2: in the header's record a label and its value map to the same
  header cells; the record's `PositionMap` maps those offsets to two
  cells and `to_cell` returns whichever sorts first, which can be the
  label. The tui looks offsets up among value-side cells only (one
  `table.border` run per record line; the value starts one cell after
  it). No layout change.
* F3: a wrapped field's continuation line has `Line::source` the empty
  range at the cell's end; its units are right. Line mode in the
  record uses units, not `Line::source`, and not `DocView::row_source_in`
  (which widens to the whole `| … |` source line).
* F4: the record view is drawn from its first line always; a tall
  record cannot be seen whole: [record-view-scroll](../milestone-6-left-from-0-3/record-view-scroll.md).
* F5: `wanted()` in `selection.rs` (around line 826) pushes one
  context, `cursor` > `select` > `record`; after a drag `j` falls
  through to `document`'s `view.scroll`: hence `record` under
  `select`.
* F6: `record_row()` lays out the record at every call: cache it.

**Fixture** for both stories, at 40 columns:
`intro\n\n| name | city | age |\n|---|---|---|\n| Alice | Stockholm | 42 |\n| Bob | Oslo | 7 |\n\ntail\n`.
Record lines `name │ Alice` and so on; the value column is 7. Helpers
to copy: cell masks via `front_end().style_at` (`tests/selection.rs`),
`copied()` and the `clip.copy` stand-in (`tests/yank.rs`),
`dispatched()` (`tests/record_review.rs`).

**Tests, record-cursor** (`crates/codeless-tui/tests/record_cursor.rs`):
the cursor turned on stands on `Alice`'s first character, overlay on
that cell only; in the header's record on the value, col 7, not col
0; `l` at a value's end lands on the next value's first character, `h`
back, `0`/`$` stay in the value; no motion leaves the record (`l w e j
$ 5j` on the last value character, `k` on the first line); motions
stop at the last record line drawn (a short area); a row step while
the cursor is on puts it on the new record's first value; record view
off keeps the cursor's character.

**Tests, record-selection** (`crates/codeless-tui/tests/record_selection.rs`,
`record_selection_property.rs`, and beside the existing
`mouse_drag_range.rs`, `mouse_select_pins.rs`): a char selection inside
one value (`Stoc`: painted, `sel.get`, `sel.yank`), and against the
reading direction; `x v j v l l y` in vi copies `Sto` and dispatches
`view.goto`, not `view.scroll`; across two values `ice\nStock`, across
three `ce\nStockholm\n4`, an empty value between as an empty line, a
wrapped value one piece; `sel.set` from the header into the row paints
and yields values only; `V j` gives `Alice\nStockholm`; a line
selection on a wrapped field's second line is that line only; drags
between values, from a label or the separator (nearest value
character), in the header's record, and painting; a drag onto the
status line ends at the last value character; record view off or on,
a row step (`view.record_step`, `view.scroll unit=half_page`) and `j`
after a drag clear the selection; a motion within the row keeps it.
Property: tables of 1-5 columns, 1-4 rows (plain words, empty cells,
`é`, `日`, long cells that wrap), width 20-60, any row including the
header, a selection by keys or by a drag: range inside the row's
source, only value cells painted, text per field in order joined by
`\n`, never a `|`.

## implicit-links-relayout-cost measuring (2026-12-12)

The measuring agent's numbers and routes are in the story's
Refinement. One more cost it found, not a story yet: a far jump in a
document of giant paragraphs (`view.goto target=percent value=80` on
the 50 000-line file) takes 1.8-1.9 s debug, 275 ms release, because it
measures the 157 paragraphs above (global line numbers). The height
pass bound of implicit-links-relayout-cost does not change that; a
story if it still shows after that one.

## Known, not yet a story (moved from HANDOFF.md, 2026-12-12)

* The `multiplexer-smoke` job's `zellij_pane_shows_keys_resize_clipboard_and_quit`
  (`crates/pathlamp/tests/mux_smoke.rs:93`): "timed out waiting for the
  zellij pane: the document; last seen: There is no active session!"
  in GitHub run 49486903909 (2026-12-15); the job passed in run
  49359144239. Failed again 2026-12-16 (run 49749590908): now
  [mux-smoke-zellij-flaky](mux-smoke-zellij-flaky.md).
* The paste budget tests (`crates/codeless-tui/tests/paste_search_budget.rs`,
  1.5 s) went over in 21 of 120 runs with 24 test binaries at once
  (2026-12-12); never under `xtask ci` or stress. A real failure there:
  a bug story.
* A far jump in a document of giant paragraphs (section above,
  "implicit-links-relayout-cost measuring").
* macOS, unconfirmed: notify's kqueue may miss an in-place write.
* Failed once under load; a second failure is a bug story:
  `crates/codeless/tests/serve.rs`
  `sigterm_ends_the_server_whose_socket_file_was_replaced_and_leaves_the_replacement`
  (2026-12-07), `crates/codeless-tui/tests/git_marks.rs`
  `after_a_reload_the_old_revision_s_marks_are_never_drawn` (2026-12-08),
  `crates/pathlamp-tui/tests/search_keystroke_budget.rs` (440 ms against
  its debug budget at load average 22, in layout-ceiling-arm64's first
  `cargo xtask ci`, 2026-12-13; passed on the rerun; failed again on
  GitHub the same day: now the story search-budget-on-runners),
  `crates/pathlamp/tests/send_ui.rs` (its scratch directory `cl-sui-…`
  left in the temp directory: the temp check failed the
  `linux-no-tree-sitter` job of GitHub run 49125717616, 2026-12-13);
  an unnamed leftover in the temp directory in the orchestrator's first
  verification of build-disk-size, 2026-12-13 (its log was lost; the
  rerun passed): if the temp check fails again, name the entry and make
  it a bug story (send_ui's is the suspect);
  `crates/pathlamp-core/tests/search_headings.rs` `smart_case_applies`
  (line 103: `notes` did not find the heading `Notes`; job
  `linux-arm64`, GitHub run 49135560690, 2026-12-13; passed on arm64
  in every earlier run);
  `crates/pathlamp/src/viewer.rs`
  `viewer::tests::a_panic_on_the_main_thread_removes_the_socket_file`
  (an agent's `cargo xtask ci` in code 6's outline-by-offset worktree,
  2026-12-14, with another `xtask ci` running beside it; passed on the
  rerun).
* `crates/pathlamp-tui/tests/format_budget.rs`
  `formatting_a_one_line_file_at_the_cap_stays_within_the_budget`:
  400.3 ms against its 400 ms debug bound at load average 26 (an
  agent's `xtask ci` beside `main`'s, 2026-12-14); passed on the rerun.
  It measured at a 128 KiB cap; it now measures at the default, 64 KiB.

## Single failures under load, 2026-12-16

* `crates/pathlamp-platform/src/ipc.rs`
  `ipc::imp::tests::without_flock_a_stale_socket_is_replaced_as_a_connect_says`
  (`assert!(!live_with(&path, no_flock).unwrap())`: a dropped
  listener's socket judged live): once, in `cargo xtask red` of term 5
  windows-pipe's commit abcb613e beside a mutants run and a `ci
  --affected` (load about 25). 200 of 200 passed rerun alone. If it
  fails again it becomes a bug story; the suspect is the connect
  probe's treatment of a slow or interrupted connect as live.

## The day's review, 2026-12-16 (opus, a525e8c9..785ead85)

No serious defect. Findings filed: kill-group-eperm-bounded (EPERM
taken as gone on Linux could block `kill_group` forever: from term 5
macos-kill-group), term 5 tty-select-macos-only (`select()` limits
the terminal's descriptor to 1024 on Linux; a `cfg(unix)` test in
pathlamp-fs), term 5 windows-server-check-message (an elevated server
of one's own is called another user's; the check trusts a process
id). Read and found sound: the Windows pipe's overlapped I/O and
handles, the exit error line, reload-unchanged-quiet's flag,
socket-at-lock-file-macos, unwatched-on-macos, format-xml-claimed,
longest_line_len. Noted, not filed: another local user can take
session names first under the predictable pipe prefix on Windows
(bind moves on to `NAME-2`; the client refuses their pipes), as the
docs say.

## Weekly stress, 2026-12-16

`cargo xtask stress` on `main` at 4a618685 (every merge of the day up
to term 5 macos's local parts),
10 of 10 runs passed, pinned to one CPU, 2 h 13 min (10:20-12:34,
beside a mutants run). Next weekly run due 2026-12-23.

## The day's review, 2026-12-23 (opus, the ten merges of 2026-12-22)

Nothing to revert. Findings filed: code-wrap-cell-cost (new: code blocks
lay out 1.6 to 1.75 times slower since code-wrap-joined-cluster),
code-prepended-marks, table-bars-ambiguous-wide and rule-in-container
(older), map-compact-oracle-code (tests only). Found sound:
long-line-not-ascii-heights (counted heights against the real layout over
about 48 million rows; `line_units` against `graphemes` for every
character up to U+E0FFF beside 28 others), tags-hostile-on-runners (36,000
random patterns, the same answers as before), and the test-only changes
(read). Noted, not filed: a 2 MiB line of only prepended marks or only ZWJ
emoji may be up to 1.8 times slower to count (single, noisy runs);
`wait_git` in `pane_close_place_marks.rs` now asks for the job list, so
that test no longer shows that a finished job wakes the loop, which
`toc_code.rs` and `token_colours.rs` do for their jobs.

## Weekly stress, 2026-12-23

`cargo xtask stress` on `main` at f7a763b0, the first in the incus
container (kernel 7.0.0-56, rustc 1.98.1): 10 of 10 runs passed, pinned
to one CPU, 2 h 57 min (06:32-09:29 UTC; an agent's probes ran beside it
for the first quarter of an hour). Next weekly run due 2026-12-30.

## Review of 2026-12-23's layout merges (opus, the same day)

code-prepended-marks, code-wrap-cell-cost, rule-in-container and
align-joined-marks, against the layout before them. Without joining marks
about 9 million random layouts were the same but for rules in containers
and text after `&fjlig;`. No panic, no uneven frame, no wrong height; cost
linear on 36 hostile inputs; the early answer of `joins` right for the whole
table. One regression (a link with decomposed accents in alt text) and a gap
in the tests, both in align-older-losses; a list's indent with wide
ambiguous characters (older), in table-bars-ambiguous-wide.

## Milestone end (2026-12-26)

* **Closed at Andreas's wish** ("for clean bookkeeping"), after 0.2.0 was
  published. The 25 stories still open here went to release 4 (installing)
  and release 5 (after 0.2.0), one of release 3 to release 4, and six of
  term 5 to term 6. None of them is done.
* **Demo:** `cargo install pathlamp` of 0.2.0, checked in the publish run.
  Release 3's demo is what the zellij smoke test in CI does (copy, keys,
  resize), not tried by hand on a fresh configuration. Term 5's three
  commands were run: plain through a pipe and with `TERM=dumb`; mono, ASCII
  and no OSC with `TERM=vt100` in an environment without `COLORTERM`
  (`COLORTERM=truecolor` beats `TERM` for colour, on purpose).
* **Not done:** no `cargo mutants` run over the milestone's changed code as a
  whole, nor over term 5's Windows stories.
