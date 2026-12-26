# Milestone 2 — Review: notes

Working notes of [the milestone](../milestone-2-review.md): adjustment
reports against the code, review findings and milestone-end results,
moved here on 2026-11-08 so that the milestone file stays an index.
Each story file carries its own adjustments.

## Adjusted (2026-10-28, against the code)

Each story carries its own section. Git 1's milestone section holds
what is shared (where git runs, every git command a job, the runner
and its error mapping, the security notes, the fixture repository);
it is not repeated here. What applies to this milestone:

* **The design notes, corrected.**
  * `git.status` returns "a list of entries" in the story and "a
    `results` document of changed files" in the signatures table. The
    table wins: a results document `results:git.status`, built with
    `commands/search.rs::results_document` (each line linking to its
    file, as `sym.references` lines do), becomes current as a jump,
    and the job's result carries the structured `entries[]` beside the
    document's info. Enter on a line opens the file (the results
    document's links do that today, `crates/codeless/tests/
    results_enter.rs`).
  * A `diff` document "with one block per hunk and a line per diff
    line": `BlockKind` has no hunk and no nested lines under a block
    other than `children`; a new block kind is a model change (a
    contract). The shape that fits the model as it is (question 1):
    the diff document's text is git's unified diff for the file as
    printed, one `line` block per diff line, each with one span
    classed by what the line is: `diff.meta` (`diff --git`, `index`,
    `---`, `+++`), `diff.hunk` (`@@`), `diff.added`, `diff.removed`,
    `diff.context`. A hunk is the run of lines from a `diff.hunk`
    block to the next; hunk navigation and the outline work on those
    blocks. `language` is the file's, so the highlighting job colours
    the code: a `Diff` branch in `core/src/highlight.rs::units` with
    each line's range starting after its marker character.
  * "Highlighted with the file's own language": the tui's
    `tokens::paint` (`crates/codeless-tui/src/tokens.rs`) replaces a
    cell's style with the token's, so a line classed `diff.added` by
    foreground colour would lose that colour on every token. How an
    added or removed line looks is question 2; the recommended answer
    (a background tint from the theme, tokens painted over it keeping
    the background, the marker column in the line's colour) is tui
    work with a theme change, which the 8-point diff-document story
    cannot also carry: it is split into diff-document (the document
    and the command, 6) and diff-look (the theme and the painting, 3).
  * "A per-line change-status option to `codeless-layout`": the
    gutter is not layout's. Line numbers are a column of the client
    (`crates/codeless-tui/src/gutter.rs`: `width`, `numbered`, `draw`,
    outside the laid-out text; `LayoutOptions` has no gutter). Change
    marks are the same: a column the tui draws from per-line data,
    and the data comes from the core (question 4).
  * `view.goto` is registered by the tui (`crates/codeless-tui/src/
    motion.rs`, `enum Target`), not by the core; hunk-navigation
    touches the tui. At the last heading or block `view.goto` does
    nothing and returns the position; `target=result` returns 1002
    `view.no_result` at the ends. Hunks follow `result` (question 3).
  * `git.diff -- <path>` is the working tree against the index: a
    change an agent has staged is invisible, and an untracked file has
    no diff at all. Question 5.
* **What exists and is reused**, beyond git 1's: `doc.outline`'s
  kind gate (`commands/doc.rs::has_no_outline`) and the source
  document's outline-as-headings (`definitions_as_headings`), so a
  diff document can give its hunks as headings and the contents pane
  lists them with no change of its own; the tui's heading step for a
  source document goes through the outline it holds
  (`motion.rs::outline_target`, `toc.step`); `doc.reload` and the
  watcher (`core/src/watch.rs`, `doc.reloaded`) for re-diffing a file
  that changes; the highlighting job's start on open and reload
  (`tokens.rs`: "when the client holds nothing for its revision") as
  the pattern for when marks are asked; a job with a name that is no
  command (`doc.highlight` in `highlight.rs`, which ends with
  `doc.finished`) as the pattern for the marks job; the theme's
  `Style` has `bg`, and `cursor.line` is the precedent for an overlay
  that keeps a run's own style.
* **Marks for the normal view (question 4).** The gutter-marks story
  adds no command, and `git.diff` opens a diff document, which the
  normal view must not do. Recommended: the core starts a job named
  `git.marks` (no command, as `doc.highlight`) when a file document
  inside a git working tree is opened or reloaded and the option
  `git.marks` (new, default on) is set; its worker runs `git diff`
  for the file and the pure `codeless_git::diff::marks(hunks)` turns
  the hunks into `[{line, kind: added|changed|removed}]`; the result
  is kept in a `Marks` slot by path and revision and `git.finished`
  names the job; the client takes `marks` from `job.status` of that
  job and draws them. Outside a repository, without git, or with no
  change: no job or no marks, silently. Nothing is drawn for a blame
  or diff document.
* **Security notes**, beyond git 1's: file names from `git status`
  reach the terminal through `flat` (control characters replaced,
  then sanitised); the diff's text through layout. A `-z` listing
  gives names unquoted, so a name with a newline is one entry, shown
  on one row by `flat`. Running `git diff` on every open and reload is
  one more child per file shown; the option turns it off.
* **Waves.** Wave 1, in parallel worktrees: changed-files
  (`codeless-git/src/status.rs`, `commands/git_status.rs`) and
  diff-document (`codeless-git/src/diff.rs`, `commands/git_diff.rs`,
  `highlight.rs`, `commands/doc.rs`'s kind lists, the `diff.*`
  classes). Both add a registration line to `commands/git.rs` and a
  variant to `DocumentKind`'s lists: expected overlaps. Wave 2, in
  parallel: diff-look (tui `tokens.rs`, theme files), hunk-navigation
  (tui `motion.rs`, core `commands/doc.rs` outline), gutter-marks
  (`codeless-git/src/diff.rs` marks, `commands/git_marks.rs`, core
  `commands/doc.rs` open and reload hooks, `config` option, tui
  `gutter.rs`, `view.rs`). hunk-navigation and gutter-marks both edit
  `commands/doc.rs` in different functions; one rebases.
* **Split roles:** changed-files and diff-document draw git's output
  (file names, the diff): two agents each, by the sanitising trigger.
  diff-look, hunk-navigation and gutter-marks draw nothing of git's
  (fixed glyphs and colours): none.
* **Contracts.** `git.status` and `git.diff` as the tables have them,
  jobs by git 1's question 2; the `hunk` target is in
  `docs/command-signatures.md` already. The `diff.*` classes join
  the class vocabulary when they land; the `git.marks` job name and
  the option `git.marks` are documented in `docs/configuration.md`
  and the generated reference, as `doc.highlight` is, and extend no
  contract. The `diff` kind is named "later" in the kinds line.
* **Decided by Andreas on 2026-10-31: every open question below as
  recommended (the default in brackets), P82 in `docs/decisions.md`.**
  The ⚠️ human dependencies (checks on real tools) are not questions
  and stay open.
* **Open questions for Andreas** (recommended defaults in brackets):
  1. **The diff document's shape.** The unified diff as git prints
     it, one `line` block per diff line classed `diff.meta`,
     `diff.hunk`, `diff.added`, `diff.removed` or `diff.context`, a
     hunk being the lines from one `@@` block to the next; the file's
     language on the document so the code is token-highlighted; no
     change to the document model [yes]. The alternative, a hunk
     block kind with the lines as children, changes the model.
     Blocks diff-document, and so the wave after it.
  2. **How a changed line looks.** Added and removed lines get a
     background tint from the theme (`diff.added`, `diff.removed`, a
     `bg`), the marker column (`+`, `-`) that colour as foreground,
     and the tokens' colours are painted over the tint keeping the
     background (a change to the tui's `tokens::paint`, which today
     replaces the cell's style); on a terminal without colour the
     marker column still says what a line is [yes]. The alternative
     is `git diff --color`'s look: the whole line in one colour and
     no token colours on changed lines, no tui change. Blocks
     diff-look.
  3. **Hunks and the outline.** A diff document's `doc.outline` lists
     its hunks (`@@ -a,b +c,d @@ context`), so the contents pane shows
     them and `view.goto target=heading` steps between them; `target=
     hunk` is that step and returns 1002 `view.no_hunk` at the ends
     and in a document that is not a diff (the story said 1003 for
     the latter; 1002 is what `target=result` does with nothing to go
     to) [yes]. Blocks hunk-navigation.
  4. **Where the gutter marks come from.** A core job `git.marks`
     (no command), started by the core on open and reload of a file
     inside a git working tree when the option `git.marks` is on
     (default on), its result `marks[]` read by the client from
     `job.status` when `git.finished` names it; the diff-to-marks
     function pure in `codeless-git` [yes]. The alternative is the
     client calling `git.diff` itself, which opens the diff document.
     Blocks gutter-marks.
  5. **What `git.diff` compares and what `git.status` lists.**
     `git.diff` is `git diff HEAD -- <path>`: everything uncommitted,
     staged or not, since the reviewer asks what an agent changed; an
     untracked file is shown as all added, built from the file's text
     without git [yes]. `git.status` lists `git status --porcelain=v1
     -z --untracked-files=all`: staged, unstaged and untracked, each
     file on its own line (not an untracked directory as one entry)
     [yes]. Blocks changed-files and diff-document.
  None touches a contract; git 1's questions 1 and 2 do, and block
  this milestone too.
* **Points 16 → 20**: diff-document 8 → 6 + diff-look 3 new,
  hunk-navigation 2 → 3 (the outline of a diff document joins it),
  gutter-marks 3 → 5 (the core job, the option, the tui column and
  the reload path were not counted), changed-files 3 unchanged.
  Models: sonnet for changed-files, diff-look and hunk-navigation;
  opus for diff-document (the parser, the builder, the highlighting
  branch) and gutter-marks (cross-cutting: core, config, tui).

## Re-checked 2026-12-07 (against the code, before the first dispatch)

Each story file has an "Adjusted (2026-12-07, against the code)"
section. The 2026-10-28 adjustment and Andreas's answers of
2026-10-31 (questions 1 to 5, P82) stand except where this section
says one of them meets a later decision or a fact of the code; those
are asked again below (questions 6 and 7), not overturned here.

* **What changed under the milestone since 2026-10-28.** Git 1 is
  built and merged (its stories ticked; the milestone tick waits for
  Andreas's look at the demo). What git 2 reuses:
  * The runner in `crates/codeless-core/src/commands/git.rs`: `start`
    (one call, stdout to a document on the worker, a follow-up on the
    main thread that opens it with `jump_derived`), `start_with` (a
    `before` step on the worker), `directory` (where a git command
    runs, from the current document; for a document a git command
    made, where that one ran, kept in `GitDirs`), `failure` (stderr to
    1004 `git.unavailable`, 1001 `git.not_tracked`, 1001
    `git.unknown_commit`, else 1000 `git.failed`). git is found on
    `PATH` only and runs with `--no-pager -c core.quotePath=false -c
    core.fsmonitor=false -C <dir>`, `GIT_OPTIONAL_LOCKS=0`,
    `GIT_TERMINAL_PROMPT=0`, `LC_ALL=C`; each stream is cut at 64 MiB
    (`truncated: true`).
  * `codeless-git` is pure (`blame.rs`, `call.rs`, `date.rs`,
    `show.rs`); `DocumentKind::Blame` and its place in the kind lists
    (`watch::has_file`, `dir.rs`, `search_tree.rs`,
    `doc.rs::markdown_of`, `has_no_outline`) and in
    `highlight.rs::units` (`blame_unit`, over each block's last span);
    a document a git command makes has its id as its `path`.
  * Layout draws a `line` block's spans in their classes
    (`codeless-layout/src/fallback.rs::line_spans`, since blame-view).
  * The fixture repository `crates/codeless-core/tests/git_support/`
    (`Repo`), which the binary's and the tui's tests include with
    `#[path]`.
  * P86 (2026-11-15): git runs only when the reader asks, never on
    opening a file; the flags that switch off what a repository can
    make git run; 64 MiB a stream.
* **What the 2026-10-28 adjustment had wrong** (checked against the
  code and, for git, with git 2.43 in a scratch repository):
  1. *A renamed file's diff.* `git diff HEAD -- <new path>` shows the
     file as new, all lines added: the path limits the diff before
     renames are found. Git finds the rename only with both paths
     (`git diff -M HEAD -- <old> <new>`), and `git status -- <path>`
     loses it the same way. `git.diff` and the marks job now run
     `git status --porcelain=v1 -z --branch --untracked-files=all`
     for the whole work tree first and take the old path from it
     (diff-document). So diff-document uses changed-files's parser
     and comes after it; they no longer run side by side.
  2. *A deleted file.* `git.diff`'s path is canonicalised
     (`doc::resolve`), which fails for a path that no longer exists:
     a deleted file could not be diffed. Resolved leniently now.
  3. *A repository with no commit.* `git diff HEAD` fails there with
     `fatal: bad revision 'HEAD'` (1000 `git.failed`). The status
     call's `--branch` header (`## No commits yet on main`) says so,
     and every file is then shown as added.
  4. *Background colours do not exist.* Question 2's answer (a
     background tint) needs `bg` in the theme's `Style`, which the
     theme file schema rejects by design ("foreground colour only,
     never a background — an explicit, permanent rule ported from
     markless", markdown 2's themes story), and `codeless-term` writes
     no background at all. Question 7.
  5. *`tokens::paint` replaces a cell's style.* It sets only the
     foreground and the modifiers; diff-look needs no tui code.
  6. *`codeless render` of a diff document.* It opens files only (git
     1 learned the same); the criteria use the published tokens,
     `codeless_layout::render_plain` and `view.render`.
  7. *Tests that build a diff document "through `codeless_git`
     directly" in the tui.* The tui does not depend on `codeless-git`;
     its tests use the fixture repository and `git.diff --wait`.
  8. *Removed lines in the highlighting unit.* Interleaved with the
     added lines, a removed line that opens a string colours what
     follows wrongly, and the tui keeps a document's tokens by the
     offset of each chunk's first span (`tokens.rs::Held::class_at`),
     so interleaved units would hide each other. Removed lines are
     not tokenised; one unit per hunk holds its context and added
     lines.
  9. *Marks on every open.* Question 4's answer (a core job on every
     open and reload) runs git when no one asked, which P86 later
     ruled out. Question 6.
  10. *A `diff` flag "beside `source`".* `view.source` also turns on
      line numbers, which on a diff would number the diff's own
      lines. `diff` is a flag of its own; `outline_target` admits
      both.
* **Dispatch order** (at most two building worktrees on this
  machine):
  1. **changed-files** (3 pts, split roles: opus tests, sonnet
     implementation). Files: `crates/codeless-git/src/status.rs`
     (new), `call.rs`, `lib.rs`; core `commands/git.rs` (one line),
     `commands/git_status.rs` (new); tests
     `crates/codeless-core/tests/git_status.rs`, `tests/git.rs`,
     `crates/codeless/tests/git_status.rs`; `docs/configuration.md`.
     Beside it: nothing of this milestone with answer (a) to question
     7; with answer (b), the new "background colours" story
     (`codeless-theme` `style.rs`, `theme.rs`, `lib.rs`;
     `codeless-term` `sgr.rs`, `degrade.rs`, `frame.rs`;
     `codeless-tui` `style.rs`), which shares no file with it.
  1a. **status-refresh** (2 pts, sonnet, no split roles; found
     2026-12-07 by changed-files' tests), after changed-files and
     before diff-document, alone: `directory` in `commands/git.rs`
     looks up `GitDirs` for any document, so `git.status` run from
     `results:git.status` stays in its repository, and the status call
     gets `--no-ahead-behind` (`call.rs`, `status.rs`).
  2. **diff-document** (7 pts, split roles: opus tests, opus
     implementation), after changed-files has merged. Files: see the
     story; it is the widest (`codeless-git` `diff.rs`, `call.rs`,
     `show.rs`, `lib.rs`; `codeless-model`; core `git.rs`,
     `git_diff.rs`, `git_show.rs`, `doc.rs`, `dir.rs`,
     `search_tree.rs`, `watch.rs`, `highlight.rs`; the theme's class
     list and files). Nothing beside it.
  3. **diff-look** (2 pts, sonnet) beside **hunk-navigation** (3 pts,
     split roles: opus tests, sonnet implementation). diff-look: the
     two theme files, a theme test, `crates/codeless-tui/tests/
     diff_look.rs`, `docs/configuration.md`. hunk-navigation: tui
     `motion.rs`, `view.rs` (one line); core `commands/doc.rs`;
     tests `crates/codeless-core/tests/git_diff_outline.rs`,
     `crates/codeless-tui/tests/hunk_motion.rs`,
     `crates/codeless/tests/git_diff.rs`. They share no file but
     the generated `docs/commands.md`: after the second merge, run
     `cargo xtask docs` instead of merging it by hand.
  4. **gutter-marks** (6 pts, split roles: opus tests, opus
     implementation), alone, after question 6 is answered and
     hunk-navigation has merged (both edit `view.rs`; it also edits
     the theme files diff-look edits). Files: see the story; it
     touches `session.rs` (`settle`).
* **Contract edits for the orchestrator** (contracts are open below
  1.0; the orchestrator makes them and reports):
  * Before changed-files, `docs/command-signatures.md`, the
    `git.status` row: result "a job; its result the info of the
    `results` document `results:git.status` and `entries[]` (`path`,
    `status`: `added`, `modified`, `deleted`, `renamed`, `untracked`
    or `conflicted`, `old_path?` for a rename, `staged`, `unstaged`),
    and `truncated` when git's output was cut", the parameter column
    "—" unchanged.
  * Before diff-document:
    * the `git.diff` row: parameters "`path?` (default the current
      document's file; on a `diff` document, its file)"; result "a
      job; its result the info of the `diff` document
      `git:diff:<absolute path>`, `old_path` for a rename, and
      `truncated` when git's output was cut";
    * the `git.show` row: "the info of the `diff` document
      (`git:show:<id>`) and `parents`" instead of "the `text`
      document";
    * the document model: `DocumentKind::Diff` (anticipated as
      "Later: `diff`"). When diff-document merges, `docs/architecture.md`
      line 184 moves `diff` out of "Later" with "(a unified diff, one
      `line` block a diff line, classed by what the line is; git 2)".
    * When diff-look merges: the `diff.*` classes in the "Git" section
      of `docs/configuration.md`, as blame's classes are there.
  * Before hunk-navigation:
    * the `view.goto` row (line 213): "error 1002 `view.no_hunk` for
      `target=hunk` at the first or last hunk and in a document with
      none";
    * the `hunk` row of the target table (line 88): "The next or
      previous hunk (`@@` line) of a `diff` document";
    * the `doc.outline` row (line 103): "a `diff` document's headings
      are its hunks; in a diff of more than one file, the files at
      level 1 and their hunks at level 2".
  * Before gutter-marks: none of the contract files. The job name
    `git.marks`, the option `git.marks` and the "What git runs"
    paragraph are `docs/configuration.md`'s, written by the story.
* **Split roles:** changed-files, diff-document, hunk-navigation
  (git's text reaches the terminal: file names, the diff, the hunk
  headers' context in the contents pane) and gutter-marks (the
  per-turn step in `Session::settle`, the main loop). diff-look:
  none. The orchestrator also reviews gutter-marks's gating as
  security-sensitive design and runs `cargo xtask stress` before
  merging it.
* **Points 20 → 21:** diff-document 6 → 7, diff-look 3 → 2 (with
  answer (a) to question 7; with (b) 3, plus a new 5-point story),
  gutter-marks 5 → 6, changed-files 3 and hunk-navigation 3
  unchanged. No story is over 8; none is split. The totals in the
  track README (20) and in `plan/README.md` are the orchestrator's to
  change.
* **New questions for Andreas** (numbered on from the five of
  2026-10-28; recommended answer in brackets; each names what it
  blocks):
  6. **Should opening a file run git, for the change marks?**
     Background: gutter-marks (`plan/git/milestone-2-review/
     gutter-marks.md`) shows `+`, `~` and `-` beside changed lines of
     an ordinary file view. To know them, codeless runs `git diff`
     for the file. On 2026-10-31 you took "a job on every open and
     reload" (question 4, P82); on 2026-11-15 you took "git runs only
     when the reader asks, never on opening a file" (git 1's question
     7, P86), because a repository's own configuration can name a
     `filter` program that git runs on such a diff, and a directory
     from an archive or another person is not yours. The two
     answers conflict. Options: (a) marks only in a repository you
     have asked git about in this session: after a `git.status`,
     `git.diff`, `git.blame` or `git.show` there, opening or reloading
     a file in it also runs `git diff`, and files already open get
     their marks then; nothing is remembered after the session; the
     option `git.marks = false` turns marks off. Reviewing starts
     with `git.status` or `git.diff`, so the marks are there when you
     review. (b) The option `git.marks` defaults to off; turning it on
     is your consent for every repository. (c) Marks on every open,
     as decided on 2026-10-31, and the documentation's "never on
     opening a file" changes. [(a)] Blocks gutter-marks only.
     **Answered 2026-12-07:** (a), only in a repository the reader has
     asked git about this session: the recommended answer (P90 in
     `docs/decisions.md`, refining P86).
  7. **Background colours for added and removed lines?** Background:
     diff-look (`plan/git/milestone-2-review/diff-look.md`) was to
     give added and removed lines a dim green or red background, as
     GitHub and `delta` do (question 2, P82). That needs a background
     colour in themes, and the themes story of markdown 2 made
     "foreground colour only, never a background" an explicit,
     permanent rule ported from markless (a background chosen for a
     dark terminal is wrong on a light one, and it fights the
     terminal's own colours); the code holds to it in the theme, the
     tui and the terminal writer. Options: (a) keep the rule: the `+`
     or `-` cell of a changed line is a solid green or red block
     (reverse video, which is an attribute, not a background), added
     lines' code keeps its syntax colours, removed lines are drawn
     all in red without syntax colours, as `git diff --color` draws
     them; diff-look shrinks to 2 points. (b) Lift the rule: a new
     story (about 5 points) gives themes and the terminal writer
     background colours (with fallbacks down to no colour), then
     diff-look tints whole lines as planned. [(a); (b) stays possible
     later as its own theme story.] Blocks diff-look.
     **Answered 2026-12-07:** (a), keep the foreground-only rule: the
     `+` or `-` cell of a changed line is a reversed block, added
     lines keep their syntax colours, removed lines are red (P91 in
     `docs/decisions.md`).
  8. **A deleted file in the change list.** Background: `git.status`
     (changed-files) lists each changed file as a line that opens the
     file on Enter. A deleted file has nothing to open. Options: its
     line links nowhere, and `git.diff path=<that path>` shows what
     was deleted [yes]; or Enter on it opens its diff, which needs a
     results line to run a command rather than open a path (no such
     link exists today). Blocks changed-files (one criterion).
     **Answered 2026-12-07:** yes: a deleted file's line links nowhere,
     and `git.diff path=<that path>` shows what was deleted.
  9. **`git.diff` on a diff document refreshes it.** Background: a
     diff document (`git:diff:<path>`) is a snapshot; when the agent
     keeps writing, the reader wants the new diff. `doc.reload` does
     not apply to generated documents. Proposal: `git.diff` with no
     `path`, while a diff document is current, diffs its file again
     and replaces it [yes]. Blocks nothing; part of diff-document.
     **Answered 2026-12-07:** yes: `git.diff` with no `path`, while a
     diff document is current, diffs its file again and replaces it.
  10. **Change marks in markdown files.** Background: marks are drawn
      per source line. A markdown file is shown rendered, so a row
      can show several source lines and a source line can wrap to
      several rows; markdown has no line-number gutter. Proposal:
      marks in markdown too, a row marked by the source lines that
      begin on it, the strongest kind winning (`~` over `+` over
      `-`) [yes, in gutter-marks, which stays 6 points]; or source
      and text files only in this milestone, markdown later. Blocks
      gutter-marks's markdown part only.
      **Answered 2026-12-07:** yes: marks in markdown too, a row marked
      by the source lines that begin on it, the strongest kind winning;
      gutter-marks stays 6 points.
* **⚠️ Human dependencies:** none blocking. The milestone header has
  no ⚠️. Two things want Andreas's eyes, not decisions: how the diff
  looks on his chain (kitty → Eternal Terminal → zellij), which the
  milestone's demo file shows, and whether the marks column feels
  right while reading (it appears when marks arrive and the text
  shifts one or two columns).
* **Known and not this milestone's.** `spawn::resolve("git", …)` does
  not find `git.exe` on Windows (term 5's Windows stories). A diff's
  hunk is highlighted from a fresh state, so a hunk that starts
  inside a block comment is coloured wrongly. A change list of
  thousands of untracked files makes a large job result; a cap is a
  bug story if it shows in use. A diff document does not follow the
  file; question 9 is the way to refresh it.

## diff-document, verified 2026-12-08

* Split roles: opus wrote the tests (4 red commits), opus implemented.
  ci, both clippy runs, red 4 of 4, stress 10 of 10.
* One test of the red step was wrong and was fixed by the orchestrator
  in a commit of its own: the tui test's virtual screen was 8 rows, so
  the added line of git's 8-line diff was never on it; now 12 rows,
  the assertions unchanged.
* Choices of the implementation, within the story and the contracts:
  git is given the paths as `:(top,literal)<path>`, so a name with `*`
  or `:` is not a pattern; a path that does not exist and that git has
  no change for is 1001 `doc.not_found`; an untracked file's text has
  git's new-file header with the file name only, `\ No newline at end
  of file` where git would print it, and a NUL in the first 8000 bytes
  makes it a `Binary files ... differ` line; a merge commit's combined
  diff (`diff --cc`) in `git.show` is all `diff.meta` lines;
  `commands/git.rs` gained `start_calls` and a `Runner` for a job of
  several git calls, `start_with` built on them.

## diff-look, verified 2026-12-08

* ci (after `main` was merged in), both clippy runs, red 2 of 2.
* Answer (a) of question 7: markers green and red with `reverse`,
  `diff.removed` red, `diff.added`, `diff.context` and its marker
  plain (in `PLAIN_CLASSES`), `diff.hunk` cyan, `diff.meta` bold.
* The removed-line test passed already at the red commit (the old
  theme had `diff.removed` red); it stays as a guard. The agent fixed
  two mistakes in its own red tests in the green commit (the marker's
  column, `main` being a token), no earlier test was changed.
* A theme file's comment may not contain the word "background":
  `builtin_files_contain_no_background_key` reads the files as text.

## hunk-navigation, verified 2026-12-08

* Split roles: opus wrote the tests (4 red commits, 18 tests), sonnet
  implemented without editing them. ci, both clippy runs, red 4 of 4.
* Pinned by the tests where the story was open: a file heading's text
  is its repository-relative path, at its `diff --git` line; `git.diff`
  of one file has its hunks at level 1 and no file heading, `git.show`
  of several files the files at 1 and the hunks at 2; slugs as
  `codeless_markdown::outline` gives them (its `Slugger` is now `pub`
  and shared); `view.goto target=hunk` moves the cursor to the `@@`
  line and returns it; 1002 `view.no_hunk` at the ends, on a document
  that is not a diff and on a `no changes` diff, the position kept.
* Left open, untested: a `count` that runs past the last hunk from the
  middle stops at the last (`stepped`); the cursor above the first hunk
  or between two. No key is bound (the story binds none).

## gutter-marks, verified 2026-12-08

* Split roles: opus wrote the tests (7 red commits, 35 tests), opus
  implemented without editing them. ci, both clippy runs, red 7 of 7,
  stress 10 of 10.
* The gating, reviewed by the orchestrator (P90): a work tree joins
  `AskedRoots` (in memory only) in the follow-up of a git command that
  succeeded; `git_marks::sync`, one step of `Session::settle`, compares
  and starts jobs only, a file under no asked root costs nothing, and a
  job starts only when the file's own work tree is in the set; git runs
  on the job's worker only. The black-box test with a fake `git` pins
  that no git process runs before the reader asks.
* Pinned by the tests where the story was open: marks per change (a
  run of removed and added lines with no context between), not per
  hunk; `marks(hunks, lines)` takes the file's line count, at most one
  mark per line; `git.marks = false` is read at draw time; while a
  reload's job runs, no column or the new marks, never the old ones.
* A deviation kept: the mark of a changed line is drawn in a new class
  `diff.changed.marker` (yellow in dark, blue in light, reversed), and
  the column uses the three `*.marker` classes, so a mark is a solid
  cell as in a diff; the story named `diff.changed`. The code lives in
  `codeless_git::marks`, not `diff.rs`.
* The worker shares `git.diff`'s status-then-diff
  step (`git_diff::file_change`).

## Mutants, 2026-12-09 and 2026-12-10

Run on `main` at e2c92858 (in the `verify-main` worktree), `-j 2`,
`CARGO_PROFILE_DEV_DEBUG=0`, an empty `XDG_CONFIG_HOME`. The
milestone's code is the lines still in `main` that came from the
stories' own commits (49 commits, 8833 added lines; `git blame` at
HEAD). Every library crate's run named `--test-package <crate>
--test-package codeless`; codeless-core with `--features tree-sitter`
and `fs_root.rs`'s working-directory test skipped. No baseline test
failed.

| crate | found | caught | missed | unviable | timeouts |
|---|---|---|---|---|---|
| codeless-git | 157 | 125 | 19 | 13 | 0 |
| codeless-tui | 99 | 74 | 19 | 6 | 0 |
| codeless-core | 133 | 85 | 35 | 13 | 0 |
| codeless-config | 1 | 0 | 0 | 1 | 0 |

markdown, theme and model had no mutants in the diff. The config
mutant (`Options::builtin -> Default::default()`) does not build.

**Timeouts, a lesson.** codeless-git's first run (2026-12-09) gave 71
timeouts: its baseline reported "0s test", so cargo-mutants set a 20 s
timeout, too short for the `codeless` binary tests that alone catch
those mutants. Rerun on 2026-12-10 with `--timeout 600`: 52 of them
caught, 19 missed, none timed out. When a baseline's test time looks
too small, pass `--timeout` explicitly. codeless-core, stopped by a
full disk on 2026-12-09, was rerun alone on 2026-12-10.

All 73 missed read as missing tests (the lists and groups are in the
two stories). The ones that may hide a bug: `diff.rs`'s hunk counting
(`hunk_line`, `walk`), where nothing checks that a hunk ends after
its counted lines, and `git.rs`'s `AskedRoots`, whose three methods
can be replaced by constants unseen. Stories git-2-mutants-git (3) and
git-2-mutants-core (3) add the tests; the milestone is ticked after
them and Andreas's demo.

**After the two mutants stories (2026-12-10).** Both merged; no bug
found. Equivalent and left: `doc.rs` `doc.outline`'s diff arm (it is
unreachable today: release 2 story outline-of-open-document makes it
used), `git_diff.rs` `register`'s kind test, `AskedRoots::is_empty`
and `covers` (optimisations), `motion.rs` `hunk`'s `count > 0`,
`view.rs` `render_body`'s `gutter > mark_width`. The scoped tui run
also showed two survivors in `render_body`'s horizontal scroll
(`size.width - left`, `avail - frozen`, `-` to `+`): code of
2026-10-05, not git 2's; left for the tui track's next mutants run.

## Demo, 2026-12-10

Andreas ran the milestone demo on a release build of `main` 0c6682b3
(section 3 of that day's demo file): `git.status` from the prompt, the
gutter marks after it (and off and on with `git.marks`), `git.diff`
with Rust colours on added and context lines, `doc.outline`'s three
hunks, `view.goto target=hunk` both ways with 1002 at the ends, the
rename, the untracked file, `git.show id=HEAD`. All as specified. He
read `-` correctly as "lines removed above this line". Found and
decided: `git.show` has no syntax colours (show-highlighting, now in
this milestone: the tick waits for it), its dates are raw (release 2
show-readable-date), results lists are underlined edge to edge
(release 2 results-no-underline).

## Demo, 2026-12-26

Andreas ran the demo on 0.2.0, from his laptop: syntax colours per file in `git.show`, and readable dates in the commit's own zone. All as specified; the colours go well with his theme.
