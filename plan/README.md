# Project Plan

This directory contains the project plan, organized into tracks. Each
track has its own directory, README, and milestone numbering. Each
milestone has its own file with a story list, and a directory with one
file per story.

The plan doubles as a feasibility study. The verdict, the risks and the
open decisions are in [`docs/feasibility.md`](../docs/feasibility.md)
and [`docs/decisions.md`](../docs/decisions.md). The evidence is in
[`docs/research/`](../docs/research/).

## Rules for these files

* `plan/README.md`, each track's README and each milestone file are
  indexes: small enough to read whole, with just enough context to
  know what each milestone and story is. Working notes (adjustment
  reports, review findings, demo results) go to the milestone's
  `notes.md`, beside its story files; what a session did goes to
  [journal.md](journal.md).
* A story file is `plan/{track}/milestone-{n}-{name}/{story}.md`: a
  three-line user story ("As a … / I want … / so that …"), refinement,
  acceptance criteria, and execution notes (crates, commands,
  dependencies, model).
* Points use the Fibonacci scale (1, 2, 3, 5, 8); a story larger than
  8 is split.
* Tick a story in its milestone file when it meets the Definition of
  Done (`CLAUDE.md`); tick a milestone in its track README when all its
  stories are done and its demo has been shown. The working method is
  in [`docs/execution-guide.md`](../docs/execution-guide.md), the
  design in [`docs/architecture.md`](../docs/architecture.md).
* `python3 plan/check.py .` checks links and totals;
  `python3 plan/status.py` prints progress.

## Phases

A phase is a set of milestones across tracks that ends in a demo. Within
a phase, milestones in different tracks can run in parallel as far as
their `Depends on:` lines allow.

| Phase | Name | Ends with | Stories | Points |
|---|---|---|---|---|
| 1 | First light | A markdown file rendered as markless would, scrolled by keyboard, suspended with Ctrl-Z | 50 | 171 |
| 2 | Navigator | Links followed and history walked back; directory and contents panes; drivable from bash over a socket | 45 | 182 |
| 3 | Daily driver | **MVP, version 0.1: replaces markless.** Search, reflowing tables, syntax highlighting, copy by keyboard and mouse, configuration | 79 | 254 |
| 4 | Pager and project | Version 0.2: usable as `$PAGER`; project search; source files; user commands; editor handoff; on crates.io | 366 | 1032 |
| 5 | Code and agents | Version 0.3: definitions and references without a language server; git blame and diff; send a selection to an agent; follow an agent's changes | 212 | 592 |
| 6 | Diagrams and reading | Version 0.4: mermaid diagrams, TeX mathematics, images; line numbers in markdown; tests that find faults, and the first steps to one owner of the reader's place (P139, P143, P144) | 51 | 183 |
| 7 | Language servers | Version 0.5: language servers and Emacs `TAGS` files (P118) | 8 | 37 |
| 8 | Own keys and behaviour | Version 0.6: a study first (P145); own key profile files, options for single rules, several commands on a key; last, and cut if too hard, all behaviour as configuration (P135) | 10 | 46 |
| 9 | Installing and leftovers | Version 0.7: packages and static binaries; PuTTY; what 0.3 did not wait for; small things for daily reading; the rest of one owner for each thing (P144); open for more from the backlog (P136, P138) | 65 | 194 |
| 10 | Plugins and web | Later, no version set: plugins, web client, web shell | 12 | 58 |
| | **Total** | | **898** | **2749** |

The MVP is phases 1 to 3: 174 stories, 607 points.

**Order after phase 5 (Andreas, 2026-12-26, P118).** First 0.3 is
finished, bugs included. Then 0.4 with mermaid, mathematics and images
in that order of wishes, starting with a study of drawing as text or as
images (markdown 6); then the language servers in 0.5; own keys and
behaviour in 0.6 (Andreas, 2026-12-30, P135); packages, PuTTY and what is
left from 0.3 in 0.7 (Andreas, 2026-12-31, P136); plugins and web later. This is the order of 2026-10-27, which P116 had turned round for
a day.

Milestones per phase:

| Phase | Milestones |
|---|---|
| 1 | core 0, core 1, markdown 1, markdown 2, term 1, keys 1, tui 1 |
| 2 | core 2, nav 1, nav 2, nav 3, keys 2, tui 2, tui 3 |
| 3 | core 3, core 4, core 5, markdown 3, markdown 4, search 1, term 2, term 3, term 4, keys 3, tui 4, tui 5, tui 6, tui 8, tui 9, tui 11 |
| 4 | markdown 5, nav 4, nav 5, search 2, search 3, term 5, tui 7, tui 12, ext 1, ext 2, code 1, release 1, release 2, release 3 |
| 5 | ext 3, ext 4, code 2, code 5, code 3, git 1, git 2, code 6, release 5, term 6 |
| 6 | markdown 6, core 7, tui 13 |
| 7 | code 4 |
| 8 | keys 4, keys 5 |
| 9 | release 4, release 6, term 7, tui 10, core 6, core 8 |
| 10 | ext 5, web 1, web 2 |

## Tracks

Milestones are organized per track, each with its own directory and
numbering, so tracks can grow, gain milestones, or get reordered without
renumbering anything outside themselves.

All tracks are fully broken out to story files.

* [**Core**](core/README.md) — workspace and quality gates, text
  handling, the document model, the command dispatcher, the command
  line, sessions, the control socket, events, jobs, configuration.
  9 milestones (0–8), 197 pts.
* [**Markdown**](markdown/README.md) — markdown to model, the layout
  engine, tables that reflow, highlighting, themes, live documents,
  diagrams, mathematics and images. 6 milestones, 299 pts.
* [**Navigation**](nav/README.md) — history with positions, marks,
  links, directories with cursor memory, file names in prose,
  file-manager conveniences. 5 milestones, 98 pts.
* [**Search**](search/README.md) — in-document and incremental search,
  project search with scopes, fuzzy finding. 3 milestones, 63 pts.
* [**Terminal**](term/README.md) — capabilities, lifecycle, suspend,
  clipboard, hyperlinks, mouse, old terminals, other platforms, and the
  pseudo-terminal test harness. 7 milestones, 208 pts.
* [**Keys**](keys/README.md) — key model, contexts, stacked profiles
  (vi, emacs, less), user key maps, and the lint that keeps defaults
  safe inside a multiplexer. 5 milestones, 103 pts.
* [**Terminal UI**](tui/README.md) — the document view, motions, link
  hints, panes, prompt with completion, selection, mouse, wide content,
  pickers. 13 milestones, 259 pts.
* [**Extension**](ext/README.md) — user commands as external programs,
  hooks, editor handoff, send to a terminal running an agent, follow an
  agent's changes, plugins. 5 milestones, 133 pts.
* [**Code**](code/README.md) — source files as documents, outline and
  name-based navigation from the highlighter's scopes, external
  indexes (tags, codegraph), language servers, tree-sitter as a
  feature; delimited files as tables; JSON and XML formatted. 6 milestones, 217 pts.
* [**Git**](git/README.md) — blame and review of working-tree changes,
  read-only. 2 milestones, 51 pts.
* [**Web**](web/README.md) — a web client as a second client of the
  core; web shell integration. 2 milestones, 42 pts.
* [**Release**](release/README.md) — pager integration, packaging,
  documentation. 6 milestones, 1079 pts.

## Wishes

Where each of the owner's wishes from the start went: [wishes.md](wishes.md).

## Backlog

Unscheduled ideas that are part of the vision live in
[backlog.md](backlog.md).

Beyond the backlog, as prestudies for later planning:

* [Generalised file viewing and navigation](generalised-file-navigation-and-viewing.md):
  viewers for files that are not text, links between them, and
  lookups in indexes such as plocate and dpkg, as one mechanism.
