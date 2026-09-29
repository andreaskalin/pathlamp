# Filter and find

As a reader
I want to narrow a directory listing and, separately, jump to the
next match in it
so that I can either shrink a long listing or scan through it quickly
— they are not the same thing.

## Refinement

* Filter narrows the list and stays; find jumps to the next match and
  leaves the list alone — the design stance taken from yazi
  (`docs/research/web-and-navigator-ux.md`, B1), and a direct fix for
  markless, which only ever searches the whole document, never a
  pane (`docs/research/markless.md`, section 4).
* The matching and stepping logic is generic over any orderable list
  of named items, in codeless-nav, so the same functions serve both
  this story's `dir.*` commands and a later table-of-contents story
  in another track, per the milestone's design note. This story adds
  the generic functions and the `dir.*` wiring; the TOC's use of them
  is out of scope here.
* `dir.filter { text }` narrows the currently open directory
  document's *visible* entries to those whose name contains `text`
  (case-insensitive substring). The underlying entry list is
  unchanged; only visibility changes. Calling it again replaces the
  previous filter (incremental, one filter active at a time).
* `dir.filter { text: "" }` (or omitting `text`) clears the filter,
  restoring every entry and the cursor position held before filtering
  began.
* `dir.find { text, direction: next | prev }` moves the cursor to the
  next or previous *visible* entry whose name contains `text`,
  wrapping around from the last match to the first (`direction=next`)
  or from the first match to the last (`direction=prev`). It does not
  change what is listed.
* `dir.find` after `dir.filter` only considers the filtered
  (currently visible) entries.
* Out of scope: fuzzy matching — that belongs to `codeless-search`
  and the `search` namespace, not this generic substring matcher.

## Acceptance criteria

- [ ] `dir.filter text=.md` on a mixed directory leaves only
      markdown-named entries visible in the document.
- [ ] `dir.filter text=` (empty) clears the filter, restoring every
      entry and the cursor position held before the filter was
      applied.
- [ ] `dir.find text=arch direction=next` moves the cursor to the next
      visible entry whose name contains "arch", matching the milestone
      demo.
- [ ] `dir.find direction=next` from the last matching entry wraps
      around to the first match; `dir.find direction=prev` from the
      first matching entry wraps around to the last.
- [ ] After `dir.filter text=.md`, `dir.find text=readme
      direction=next` only considers the filtered (markdown) entries,
      ignoring a non-markdown file also named "readme".
- [ ] `codeless ctl dir.filter text=.md` exercises the filter through
      the command line, matching the milestone demo.

## Execution notes

* **Crates:** codeless-nav, codeless-core.
* **Commands:** dir.filter, dir.find.
* **Depends on:** directory-document.
* **Model:** sonnet.
