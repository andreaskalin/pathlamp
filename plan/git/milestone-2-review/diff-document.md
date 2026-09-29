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

## Acceptance criteria

- [ ] `codeless run git.diff path=<fixture-file>` against a fixture
      with a known single-hunk change returns a document of kind
      `diff` with exactly one block, and added/removed line counts
      matching the fixture.
- [ ] A hunk touching a `.rs` fixture file has its added and context
      lines carry `token.*` classes matching the same lines viewed as
      an ordinary source document.
- [ ] A multi-hunk fixture change produces one block per hunk, in file
      order, with non-overlapping source ranges.
- [ ] `git.diff` on a binary fixture file returns a document reporting
      it as binary, with zero hunks, not an error; on an unchanged
      file it returns zero blocks.
- [ ] Diff content containing a raw ESC byte (a control character in a
      fixture's added line) is sanitised in the returned document,
      never passed through.

## Execution notes

* **Crates:** codeless-git, codeless-model, codeless-highlight,
  codeless-core.
* **Commands:** `git.diff` (new).
* **Depends on:** changed-files.
* **Model:** opus.
