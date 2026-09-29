# Milestone 5 — Live documents

Goal: documents that change under the reader, arrive on a pipe, or
are very large. In agentic coding the file being read is often being
rewritten by an agent at the same time, so staying anchored to the
right place matters more than it does for a traditional pager.

Phase: 4
Depends on: markdown/milestone-2, nav/milestone-1.

Demo: open a file, scroll to a section, let another process rewrite
the file with lines inserted above; the view stays on the same
section.

## Design notes (apply to all stories)

* A reload keeps the reader's place by re-anchoring, in this order:
  first the exact position if the surrounding text is unchanged,
  then the anchor's stored text snippet, then the nearest heading's
  slug, then the nearest line.
* Reading from a pipe means keys must come from the terminal, not
  standard input. That part belongs to the term track; this track
  only handles the document side.
* Input that already contains colour sequences (`git diff --color`,
  `man`) is parsed into styled spans. Only SGR sequences are
  understood. Everything else is sanitised.
* Large files: opening must not read the whole file before the first
  frame.

## Stories

* [ ] [Reload on change](milestone-5-live-documents/reload.md) — 3 pts
* [ ] [Keeping the place](milestone-5-live-documents/re-anchor.md) — 5 pts
* [ ] [Documents from a pipe](milestone-5-live-documents/stdin-input.md) — 3 pts
* [ ] [Large files](milestone-5-live-documents/large-files.md) — 5 pts
* [ ] [Coloured input](milestone-5-live-documents/ansi-input.md) — 5 pts

Total: 21 pts
