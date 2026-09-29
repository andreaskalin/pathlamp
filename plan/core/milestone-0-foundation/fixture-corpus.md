# Fixture corpus

As an implementer of a later story
I want a shared corpus of tricky text and source fixtures
so that text handling, sanitising and layout stories can all test
against the same hard cases instead of each inventing their own.

## Refinement

* A `fixtures/` directory at the repository root, not inside any one
  crate, since text, model and later layout and highlight stories all
  read from it.
* Fixtures cover: nested lists, wide tables, long unbreakable words,
  emoji (including ZWJ sequences and VS16, per the pitfalls in
  `docs/research/terminal-compatibility.md`, section 8), CJK text,
  combining characters, CRLF line endings, invalid UTF-8 byte
  sequences, and a hostile file containing raw escape sequences and
  bidi override characters, for `sanitise` to be tested against.
* A generator (a small script or `xtask` sub-task) that produces a
  very large text file on demand, rather than committing a large
  binary blob to the repository.
* This project's own `prompt.md` and `idea-review.md` are included as
  realistic markdown samples, alongside the synthetic cases.
* Each fixture's origin and licence is recorded in a manifest file
  (for example `fixtures/MANIFEST.md` or a line in `THIRD-PARTY.md`),
  so a fixture copied from elsewhere does not silently violate the
  licence policy from the previous story.
* Fixtures are data, not code: no fixture is executable, and none is
  loaded automatically by anything outside a test.
* Out of scope: any assertions about how these fixtures render; this
  story only creates and catalogues them.

## Acceptance criteria

- [x] `fixtures/` exists with at least one file for each category
      named in the refinement (nested lists, wide tables, long words,
      emoji, CJK, combining characters, CRLF, invalid UTF-8, hostile
      escape/bidi content).
- [x] Every file under `fixtures/` has a corresponding entry in the
      manifest, verified by a test that lists the directory and checks
      each path is mentioned.
- [x] The large-file generator produces a file of a configurable size
      (verified by running it for a small size in a test and checking
      the byte count) without committing that file to the repository.
- [x] `prompt.md` and `idea-review.md` are present under `fixtures/`
      (as copies or symlinks) and are non-empty.
- [x] `cargo deny check` and the manifest check both still pass after
      the fixtures are added (no fixture introduces an undeclared
      licence).

## Execution notes

* **Crates:** none (repository-level `fixtures/`; the generator may
  live in xtask).
* **Commands:** none.
* **Depends on:** workspace-scaffold.
* **Model:** haiku.
