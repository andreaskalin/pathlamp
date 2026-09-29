# Parsing incremental blame

As an implementer of a later story
I want a pure parser for `git blame --incremental` output
so that the blame view and its tests never depend on running a git
subprocess.

## Refinement

* Lives in `codeless-git` as a pure function over bytes or lines in,
  structured data out — no subprocess spawning here. Takes the exact
  text `git blame --incremental` writes to stdout and returns a stream
  of parsed entries.
* One incremental-blame block starts with a header line
  `<sha> <src-line> <result-line> <num-lines>`, optionally followed by
  metadata lines (`author`, `author-mail`, `author-time`, `author-tz`,
  `committer`, `committer-mail`, `committer-time`, `committer-tz`,
  `summary`, `previous <sha> <path>`, `filename`). A block ends where
  the next header line, or the end of input, begins.
* Git prints a commit's metadata in full only the first time it
  appears; later blocks for the same commit carry only the header
  line. The parser must remember metadata already seen by commit id
  and attach it to every later block for that id — an implementer who
  parses each block in isolation will silently lose author and time
  for repeated commits, the pitfall this story exists to catch.
* Output type: an ordered sequence of line ranges, each with the
  owning commit id, the resolved author, and the absolute committer
  timestamp (no relative formatting here — that is a rendering
  concern for the blame-view story).
* A boundary commit (root commit with no parent) is represented
  distinctly from a missing commit; the parser does not error on it.
* Malformed or truncated input (a header line with the wrong field
  count, a stream cut off mid-block) is reported as a parse error
  with enough context (byte offset or block index) to reproduce it,
  not a panic.
* Out of scope: running git, `.git-blame-ignore-revs` discovery, and
  the document/gutter shape — all in the blame-view story.

## Acceptance criteria

- [ ] Parsing a fixture with two commits, one of them repeated,
      yields full metadata (author, timestamp) attached to every
      block for the repeated commit, not just its first appearance.
- [ ] Parsing a boundary commit's block succeeds and marks it as a
      boundary, distinct from an unresolved commit id.
- [ ] A header line with a missing field returns a parse error
      identifying the offending line, not a panic.
- [ ] The parsed line ranges for a fixture cover every source line
      exactly once, with no gap and no overlap.
- [ ] Property test: for any well-formed sequence of blocks built
      from the grammar (including repeated commits), the parser's
      total line count equals the sum of each block's `num-lines`.

## Execution notes

* **Crates:** codeless-git.
* **Commands:** none.
* **Depends on:** none.
* **Model:** sonnet.
