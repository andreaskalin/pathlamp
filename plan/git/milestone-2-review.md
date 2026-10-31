# Milestone 2 — Review

Goal: review what changed in the working tree since the last commit —
the question a human asks every time an agent finishes a session.
List the changed files, open one as a real diff document, step
between its hunks, and see change marks in the gutter while reading
the file normally.

Phase: 5
Depends on: git/milestone-1.

Demo: after an agent has worked, `codeless ctl git.status` lists the
changed files; open one as a diff; step from hunk to hunk; open the
same file as an ordinary document and see added, changed and removed
lines marked in its gutter.

## Design notes (apply to all stories)

* The diff comes from `git diff`, parsed into hunks, and shown as a
  document of kind `diff` (named as a "later" kind in
  `docs/architecture.md`). Each hunk's added and context lines are
  highlighted with the file's own language, using the existing
  `Highlighter` trait from `codeless-highlight` — this story does not
  add a second highlighting path.
* Change marks in the gutter of the *normal* file view (not the diff
  view) show which lines are added, changed or removed relative to
  the last commit. This reuses the same `git diff` data the
  `diff-document` story parses; it does not invent a second way of
  computing changes.
* Hunk-to-hunk movement is `view.goto target=hunk
  direction=next|prev`, the same command that moves between headings,
  links and search results. The `git` namespace gains no command for
  it.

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
  jobs by git 1's question 2; the `hunk` target is in the
  "Moving between things" table already. The `diff.*` classes join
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

## Stories

* [ ] [Changed files](milestone-2-review/changed-files.md) — 3 pts
* [ ] [Diff as a document](milestone-2-review/diff-document.md) — 6 pts
* [ ] [How a diff looks](milestone-2-review/diff-look.md) — 3 pts
* [ ] [Moving between hunks](milestone-2-review/hunk-navigation.md) — 3 pts
* [ ] [Change marks in the gutter](milestone-2-review/gutter-marks.md) — 5 pts

Total: 20 pts
