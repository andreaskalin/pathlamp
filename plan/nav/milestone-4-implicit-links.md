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

## Stories

* [ ] [Paths in prose](milestone-4-implicit-links/path-detection.md) — 5 pts
* [ ] [Line and column suffixes](milestone-4-implicit-links/line-suffixes.md) — 3 pts
* [ ] [Bare file names](milestone-4-implicit-links/basename-resolution.md) — 3 pts
* [ ] [Detection within budget](milestone-4-implicit-links/detection-budget.md) — 2 pts

Total: 13 pts
