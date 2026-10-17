# Milestone 4 — Implicit links

Goal: file names and `path:line` references in prose and inline code
become links, as they do in an agent's output. This is what makes
codeless useful for reading agent transcripts and commit messages
directly, not just hand-authored markdown with explicit links.

Phase: 4
Depends on: nav/milestone-2.

Demo: a markdown file mentioning `docs/architecture.md:40` and
`command-api.md`; `codeless run doc.links` lists both as
`implicit-path` links, and a name that matches no file is not listed.
```
codeless run doc.links path=notes.md | jq -r '.links[] | select(.kind == "implicit-path") | .target'
```

## Design notes (apply to all stories)

* Candidates come from the model's text and inline-code spans, not
  from raw text.
* Surrounding punctuation, brackets and backticks are stripped before
  matching.
* A candidate becomes a link only after verification against the
  filesystem. Verification can be switched off for slow filesystems.
* Bare file names resolve by suffix match against the walked file
  list. More than one match gives a picker, as a `results` document.
* Detection is lazy: visible blocks first.

Adjusted 2026-10-14 against the code (each story has an "Adjusted"
section): verification runs as a job, `doc.implicit_links`, in a
session with a loop, and in the calling thread under `codeless run`,
so there is no per-frame budget and no viewport order; the found
links are kept per document and revision, as symbols are; a bare
name with several matches is a link, and following it opens the
`results` document; `doc.links` says `complete` (contract, for
Andreas); the option is `nav.implicit_links`.

## Stories

* [x] [Paths in prose](milestone-4-implicit-links/path-detection.md) — 5 pts
* [x] [Line and column suffixes](milestone-4-implicit-links/line-suffixes.md) — 3 pts
* [x] [Bare file names](milestone-4-implicit-links/basename-resolution.md) — 3 pts
* [x] [Detection within budget](milestone-4-implicit-links/detection-budget.md) — 3 pts (2 → 3, 2026-10-14)

Total: 14 pts

## Demo (2026-10-17)

Run by Andreas on kitty → et → zellij: `doc.links` listed the three
implicit paths and not `missing/none.md`; in the viewer the links
showed, `f` labelled them, `tab` `enter` followed
`docs/architecture.md:40`. Milestone ticked. He asked why `#` shows no
line numbers in a markdown file (`view.line_numbers` is for source and
text files only).
