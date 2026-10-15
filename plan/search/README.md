# Search track

Search finds text: in the document currently open, across a subtree,
across files of a chosen type, across every text file in the project,
or across the files already visited. It covers plain and regular
expression patterns, case sensitivity and whole-word matching,
incremental search as a way of navigating, and fuzzy finding of files
and headings by typing a few of their characters. The track owns one
crate, `codeless-search`, and the `search` and `text` command
namespaces.

Two ideas run through every story here. First, a match is a position
in the source text, not a position on screen: `codeless-search`
returns ranges over the text the same way the rest of the model does,
so the layout's position map turns them into highlighted cells at
whatever width, and in whatever client, is looking. Second, project
search and fuzzy finding are jobs: the first results appear at once,
the rest stream in as events, and the whole search can be cancelled,
because a directory tree can be arbitrarily large and the main loop
must never wait for it.

This track ships in two waves. Milestone 1 lands as soon as there is a
document to search in: it depends on the core dispatcher, navigation
history, and markdown layout. Milestones 2 and 3 depend on the
directory track's walker and ignore rules, and land once there is a
tree worth searching and a place to hold results.

Design stances:

- **Search the source text, show it in the layout.** A match is a
  `Range` over the document's source text, the same currency
  `docs/architecture.md` uses for every block, span and link. Layout's
  position map turns a source range into screen cells, so search
  highlighting works at any width and needs no separate coordinate
  system. markless keeps no such mapping: its `RenderedLine`
  `source_range` field exists but is never set
  (`docs/research/markless.md`, sections 4 and 6) — exactly the
  limitation this stance avoids.
- **Incremental search is a session with a way back.** markless's
  search has no previous-match key and needs three characters before
  highlighting engages (`docs/research/markless.md`, section 4); less
  keeps `/ ? n N` and `ESC-u` to turn highlighting off
  (`docs/research/web-and-navigator-ux.md`, B3). Modelling search as
  an explicit session — start, update, accept, abort — makes trying a
  pattern free: an aborted search is as if it never happened, and an
  accepted one is an ordinary jump that navigation history already
  knows how to undo.
- **ripgrep as a library, not as a subprocess.**
  `docs/research/code-intelligence.md` section 7 recommends the
  `grep`, `grep-searcher`, `grep-regex` and `ignore` crates (Unlicense
  OR MIT) over shelling out to `rg`: Andreas's own machine has `rg`
  installed, but a fresh remote host often does not, and codeless is a
  single static binary that should search the same way everywhere it
  runs.
- **Project search is a job.** `docs/architecture.md`'s process model
  reserves long-running work for the worker pool and forbids a command
  from blocking the main loop for longer than a frame. A 10,000-file
  repository cannot be searched within a frame, so `search.tree`
  returns a job handle at once and reports progress through
  `search.progressed` and completion through `search.finished`, the
  job pattern `docs/command-api.md` defines.
- **Results are a document.** `docs/architecture.md`'s document model
  lists `results` as a kind for exactly this reason: "a directory
  listing and a search result list are documents, so history, marks
  and selection work in them without special cases." A bespoke result
  widget would need its own navigation, marks and history entry, all
  of which the document model already gives for free.
- **Fuzzy matching with frizbee.**
  `docs/research/code-intelligence.md` section 7 lists `nucleo`
  (MPL-2.0) as the better-known fuzzy matcher and `frizbee` (MIT) as a
  permissive alternative; `docs/architecture.md`'s stack table already
  names frizbee, citing decision D2 in `docs/decisions.md`. This track
  follows that decision rather than relitigating it.

## Milestones

* [x] **Milestone 1 — In-document search** ([milestone-1-in-document.md](milestone-1-in-document.md)) — 18 pts
  Find text in the open document, incrementally, plain or regular
  expression, with case and word options.
  Demo: search `idea-review.md` for `markless` with smart case, step
  to the next match, then abort back to the starting position.
* [ ] **Milestone 2 — Project search** ([milestone-2-project-search.md](milestone-2-project-search.md)) — 24 pts
  Search a subtree, chosen file types, all text files, or visited
  files, as a cancellable job whose results are a navigable document.
  Demo: search `crates/` for `fn main` and wait for the job to finish.
* [ ] **Milestone 3 — Fuzzy finding** ([milestone-3-fuzzy.md](milestone-3-fuzzy.md)) — 13 pts
  Find a file or a heading by typing a few characters of it.
  Demo: `search.files pattern=arch` returns `docs/architecture.md`
  first.

Total: 55 pts across 3 milestones.
