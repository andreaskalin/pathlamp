# Navigation track

This track builds the thing codeless exists for. It owns
`codeless-nav` and `codeless-fs`, and everything in the `nav`, `mark`,
`dir` and `fs` command namespaces: browser-style back and forward
through files and directories, vi-style marks, following any link to
its target and returning, directory navigation that behaves like a
file manager, and turning file names and `path:line` references in
prose into links, the way an agent's own output reads.

Everything this track builds is session state in the core: history,
marks, per-directory cursor memory, bookmarks and the visited list.
None of it has a user interface. The terminal UI track draws it by
calling the commands this track defines; a later web client gets
history, marks and directory navigation for free, because the state
never lived in a client to begin with.

The track exists on its own, separate from the markdown and source
tracks that produce the documents being navigated, because navigation
is the owner's stated priority ("we want to focus on navigation",
`prompt.md`) and the single most-missed feature of markless, the
closest prior tool: no back button at all
(`docs/research/markless.md`, section 4). Milestones 1 through 3 are
phase 2, alongside the core document-opening machinery they sit on
top of. Milestone 4 (implicit links) and milestone 5 (file-manager
conveniences) are phase 4, once markdown and source documents and a
working directory view exist to detect links in and browse.

Design stances:

* **A location is more than a path.** It is path, position, an
  anchor hint for finding the place again, and what the view showed.
  "Back" restores the screen, not just the file. This is what the web
  research calls out as the thing a fork of markless's flat line
  model would not give us: positions must be `(document, block id,
  offset)`-shaped, not a screen row, so they survive resize and work
  in a second client (`docs/research/web-and-navigator-ux.md`, A4).
* **Browser semantics for history.** Going back and then somewhere
  new discards the forward entries, as vim's `jumpoptions=stack`
  does. Scrolling does not create history; jumping does. Vim's own
  jump list caps at 100 entries and drops duplicates of the same
  line; we follow the same shape with a larger, configurable cap
  (`docs/research/web-and-navigator-ux.md`, B2).
* **Directories are documents.** A directory listing is a document of
  kind `directory`. History, marks, search and selection work in it
  without special cases, and history remembers the position in it.
  This is a deliberate correction of markless, which reuses its TOC
  pane as the directory browser instead of giving directories their
  own document identity (`docs/research/markless.md`, section 4).
* **Going up lands on where you came from.** Per-directory cursor
  memory is held in the core, keyed by path. markless lands on the
  first entry, which the owner named directly as a papercut ("left
  arrow/h in dir view does not focus on the dir we just left",
  `prompt.md`). Miller-column managers such as vifm and nnn get this
  by construction; codeless gets it by storing the memory explicitly
  (`docs/research/web-and-navigator-ux.md`, B1).
* **Filter and find are different.** Filter narrows the list and
  stays. Find jumps to the next match. yazi separates them; so do we.
  Conflating the two, as markless does with its single document-only
  search, is one of the limitations this track is built to fix
  (`docs/research/web-and-navigator-ux.md`, B1;
  `docs/research/markless.md`, section 4).
* **Hidden files are a toggle**, not a policy. markless hides them
  unconditionally, with no way to see a dotfile in the directory pane
  at all (`docs/research/markless.md`, section 4, directory pane row).
  codeless keeps the default (hidden) but makes it a per-session
  toggle, not a hard-coded rule.
* **Only verified implicit links.** A file name in prose becomes a
  link only if the file exists. No guessing. This follows VS Code's
  terminal link parser, which verifies a candidate against the
  filesystem before turning it into a link and lets verification be
  disabled on slow remotes without relaxing the rule
  (`docs/research/code-intelligence.md`, section 6).
* **External URLs are never opened silently.** A viewer run on a
  remote machine cannot open a browser on the local one anyway, and
  codeless's primary chain is exactly that: kitty over ssh, mosh or
  Eternal Terminal (`prompt.md`; `docs/architecture.md`, support
  tiers). Copying the URL and showing it, with an OSC 8 terminal
  hyperlink for terminals that can open it locally, is the only
  action that is safe by default.

## Milestones

* [x] **Milestone 1 — History and marks** ([milestone-1-history-marks.md](milestone-1-history-marks.md)) — 14 pts
  Go back. A location stack with browser semantics, and vi-style
  marks.
  Demo: open a file, jump elsewhere, go back and forward, and list
  the history stack.
* [x] **Milestone 2 — Links** ([milestone-2-links.md](milestone-2-links.md)) — 15 pts
  Follow any link in a document to its target, including anchors,
  line numbers and directories, and come back.
  Demo: follow a link, go back, and list broken links in a file.
* [ ] **Milestone 3 — Directories** ([milestone-3-directories.md](milestone-3-directories.md)) — 32 pts
  Directory navigation that behaves like a file manager: listing,
  classification, a tree view, filter and find, and breadcrumbs.
  Demo: open a directory, find an entry, enter and go back up, filter
  the list, and show breadcrumbs.
* [ ] **Milestone 4 — Implicit links** ([milestone-4-implicit-links.md](milestone-4-implicit-links.md)) — 13 pts
  File names and `path:line` references in prose and inline code
  become links, the way an agent's output reads.
  Demo: a markdown file mentioning a path and a `path:line` reference
  lists both as implicit links; an unmatched name does not.
* [ ] **Milestone 5 — File-manager feel** ([milestone-5-file-manager.md](milestone-5-file-manager.md)) — 16 pts
  The conveniences that make a navigator feel like Midnight
  Commander: preview, bookmarks, stepping between sibling files,
  quick path entry, and a visited-files list.
  Demo: step to the next file without opening the directory pane,
  bookmark a directory, and list the files visited in the project.

Total: 90 pts across 5 milestones.
