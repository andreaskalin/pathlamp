# Diff as a document

As a reviewer of agent-written code
I want a changed file shown as a proper diff, highlighted like the
file itself
so that I can read what an agent changed with the same clarity I read
the file with.

## Refinement

* Adds the `git.diff` command: params `{ path }`, running
  `git diff -- <path>` (working tree against the index/HEAD) as a
  subprocess and parsing its unified-diff output into hunks.
  Synchronous, like `git.status` — an ordinary working-tree diff stays
  well inside the one-frame budget.
* Result is a document of kind `diff`. One block per hunk; each block
  carries the hunk header (old/new start line and length) and a line
  per diff line, classed `added`, `removed` or `context`. New
  document-model territory for this track, but inside the existing
  shape: blocks containing spans, every block and span with a stable
  id and a source range, as `docs/architecture.md` requires.
* Added and context lines are highlighted with the file's own
  language, reusing `codeless-highlight`'s `Highlighter` trait — the
  same token classes a normal source view uses, so a diff is not a
  second, cruder renderer. Removed lines render with the same detected
  language as the surrounding hunk, since they are the same file a
  moment earlier.
* A binary or too-large-to-diff file produces a document that says so
  instead of hunks — a normal result, not an error.
* A renamed file's diff opens under `git.diff path=<new path>`; the
  old path is in the document's metadata, matching `git.status`.
* Out of scope: moving between hunks (`hunk-navigation`) and the
  normal-view gutter marks (`gutter-marks`) — this story only builds
  and returns the document.

## Adjusted (2026-10-28, against the code)

* **What exists and is reused.** Git 1's runner, job pattern,
  `jump_derived`, the path handling of `git.blame` (`path?`, default
  the current document; 1003 for what is not a file), the language of
  a path (`codeless_source::detect_language`), `Document::from_text`
  as the base of a document of `line` blocks, the highlighting job
  (`core/src/highlight.rs::units`, with the `Blame` branch git 1
  added as the pattern), the kind lists git 1 extended
  (`watch.rs::has_file`, `commands/doc.rs`, `search_tree.rs`,
  `dir.rs`), the theme's class list and files. `codeless-highlight`
  itself is not touched: the `Highlighter` trait is used by the job,
  not by this story.
* **What the story got wrong or left open.**
  * The shape (the milestone's question 1): the unified diff text as
    git prints it, one `line` block per diff line, one span per line
    classed `diff.meta`, `diff.hunk`, `diff.added`, `diff.removed` or
    `diff.context`; no hunk block. "One block per hunk" in the
    criteria becomes "one `diff.hunk` block per hunk". Built by the
    pure `codeless_git::diff::parse(text) -> Vec<Hunk>` (each hunk's
    old and new start and length, and its lines with their kind) and
    `diff_document(path, text, hunks)`; the parser is what
    gutter-marks's `marks` consumes. The document id is
    `git:diff:<absolute path>`, kind `diff` (a new
    `DocumentKind::Diff`, anticipated), `language` the file's.
  * Synchronous: no, a job (git 1's question 2). The arguments
    (question 5): `diff --no-color --no-ext-diff HEAD -- <path>`. For
    an untracked file git prints nothing and exits 0; the worker then
    asks `git ls-files --error-unmatch -- <path>` (exit 1: not
    tracked) and builds the document from the file's own text as one
    hunk of added lines, by the pure `diff_document_added(path,
    text)`; `git diff --no-index /dev/null <path>` would do it too but
    is not portable.
  * Token highlighting: a `Diff` branch in `highlight.rs::units`, one
    unit per hunk in the document's language, each line's range
    starting after its marker character (`+`, `-`, a space); `meta`
    and `hunk` lines are not in any unit. Removed lines are in the
    unit like the others (same file, a moment earlier). How the
    tokens are drawn over an added line's colour is diff-look's.
  * "Sanitised in the returned document": layout and `doc.text`
    sanitise; the criterion now checks `codeless render` and
    `doc.text`.
  * Binary: git prints `Binary files a/x and b/x differ`; the document
    has that one `diff.meta` line and no hunk. Unchanged: a document
    with one notice line `no changes` (the results precedent), not an
    empty block list, so the reader sees why nothing is there.
  * `git.show`'s document becomes a `diff` document here, as git 1's
    design notes promise ("only the shape gets richer"): the raw
    header lines are `diff.meta`, the message lines `diff.context`,
    then the hunks as above; `parents` as before. `has_file`'s `git:`
    rule from git 1 stays.
  * A renamed file: `git diff HEAD -- <new path>` shows the rename
    header; `old_path` in the result comes from the `rename from`
    line, parsed by the same parser.
* **Files touched:** `crates/codeless-git/src/diff.rs` (new),
  `call.rs`, `show.rs`, `lib.rs`; `crates/codeless-model/src/lib.rs`
  (`DocumentKind::Diff`); `crates/codeless-core/src/commands/git.rs`
  (registration), `commands/git_diff.rs` (new), `commands/git_show.rs`
  (the richer document), `core/src/highlight.rs`, the kind lists;
  `crates/codeless-theme/src/classes.rs`, `themes/dark.toml`,
  `themes/light.toml` (the five `diff.*` classes, foreground colours
  only; diff-look restyles them); `crates/codeless-core/tests/
  git_diff.rs`, `crates/codeless/tests/git_diff.rs` (new);
  `docs/configuration.md` (the Git section).
* **Split roles:** yes, by the sanitising trigger: the diff is drawn.
* **Points 8 → 6:** the theme and the painting went to diff-look.
* **Model:** opus.

## Adjusted (2026-12-07, against the code)

The 2026-10-28 section and the decisions of P82 and P86 stand; this
holds what changed since and what was wrong.

* **What exists now and is reused.** Git 1's runner
  (`commands/git.rs`: `start`, `start_with`, `directory`, `failure`,
  `GitDirs`), `git.blame`'s path handling
  (`commands/git_blame.rs`: `path?`, `-` and directories 1003
  `doc.not_a_file`, the current document through `has_file`; the
  worker reads the file in `before`; the document's `path` is set to
  its id so that `jump_derived` does not replace the file's own
  document), the `Blame` entries of the kind lists
  (`watch::has_file`, `commands/dir.rs` about line 731,
  `commands/search_tree.rs` about 379, `commands/doc.rs::markdown_of`
  and `has_no_outline`) and of `highlight.rs::units` (`blame_unit`,
  the pattern for the `Diff` branch). Layout draws each span in its
  class since blame-view (`codeless-layout/src/fallback.rs::line_spans`),
  so classed spans need no layout change. changed-files's status
  parser (`codeless_git::status`), which this story now uses.
* **Wrong in the 2026-10-28 section (checked with git 2.43):**
  1. *"`git diff HEAD -- <new path>` shows the rename header."* It
     does not: the path limits the diff before renames are found, so
     a renamed file shows as a new file, all lines added. Git finds
     the rename only with both paths given: `git diff -M HEAD -- <old>
     <new>`. The old path comes from the status of the work tree.
  2. *A deleted file.* `doc::resolve` canonicalises, so `git.diff
     path=<deleted file>` fails with 1001 `doc.not_found` before git
     runs. A path that no longer exists is resolved leniently here
     (its directory canonicalised, the name kept), and git is asked.
  3. *A repository with no commit.* `git diff HEAD` fails with
     `fatal: bad revision 'HEAD'`, which `failure` turns into 1000
     `git.failed`. With `HEAD` unborn every file is new.
  4. *"`git ls-files --error-unmatch` for an untracked file."* Not
     needed with (1)–(3) solved by one status call first.
* **The job, as it now runs.** Two git calls on the worker, in
  order: `status --porcelain=v1 -z --branch --untracked-files=all`
  in the file's directory (the whole work tree, since a rename's old
  path may be anywhere), parsed with changed-files's parser; then by
  the file's entry:
  * untracked (`??`), or any file while `HEAD` is unborn: no second
    call; the document is the file's text as one hunk of added lines
    (`diff_document_added`);
  * renamed (`R`): `diff --no-color --no-ext-diff --no-textconv -M
    HEAD -- <old> <new>`; the result's `old_path` is the entry's;
  * anything else, a deleted file included: the same call with the
    one path; empty output is the `no changes` document.
  The runner today runs one call per job. `commands/git.rs` gains the
  way to run a second call from the worker (making `run` usable from
  `build`, or a `start_with` whose `build` is given a runner); the
  error mapping is shared. `--no-textconv` is added to 2026-10-28's
  arguments (P86: everything a flag can switch off is).
* **The shape, made precise.** Each diff line is one `line` block.
  A line of a hunk has two `text` spans covering it: its marker
  (`+`, `-` or a space) classed `diff.added.marker`,
  `diff.removed.marker` or `diff.context.marker`, then its code
  classed `diff.added`, `diff.removed` or `diff.context` (empty on an
  empty line, as blame's last span). A header line (`diff --git`,
  `index`, `---`, `+++`, `rename from`, `new file mode`, `Binary
  files ...`, git's `\ No newline at end of file`) is one span
  classed `diff.meta`; an `@@` line one span classed `diff.hunk`.
  The split lets diff-look style a marker apart from the code, and
  lets the highlighting unit take each line's last span, as
  `blame_unit` does. The eight classes join `ELEMENT_CLASSES` and both
  theme files here, foreground only (diff-look restyles them).
* **Highlighting.** The 2026-10-28 section put removed lines in the
  unit "like the others". Mixed into one stream with the added lines,
  a removed line that opens a string or a comment colours the added
  lines after it wrongly, and the tui keeps the token spans of a
  document by the offset of each chunk's first span
  (`codeless-tui/src/tokens.rs::Held::class_at`), so two units whose
  lines interleave would hide each other's tokens. So: one unit per
  hunk, of its context and added lines (the new file's lines, in
  order); removed lines are in no unit and are drawn in their
  class's colour, as `git diff --color` draws them. This holds
  whatever question 7 of the notes' re-check (how a changed line
  looks) decides: tokens on removed lines would need a unit of their
  own whose lines interleave with the new side's, and so a change to
  `class_at`; that is a backlog item if it is missed. A hunk that
  starts inside a multi-line comment or string is coloured from a
  fresh state: a known limit, as for a fence.
* **The criteria that used `codeless render`.** `codeless render`
  opens files only (git 1 learned this, blame-view's 2026-11-15
  section). The token criterion is now on the tokens the highlighting
  job publishes (`doc.progressed`, as blame-view's test does), the
  ESC criterion on `codeless_layout::render_plain` of the session's
  document, `doc.text` and `view.render` on the virtual client.
* **`git.show`.** Its output can hold many files: the parser returns
  the file sections (`diff --git` to the next), each with its header
  lines and hunks; `git.diff`'s output is one section (two paths for
  a rename, still one section). The commit header and message lines
  before the first section are `diff.meta` and `diff.context` (one
  span each, no marker). The kind becomes `diff`, the id stays
  `git:show:<id>`, `parents` and `truncated` as before. The existing
  tests that say `text` (`crates/codeless-core/tests/git_show.rs`,
  `crates/codeless/tests/git_show.rs`) are changed in the red commit.
* **`git.diff` with no path on a diff document** diffs that
  document's file again (its id is `git:diff:<absolute path>`): the
  way to refresh a diff after the agent wrote more (question 9 of the
  notes' re-check). On any other generated document it is 1003
  `doc.not_a_file`, as `git.blame`.
* **The kind lists.** `Diff` joins `has_file`'s generated kinds (its
  `git:` rule covers the path already), `dir.rs`, `search_tree.rs`,
  `markdown_of` and `has_no_outline` (hunk-navigation replaces the
  last with an outline of hunks). The tui's `view.source` does not
  gain `diff`: line numbers would number the diff's own lines, not
  the file's; hunk-navigation adds a `diff` flag.
* **Files touched now:** `crates/codeless-git/src/diff.rs` (new:
  `parse`, `Hunk`, the file sections, `diff_document`,
  `diff_document_added`), `call.rs` (`diff_call`), `show.rs` (the
  commit header and message as diff lines), `lib.rs`;
  `crates/codeless-model/src/lib.rs` (`DocumentKind::Diff`);
  `crates/codeless-core/src/commands/git.rs` (the second call, one
  registration line), `commands/git_diff.rs` (new),
  `commands/git_show.rs`, `commands/doc.rs` (`has_no_outline`,
  `markdown_of`, a lenient resolve for a deleted path),
  `commands/dir.rs`, `commands/search_tree.rs`, `watch.rs`,
  `highlight.rs`; `crates/codeless-theme/src/classes.rs`,
  `themes/dark.toml`, `themes/light.toml`; tests
  `crates/codeless-git/tests/diff.rs`,
  `crates/codeless-core/tests/git_diff.rs`,
  `crates/codeless-core/tests/git_show.rs`,
  `crates/codeless-core/tests/git.rs` (discovery),
  `crates/codeless/tests/git_diff.rs`, `git_show.rs`,
  `crates/codeless-tui/tests/git_diff.rs` (the ESC on screen);
  `docs/configuration.md` (the Git section); `docs/commands.md`
  regenerated.
* **Split roles: yes.** The diff's text is drawn (the sanitising
  trigger): opus writes the tests, the orchestrator checks them red,
  opus implements without editing them.
* **Points 6 → 7:** the status call first and the second call in a
  job, the rename, deleted and unborn cases, the marker spans and the
  multi-file parse of `git.show` were not counted. Not over 8; not
  split (`git.show` as a diff shares the parser and the builder, and
  a story of its own would edit the same files after this one).
* **Model:** opus (tests and implementation).
* Question 9 answered 2026-12-07: yes, `git.diff` with no `path`, on a
  diff document, diffs its file again and replaces it. The story is
  no longer waiting for the answer.

## Acceptance criteria

- [ ] `codeless run git.diff path=<fixture-file> --wait` against a
      fixture with a known single-hunk change returns the info of a
      `diff` document `git:diff:<absolute path>`, current afterwards,
      with exactly one `diff.hunk` block and as many `diff.added` and
      `diff.removed` blocks as the fixture has (corrected 2026-12-07:
      a hunk line's block is the span of its marker, classed
      `diff.added.marker` and so on, then the span of its code,
      classed `diff.added`, `diff.removed` or `diff.context`); without
      `path` it diffs the current document, and on a diff document
      that document's file again.
- [ ] The tokens the highlighting job publishes for the diff of a
      `.rs` fixture put on the added and context lines' code the same
      token classes as those lines have in the file opened as a
      source document, and no token on a removed line, a marker, a
      `@@` line or a header line (corrected 2026-12-07: `codeless
      render` opens files only; removed lines are not tokenised, see
      Adjusted 2026-12-07).
- [ ] A multi-hunk fixture change produces one `diff.hunk` block per
      hunk, in file order, and the pure parser gives each hunk's old
      and new start and length as the `@@` line says.
- [ ] `git.diff` on a binary fixture file returns a document with the
      one line `Binary files ... differ` and no hunk, not an error; on
      an unchanged file a document with the one notice line `no
      changes`; a staged change is shown (HEAD is the base); an
      untracked file is shown as one hunk of added lines; a renamed
      file's result carries `old_path`. Added 2026-12-07: a renamed
      file (`git mv`, then one line edited) shows the `rename from`
      and `rename to` header and a hunk of that one line, not the
      whole file as added; a deleted file (the path no longer exists)
      shows one hunk of removed lines; in a repository with no commit,
      a file is shown as one hunk of added lines, not an error.
- [ ] An added line containing a raw ESC byte:
      `codeless_layout::render_plain` of the session's document and
      `view.render` on the virtual client show `^[`, and `doc.text`
      the caret form, never the byte (corrected 2026-12-07:
      `codeless render` opens files only).
- [ ] `git.show` of a fixture commit now returns a `diff` document
      whose header and message lines are `diff.meta` and
      `diff.context` and whose hunks are classed as above; `parents`
      is unchanged.
- [ ] Property test: for any generated hunk list, formatted as a
      unified diff, the parser returns the same hunks, and the
      document's `diff.hunk` blocks are as many as the hunks.

## Execution notes

* **Crates:** codeless-git, codeless-model (one variant),
  codeless-core, codeless-theme.
* **Commands:** `git.diff` (new); `git.show`'s document gets the
  `diff` kind.
* **Depends on:** git 1; changed-files (its status parser), since
  2026-12-07.
* **Model:** opus; split roles (opus tests, opus implementation).
