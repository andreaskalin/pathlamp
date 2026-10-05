# Highlighting with syntect

As a reader
I want fenced code blocks highlighted with syntect and two-face's
syntax set
so that code reads with the same colour cues I get from markless and
from bat.

## Refinement

* Implement `Highlighter` using syntect 5.3.0 with the
  `default-fancy` feature (pure Rust, no Oniguruma) plus two-face's
  bundled bat syntax set (about 140 syntaxes) for language coverage
  beyond syntect's roughly 61 defaults.
* Each `SyntectHighlighter` instance owns its own syntax/theme state
  — no shared global, per the `highlighter-trait` story's rule.
* An unknown or unresolvable language falls back to plain,
  unhighlighted text (a single `text`-kind span for the whole block),
  never an error.
* two-face's embedded syntaxes carry their own licences: record its
  acknowledgement output (or equivalent licence text) in
  `THIRD-PARTY.md`.
* This story's main deliverable is the scope-to-class mapping: how
  syntect's Sublime-style scope names (e.g. `storage.type`,
  `keyword.declaration`) resolve down to the fixed `token.*`
  taxonomy from `highlighter-trait`.
* Highlighting runs synchronously here. Off-main-thread scheduling
  and viewport-first ordering are the `lazy-highlighting` story.

## Acceptance criteria

- [x] Highlighting a Rust code block through `SyntectHighlighter`
      produces `token.keyword` spans for `fn`/`let` and a
      `token.string` span for a string literal.
- [x] A code block with an unrecognised language falls back to plain
      text with no `token.*` spans.
- [x] Two `SyntectHighlighter` instances used concurrently from two
      threads produce correct, independent results, exercised by a
      concurrency test.
- [x] `THIRD-PARTY.md` lists two-face's bundled syntax licences,
      checked against two-face's own acknowledgement output.
- [x] A syntect scope not present in the mapping table degrades to
      plain text for that span rather than panicking.

## Execution notes

* **Crates:** codeless-highlight, codeless-model.
* **Commands:** none.
* **Depends on:** highlighter-trait.
* **Model:** sonnet.
