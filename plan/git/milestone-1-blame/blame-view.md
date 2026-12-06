# Blame view

As a reviewer of agent-written code
I want to see who last changed each line of a file and when
so that I can tell my own edits from an agent's without leaving the
viewer.

## Refinement

* Adds `git.blame`: params `{ path }`, running `git blame
  --incremental` as a subprocess and feeding stdout through the
  blame-parser story's parser as it arrives.
* This is a job, not a synchronous command: blame on a large file can
  outlast a frame, and the incremental format is a stream by design.
  `git.blame` returns `{"job": "...", "state": "running"}` at once;
  progress and the finished document arrive as events, and `ctl
  --wait` waits for the job and prints the final document, matching
  the demo.
* The result is a document of kind `blame`: one block per source line,
  carrying the owning commit's short id, author, and absolute
  author date (git 1 question 4, P82: the author time, as git blame
  shows it). It fills in commit by commit as the job
  progresses — rendering mid-job shows lines resolved so far and
  blanks for the rest, not an error.
* Gutter text (short id, author, relative age such as "3 days ago") is
  computed from the absolute timestamp at render time, not stored in
  the document; tests pass an explicit "now" so gutter text is
  deterministic.
* Before running blame, look for `.git-blame-ignore-revs` at the
  repository root and, if present, pass
  `--ignore-revs-file=.git-blame-ignore-revs`, the convention
  `docs/research/code-intelligence.md` (section 8) credits to upstream
  git. If absent, do not pass the flag; git's own
  `blame.ignoreRevsFile` configuration, if set, still applies.
* If `git` is missing or the path is outside a working tree, the job
  finishes with error code 1004, `data.kind` `git.unavailable`.
* Out of scope: opening the commit from a blame line (`commit-show`)
  and any TUI key binding — this story is the document and command.

## Adjusted (2026-10-28, against the code)

* **What exists and is reused.**
  * The runner: commit-show's `commands/git.rs::run(call)` (a
    `codeless_git::GitCall` in, git's stdout bytes out, or the mapped
    error), over ext 1's `codeless_platform::spawn::run`. The job:
    `jobs::spawn` on the `Jobs` slot from a `register_with_context`
    handler, as `commands/sym.rs::start_index` does, with
    `Jobs::when_done` for the main-thread part; the worker checks
    `Worker::is_cancelled` between `wait_timeout` slices and kills the
    child's group when cancelled.
  * The document goes into the session with
    `Open::jump_derived(document)` (`commands/open.rs`): a jump, one
    history entry, replacing an earlier blame of the same path. The
    file's text for the builder is the open document's when the path
    is open (`Open::get`), else read as `doc.open` reads it
    (`commands/doc.rs::load`).
  * The path: `path?`, default the current document, as the
    signatures table has it (the story made it required); resolved as
    `doc.open` resolves (`commands/doc.rs::resolve`). Standard input, a
    directory or a generated document: 1003 `doc.not_a_file`.
  * The repository root for `.git-blame-ignore-revs`:
    `codeless_fs::project_root_of(path, cwd)` (the nearest ancestor
    with `.git`). The language of the file for highlighting:
    `codeless_source::detect_language(path, text)`, set with
    `Document::with_language`.
  * Highlighting: `core/src/highlight.rs::units` gets a `Blame`
    branch beside `source_unit`: one unit in the document's language
    whose line ranges are each block's last span (the code), so
    `doc.progressed` tokens land on the code and never on the gutter;
    `symbol_source` returns `None` for it (no outline, no symbols).
    The tui's `tokens::paint` then colours the code part with no
    change of its own.
  * The tui's `view.source` flag (`crates/codeless-tui/src/view.rs`,
    `kind == "source" || kind == "text"`) gains `"blame"`, so
    `view.line_numbers` numbers a blame document with the file's own
    line numbers (its blocks are the file's lines one to one).
  * The theme: `blame.id`, `blame.author`, `blame.date` in
    `codeless-theme/src/classes.rs::ELEMENT_CLASSES` and styled in
    `themes/dark.toml` and `light.toml` (the theme test requires every
    element class styled).
* **What the story got wrong or left open.**
  * "Feeding stdout through the parser as it arrives" and "fills in
    commit by commit": not in this milestone (question 5). The job
    collects the whole output, parses, builds, and the document
    appears when the job ends; `git.progressed` is not published.
  * "Gutter text computed at render time with a fixed now": the
    gutter is text in the document, with the absolute date
    (questions 3 and 4). The second criterion now compares the gutter
    text of a line against the fixture's known id, author and date.
  * The ignore-revs criterion tested an argument list; a command-level
    test cannot see the subprocess's arguments. It is now two tests:
    the pure `blame_call(path, root, ignore_revs)` in `codeless-git`
    (unit: the flag is there exactly when the file is) and a fixture
    with a reformatting commit listed in `.git-blame-ignore-revs`,
    whose lines blame to the earlier commit.
  * The last criterion mixed two things. Outside a repository the
    error comes from the job (the handler cannot know without running
    git): `--wait` prints the error, `job.status` shows `error` with
    code 1004 `git.unavailable`. A missing `git` program is the same
    code with `data.reason` `missing`, tested with an empty `PATH`.
  * Untracked file: 1001 `git.not_tracked`. The blame of a file with
    uncommitted changes blames the working tree, as git does, and such
    lines show `00000000 Not Committed Yet`.
  * Cancellation: `job.cancel` while blame runs kills the child and
    the job ends `cancelled`; no document appears.
* **Files touched:** `crates/codeless-git/src/blame.rs` (the call),
  `crates/codeless-core/src/commands/git.rs` (registration),
  `commands/git_blame.rs` (new), `core/src/highlight.rs`,
  `core/src/watch.rs` (`has_file`), `commands/doc.rs`,
  `commands/search_tree.rs`, `commands/dir.rs` (the kind lists),
  `crates/codeless-tui/src/view.rs` (one line),
  `crates/codeless-theme/src/classes.rs`, `themes/dark.toml`,
  `themes/light.toml`, `crates/codeless-core/tests/git_support/mod.rs`
  (new, the fixture repository), `tests/git_blame.rs` (new),
  `crates/codeless/tests/git_blame.rs` (new), `docs/configuration.md`
  (a "Git" section: what blame shows, `.git-blame-ignore-revs`, what
  is needed).
* **Split roles:** yes, by the sanitising trigger: git's output (author
  names) is drawn. The first agent writes the red tests, the second
  implements.
* **Points 5**, unchanged: the streaming it lost is paid back by the
  highlighting branch, the kind lists and the theme classes.
* **Model:** sonnet.

## Adjusted (2026-11-15, re-checked against the code)

* **Stale: layout does not draw the classes.** The 2026-10-28 note
  said the document's shape is "visible today". It is not:
  `crates/codeless-layout/src/fallback.rs::line_spans`, which lays out
  a `line` block of `text` spans, pushes every grapheme with the class
  `text` and only the span's `style` (coloured input, P58). A span's
  `class` is dropped, so `blame.id`, `blame.author`, `blame.date` and
  `rule` would all be drawn as plain text. This story makes
  `line_spans` use the span's class, `text` when it has none. Only the
  run's class changes; the position map does not, and a layout test
  says so (the same map with and without classes).
* **Stale: `when_done`.** As in commit-show: the document enters the
  session in a `Jobs::after` follow-up, through the runner's `start`
  that commit-show builds. The job's result is the document's info
  (`DocInfo::of`), not the document: a result is copied into
  `job.status` and every `finished` event and stays small.
* **Stale: `codeless render` of the blame document.** `codeless
  render` opens a file; it cannot show a derived document, and
  `crates/codeless/src/render.rs` is not touched. The highlighting
  criterion is restated on the tokens the job publishes. The tui needs
  no change for colour: `tokens::paint` colours cells through the
  position map, whatever the run's class.
* **The file's text is read by the worker.** Git blames the file on
  disk. The open document may be an older revision of it, so the
  worker reads the file itself (`commands/doc.rs::read`) just before
  git runs, not `Open::get`'s text; blame-parser's builder tolerates
  what still differs.
* **The highlighting branch, as the code is now.** `Unit` has
  `guarded`: the `Blame` branch of `core/src/highlight.rs::units` sets
  it for a code span longer than the threshold, as the fence branch
  does. `symbol_source` and the `scopes` flag of `run` test for
  `Source` already and need no edit.
* **The kind lists, as they are now.** `Blame` joins the generated
  kinds in `watch.rs::has_file`, `commands/open.rs::insert` (no
  `doc.opened`, so no hook runs on it), `commands/search_tree.rs::visited`,
  `commands/dir.rs` (about line 730) and
  `commands/doc.rs::markdown_of` and `has_no_outline` (no outline and
  no links parsed out of the annotated text). `Open::note_visit` and
  `user_context::is_file` list the file kinds and need nothing.
* **The call.** `git -C <the file's directory> blame --incremental
  --no-textconv [--ignore-revs-file=<absolute path>] -- <file name>`,
  with the runner's `-c core.fsmonitor=false` (question 7 of the
  milestone's notes). The ignore file is named by its absolute path,
  since `-C` is the file's directory and not the root. A reader whose
  own `blame.ignoreRevsFile` names a file the repository does not have
  gets git's failure (1000 `git.failed` with git's message), as from
  `git blame` itself.
* **The tui.** One line in `crates/codeless-tui/src/view.rs` (about
  163). `src/window_tests/oracle/view.rs` is the frozen copy the
  window's property test compares with and is not edited.
* **Where the tests live.** The ESC criterion is two tests:
  `codeless_layout::render_plain` on the session's document (core) and
  `view.render` on the virtual client
  (`crates/codeless-tui/tests/`). The empty `PATH` test is a binary
  test (`crates/codeless/tests/git_blame.rs`), since a test inside the
  process cannot change `PATH`. The fixture helper is commit-show's.
* **Known limit, not fixed here.** A tab in the code expands from the
  gutter's end column, so tab stops differ from the file's unless the
  gutter's width is a multiple of the tab width. Left as it is; a
  backlog item if it disturbs.
* **Files touched now:** `crates/codeless-git/src/blame.rs` (the
  call), `crates/codeless-layout/src/fallback.rs` and a test in
  `crates/codeless-layout/tests/`,
  `crates/codeless-core/src/commands/git.rs` (registration),
  `commands/git_blame.rs` (new), `commands/mod.rs` (one `mod` line),
  `src/highlight.rs`, `src/watch.rs`, `commands/open.rs`,
  `commands/doc.rs`, `commands/search_tree.rs`, `commands/dir.rs`,
  `crates/codeless-tui/src/view.rs`,
  `crates/codeless-theme/src/classes.rs`, `themes/dark.toml`,
  `themes/light.toml`, `crates/codeless-core/tests/git_blame.rs`,
  `crates/codeless-tui/tests/git_blame.rs`,
  `crates/codeless/tests/git_blame.rs` (new), `docs/commands.md`
  (generated), `docs/configuration.md` (the "Git" section, with what
  question 7 decides).
* **Acceptance criteria:** the first, third and last are restated and
  one is added (the classes are drawn).
* **Split roles:** yes, on two triggers now: git's output is drawn
  (sanitising), and layout is edited. The test agent writes the red
  tests, the layout test included.
* **Points 5 → 6:** the layout change and its test.
* **Model:** opus for the test agent (layout and sanitising), sonnet
  for the implementation.

## Acceptance criteria

- [x] `codeless run git.blame path=<fixture-file> --wait` returns
      the info of a document of kind `blame` whose `blocks` equals the
      fixture file's line count (restated 2026-11-15: the info, not
      the document), and `doc.list` then has it current under the
      id `git:blame:<absolute path>`; without `path` it blames the
      current document, and with none open returns 1001
      `doc.no_current`.
- [x] Each line's gutter text carries the short id, author and
      `YYYY-MM-DD` date of the fixture commit that last changed it,
      and a line edited in the working tree but not committed shows
      `00000000 Not Committed Yet`.
- [x] The tokens `Session::highlight` publishes for the blame
      document of a `.rs` fixture are those of the file opened as a
      source document, each moved to its line's code span, and none
      overlaps a gutter span (restated 2026-11-15: `codeless render`
      opens files only).
- [x] The layout of a blame line has its gutter runs in the classes
      `blame.id`, `blame.author`, `blame.date` and `rule` and its code
      in `text`, with the same position map as the same line without
      classes; a `line` block of coloured input (P58) is laid out as
      before (added 2026-11-15).
- [x] `blame_call` adds `--ignore-revs-file=.git-blame-ignore-revs`
      exactly when the file exists at the repository root; a fixture
      whose reformatting commit is listed there blames its lines to
      the commit before it.
- [x] `git.blame` on a file outside any git repository ends its job
      with error code 1004, `data.kind` `git.unavailable`, `data.reason`
      `not_a_repository` (`--wait` prints the error, `job.status` shows
      `error`); with an empty `PATH` the reason is `missing`; an
      untracked file inside a repository is 1001 `git.not_tracked`.
- [x] `job.cancel` on a running `git.blame` ends it `cancelled` and
      opens no document; `view.render` of a blame document whose
      author name contains a raw ESC byte shows `^[`, never the byte,
      and so does `codeless_layout::render_plain` of it; no
      `doc.opened` is published for a blame document (restated
      2026-11-15).

## Execution notes

* **Crates:** codeless-git, codeless-core, codeless-layout (one
  function), codeless-tui (one line), codeless-theme.
* **Commands:** `git.blame` (new).
* **Depends on:** blame-parser, commit-show (the runner).
* **Model:** sonnet.

## As built

* `codeless-git`: `blame_call(path, root, ignore_revs)` builds `blame
  --incremental --no-textconv [--ignore-revs-file=<root>/.git-blame-ignore-revs]
  -- <file name>`.
* `codeless-layout`: `fallback.rs::line_spans` draws each run in its
  span's class, `text` when it has none; the position map is unchanged.
* `codeless-core`: `commands/git_blame.rs` registers `git.blame`
  (`path?`, default the current document; `-`, a directory or a
  generated document is 1003 `doc.not_a_file`). It starts the job
  through commit-show's `git::start` in the file's directory; the
  worker reads the file just before git runs (`git::start_with`: a
  `before` step on the worker, then the build from its result and
  git's output; either may fail and ends the job with its error:
  1003 `doc.unreadable` / 1001 `doc.not_found` from the read, 1000
  `git.failed` for output the parser rejects), builds
  `blame_document`, then sets the document's `path` to its id
  `git:blame:<absolute path>` (otherwise `jump_derived` would replace
  the file's own document) and its `language` from
  `detect_language`. `Blame`
  joins the kind lists (`watch::has_file`, `dir`, `search_tree`,
  `doc::markdown_of`, `has_no_outline`) and `highlight::units` has a
  `blame_unit` over each block's last span. `doc::resolve` is
  `pub(super)` now.
* `codeless-tui`: `view.source` also for `blame`. `codeless-theme`:
  `blame.id`, `blame.author`, `blame.date` in both themes.
* `docs/configuration.md` has a "Git" section; `docs/commands.md` is
  regenerated.
* Tests added after review: `tests/git.rs`'s discovery test now lists
  `git.blame` and `git.show` (orchestrator's edit), and
  `tests/git_blame_unreadable.rs` covers an unreadable tracked file
  (1003 `doc.unreadable`, no document).
