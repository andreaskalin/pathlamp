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

## Acceptance criteria

- [ ] `codeless run git.diff path=<fixture-file> --wait` against a
      fixture with a known single-hunk change returns the info of a
      `diff` document `git:diff:<absolute path>`, current afterwards,
      with exactly one `diff.hunk` block and as many `diff.added` and
      `diff.removed` blocks as the fixture has; without `path` it
      diffs the current document.
- [ ] `codeless render` of the diff of a `.rs` fixture shows the
      added, removed and context lines' code with the same token
      classes as those lines viewed as a source document, and no token
      on a marker, a `@@` line or a header line.
- [ ] A multi-hunk fixture change produces one `diff.hunk` block per
      hunk, in file order, and the pure parser gives each hunk's old
      and new start and length as the `@@` line says.
- [ ] `git.diff` on a binary fixture file returns a document with the
      one line `Binary files ... differ` and no hunk, not an error; on
      an unchanged file a document with the one notice line `no
      changes`; a staged change is shown (HEAD is the base); an
      untracked file is shown as one hunk of added lines; a renamed
      file's result carries `old_path`.
- [ ] An added line containing a raw ESC byte: `codeless render` shows
      `^[` and `doc.text` the caret form, never the byte.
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
* **Depends on:** git 1. Parallel to changed-files.
* **Model:** opus.
