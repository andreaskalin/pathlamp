# Go to a path with completion

As a keyboard user
I want to type a partial path and have it complete, and have `~` and
relative paths just work
so that jumping straight to a file is as fast as typing it, the way
bash completion is.

## Refinement

* A pure `complete_path(prefix, from)` function in codeless-nav:
  given a partial path, returns the entries whose name starts with
  the last path segment of `prefix`, resolved by the same rules as
  `fs.resolve` — the document's directory first, then the project
  root — plus `~` expansion to the user's home directory.
* This is a library primitive, not a new dispatcher command in this
  story: it is wired to `prompt.complete` by the terminal UI track
  when it builds the path prompt, per the milestone's design note.
  This story's own command-level surface is the `nav.goto` extension
  below.
* `nav.goto`'s `path` parameter (milestone 1) is extended to accept
  `~` (expanded to the home directory) and relative paths (resolved
  in the same order as `fs.resolve`: the current document's
  directory, then the project root), in addition to what it already
  accepted.
* Completion is plain longest-match prefix completion, matching
  readline's `complete` behaviour rather than a cycling or fuzzy
  style (`docs/research/web-and-navigator-ux.md`, B5) — fuzzy ranking
  belongs to `codeless-search`, not duplicated here.
* Out of scope: the prompt widget and its key handling — the tui and
  keys tracks.

## Acceptance criteria

- [ ] `complete_path("doc", from)` against a project containing
      `docs/` returns `docs/` among its candidates.
- [ ] `complete_path("~/pro", from)` expands `~` to the home
      directory before matching.
- [ ] `nav.goto path=~/some/file.md` (a path under the home
      directory) opens that file.
- [ ] `nav.goto path=../README.md` from a document two directories
      below the project root resolves relative to the document's own
      directory, matching `fs.resolve`'s resolution order.
- [ ] `complete_path` on a prefix matching no entries returns an
      empty candidate list, not an error.

## Execution notes

* **Crates:** codeless-nav, codeless-fs.
* **Commands:** nav.goto (extended).
* **Depends on:** nav/milestone-1 (history), nav/milestone-2
  (resolve).
* **Model:** sonnet.
