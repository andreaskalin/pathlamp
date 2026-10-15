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
  standard input. That part is the term track's and is built (term 1,
  tty-input: keys are read from `/dev/tty`); this track only handles
  the document side.
* Input that already contains colour sequences (`git diff --color`,
  `man`) is parsed into styled spans. Only SGR sequences are
  understood. Everything else is sanitised.
* Large files: opening must not cost what the file costs. Measured on
  2026-10-12, reading and parsing are cheap and the layout is the
  cost (one unit per grapheme); so the stories make the layout compact
  and lay out only the blocks near the view. A file beyond memory is
  an open question (large-files).

## Stories

Adjusted against the code on 2026-10-15 (each story file has an
"Adjusted" section): reload and ansi-input grew, large-files was split
into a compact layout and a viewport layout, stdin-input's streaming
criterion became a story of its own, and the viewer's part of the demo
got a story. In dependency order:

* [x] [Reload on change](milestone-5-live-documents/reload.md) — 5 pts
* [x] [Keeping the place](milestone-5-live-documents/re-anchor.md) — 5 pts
* [ ] [Reload in the viewer](milestone-5-live-documents/reload-in-the-viewer.md) — 2 pts
* [x] [Documents from a pipe](milestone-5-live-documents/stdin-input.md) — 3 pts
* [ ] [A pipe that is still being written](milestone-5-live-documents/stdin-streaming.md) — 3 pts
* [x] [Large files: a compact layout](milestone-5-live-documents/large-files.md) — 5 pts
* [ ] [Laying out only what is near the view](milestone-5-live-documents/viewport-layout.md) — 8 pts
* [ ] [Coloured input](milestone-5-live-documents/ansi-input.md) — 8 pts

Total: 39 pts

Parallel work (separate worktrees, disjoint files): wave 1 is reload,
stdin-input and large-files (reload and stdin-input both touch
`commands/doc.rs`, in different functions; the second to merge
rebases); wave 2 is re-anchor (after reload), viewport-layout (after
large-files) and ansi-input (after large-files and Andreas's decision
on how a span carries a colour); wave 3 is reload-in-the-viewer and
stdin-streaming (after re-anchor). Split roles: reload, large-files,
viewport-layout, ansi-input and stdin-streaming.
