# Terminal UI track

This track builds the part of pathlamp the reader actually sees and
touches. It owns one crate, `pathlamp-tui`: the event loop that wires
the session and dispatcher into a terminal frontend, the widgets that
draw what `pathlamp-markdown`, `pathlamp-layout` and `pathlamp-theme`
compute, and the code that turns keys and mouse events into named
commands (`view`, `pane`, `hints`, `prompt`, `sel`). It holds view
state only — scroll position, panes, focus, the cursor line — nothing
else. History, search state, marks and per-directory cursor memory
live in `pathlamp-nav` and `pathlamp-search`, in the core, so a later
web client gets the same navigation behaviour for free.

It exists as its own track because everything visible has to stay
swappable without disturbing the rest of the workspace. The crate
dependency table confines ratatui and crossterm to this one crate
(plus `pathlamp-term` for the parts that touch the terminal), so a
ratatui breaking release — about one a year — touches one crate, not
the whole tree (`docs/architecture.md`, "Crates"). The semantic
document model and the one command API exist so that this crate can be
thrown away and rebuilt as `pathlamp-web` later without changing
`pathlamp-core` (`research/web-and-navigator-ux.md`, A4).

Execution order: milestone 1 is phase 1, the first demonstrable
product — open a file, read it, move through it, suspend, quit. It
closes phase 1 with a manual demo on Andreas's real terminal chain.
Milestones 2 and 3 are phase 2, adding link navigation and side panes.
Milestones 4 to 6 are phase 3: the command prompt and search,
selection and mouse, and wide content. Milestone 7 is phase 4, after
the project-search track has more to show.

Because every behaviour is a command before it has a key or a widget,
almost all of this track is tested on the virtual client with
`keys.feed` and `view.render`, without a real terminal in the loop.

Design stances:

* **The UI calls commands and draws state.** A widget never reaches
  into another crate's state; if a widget needs something, there is a
  command for it (`docs/architecture.md`, "One command API for
  everything"; `docs/command-api.md`'s layer 3, where a view command
  is built from layer-2 session commands). This is also what makes
  milestone 1 testable without a terminal: a key press and
  `dispatch("view.scroll", …)` take the same path.
* **View state belongs to the client.** Scroll position, panes, focus
  and the cursor line live in `pathlamp-tui`'s client state, never in
  `pathlamp-core`'s `Session` (`docs/architecture.md`, "Views and
  clients": "the core never assumes rows and columns"). Navigation
  state — history, marks, per-directory cursor memory — stays in the
  core so a web client sees the same history stack this track does.
* **Consistent panes.** Every pane opens, closes and takes focus
  through the same `pane.toggle` command, so the table of contents and
  the directory pane behave identically and a later pane type needs no
  special case. markless's `B` opens the directory pane but does not
  close it, unlike `t`/`T` for the table of contents — an
  inconsistency Andreas named directly (`prompt.md`) and this track
  removes by construction.
* **The current file is selected when the directory pane opens**, and
  going up lands on the directory just left. markless opens on the
  first entry and loses your place when you go up
  (`prompt.md`: "left arrow/h in dir view does not focus on the dir we
  just left, but rather the 1st file"). Miller-column file managers
  get this for free structurally; pathlamp keeps per-directory cursor
  memory in `pathlamp-nav` and the dir pane simply reads it
  (`research/web-and-navigator-ux.md`, B1).
* **Link hints beyond nine.** markless truncates to 9 links with keys
  `'1'..='9'` (`research/markless.md`, section 4, verified against
  `visible.truncate(9)`). This track uses home-row alphabetic labels,
  multi-character once the visible link count exceeds the alphabet,
  narrowing as the user types — the scheme used by Vimium, kitty's
  hints kitten and tmux-thumbs (`research/web-and-navigator-ux.md`,
  B2).
* **Completion like bash and emacs.** `tab` inserts the longest common
  prefix and lists the candidates; it does not cycle the way
  `menu-complete` or rustyline's `Circular` mode do, which Andreas
  named as the style he dislikes (`prompt.md`). Readline's `complete`
  is the default to match; completion logic itself is a core command
  (`prompt.complete`) so a later web client behaves identically
  (`research/web-and-navigator-ux.md`, B5). This stance mostly lands
  in milestone 4, out of this file's scope, but it governs the prompt
  work this track will eventually own.
* **Keyboard first, mouse supported.** Everything is reachable from
  the keyboard; the mouse is a convenience that can be released at
  runtime, with an indicator in the status line
  (`research/terminal-compatibility.md`, design rule 7: "Mouse is
  optional and toggleable at runtime … Provide keyboard selection with
  OSC 52"). Motions are commands first, in milestone 1; mouse handling
  arrives only in milestone 5.
* **Only this crate depends on ratatui.** ratatui ships roughly one
  breaking 0.x release a year, with patch releases between
  (`research/terminal-compatibility.md`, section 1). Confining it to
  `pathlamp-tui` (plus `pathlamp-term` for crossterm) means an upgrade
  touches one crate, per the crate dependency table in
  `docs/architecture.md`.

## Milestones

* [x] **Milestone 1 — First light** ([milestone-1-first-light.md](milestone-1-first-light.md)) — 20 pts
  The first demonstrable product: open a markdown file, see it
  rendered as markless would, move through it by line, page,
  paragraph and heading, suspend and quit.
  Demo: `pathlamp idea-review.md` in kitty → et → zellij; scroll,
  jump to top, bottom and 50 %; `ctrl-z` and `fg`; `q`.
* [x] **Milestone 2 — Navigation UI** ([milestone-2-navigation-ui.md](milestone-2-navigation-ui.md)) — 16 pts
  Follow links and come back from the keyboard, with hints beyond
  nine, a breadcrumbs bar and a history view.
  Demo: press the hints key, type a label, arrive at the target,
  press back, and land at the same place on screen as before.
* [x] **Milestone 3 — Side panes** ([milestone-3-side-panes.md](milestone-3-side-panes.md)) — 31 pts
  Table of contents and directory panes that open, close and take
  focus with one consistent key each.
  Demo: toggle the table of contents and move in it while the
  document follows; toggle the directory pane with the current file
  selected, go up and land on the directory just left, type to
  filter.
* [x] **Milestone 4 — Prompt and search** ([milestone-4-prompt-search.md](milestone-4-prompt-search.md)) — 23 pts
  A command prompt with bash-style completion and incremental
  search.
  Demo: press `:`, type `nav.` and `tab` to complete the common prefix
  and list the candidates; press `/` and watch the view move to the
  first match as you type, `esc` returns to where you were.
* [x] **Milestone 5 — Selection and mouse** ([milestone-5-selection-mouse.md](milestone-5-selection-mouse.md)) — 27 pts
  Copy text with the keyboard and with the mouse, over the whole
  chain, excluding gutters and frames by construction.
  Demo: select three words with the keyboard and yank, paste
  locally; drag with the mouse over a code block with line numbers
  and the pasted text has neither.
* [x] **Milestone 6 — Wide content** ([milestone-6-wide-content.md](milestone-6-wide-content.md)) — 10 pts
  Wide tables and long code lines scroll sideways instead of being
  cut off, with a record view for one row.
  Demo: open a document with a table wider than the terminal, scroll
  it sideways with the header and first column fixed, switch to the
  record view for one row.
* [x] **Milestone 7 — Search and pick UI** ([milestone-7-search-pick.md](milestone-7-search-pick.md)) — 19 pts
  Project search results and the fuzzy finders on screen, with
  results streaming in.
  Demo: search the project for a word, results stream in, open one,
  step to the next result without returning to the list.

* [x] **Milestone 8 — Real-chain follow-ups** ([milestone-8-real-chain-follow-ups.md](milestone-8-real-chain-follow-ups.md)) — 11 pts
  What the keys 2 check on the real chain found: one rule for pane
  keys, and `enter` in a directory shown in the document area.
  Demo: pick from the history and close it with `g h`; leave the
  table of contents with `esc`; open an entry of a directory reached
  by a link.

* [x] **Milestone 9 — Demo follow-ups** ([milestone-9-demo-follow-ups.md](milestone-9-demo-follow-ups.md)) — 17 pts
  A one-screen key sheet for the quick glance, and what the demos
  found: help whose lines are cut off, no key to
  clear the search highlight in vi and emacs, an invisible prompt
  cursor.
  Demo: `f1` opens help on the key sheet, `space` pages into the
  reference, `q` returns; `esc` removes the search highlight.
* [ ] **Milestone 10 — Reading polish** ([milestone-10-reading-polish.md](milestone-10-reading-polish.md)) — 11 pts
  Phase 6 (0.4), planned late on purpose: rows of a wrapped table told
  apart, a row number in the record view, the active profile shown.
  Demo: a wrapped table shows where each row starts; `x` says "row 3
  of 12"; the viewer names its profile.
* [x] **Milestone 11 — Cursor mode** ([milestone-11-cursor-mode.md](milestone-11-cursor-mode.md)) — 31 pts
  Phase 3, decided 2026-10-11 (P45): a mode entered on purpose with a
  column cursor, so that a keyboard selection is by characters and
  words and the document loses no key.
  Demo: `v`, `w`, `v`, `e` `e` `e`, `y` copies three words; `w` is
  "next pane" again.
* [x] **Milestone 12 — Pane looks** ([milestone-12-pane-looks.md](milestone-12-pane-looks.md)) — 31 pts
  Phase 4, from Andreas's comparison with markless (2026-12-05, P89):
  the directory pane as a quiet tree like the toc, one shared row
  drawer, the toc's arrows and heading colours, long names cut in the
  middle or wrapped with `W`.
  Demo: the directory pane on `crates/` reads as a tree, not a page of
  links; the toc's arrows are visible and coloured by level.

* [ ] **Milestone 13 — Finding and returning** ([milestone-13-finding-and-returning.md](milestone-13-finding-and-returning.md)) — 14 pts
  Phase 6 (0.4): the current match stands out, a search for text as
  typed, line numbers in markdown, resume after quitting.
  Demo: search, name a line in a markdown file, quit, and resume there.

Total: 261 pts across 13 milestones.
