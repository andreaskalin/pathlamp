# Project Plan

This directory contains the project plan, organized into tracks. Each
track has its own directory, README, and milestone numbering. Each
milestone has its own file with a story list, and a directory with one
file per story.

The plan doubles as a feasibility study. The verdict, the risks and the
open decisions are in [`docs/feasibility.md`](../docs/feasibility.md)
and [`docs/decisions.md`](../docs/decisions.md). The evidence is in
[`docs/research/`](../docs/research/).

## Process

* Work order: **demo → MVP → further functionality**. Every milestone
  ends in something demonstrable.
* **Build inside-out.** Pure library first, then the **command** that
  exposes it, then the command line, then the key binding and the
  widget. A feature is tested as a command before it has a user
  interface.
* **No embedded scripting language.** Every feature is a named command
  with JSON parameters and results
  ([`docs/command-api.md`](../docs/command-api.md)). Scripts are
  external programs in any language. Tests use the same interface.
* **TDD, Detroit school** (classicist): write a failing test, make it
  pass, refactor. Mock only at true system boundaries.
* Project language is **English** (code, docs, commits, plan, UI
  texts).
* Stories follow the format in
  `plan/{track}/milestone-{n}-{name}/{story}.md`: three-line user story
  ("As a … / I want … / so that …"), a refinement section, acceptance
  criteria, and execution notes (crates, commands, dependencies, model).
* Story points use the Fibonacci scale (1, 2, 3, 5, 8). Points are
  relative effort, not hours. A story larger than 8 must be split.
* Definition of Done lives in `CLAUDE.md` at the repo root. The working
  method is in
  [`docs/execution-guide.md`](../docs/execution-guide.md).
* This `plan/` tree is the **only home for product planning** (tracks,
  milestones, stories). Implementation plans that tooling may generate
  during execution are disposable per-story how-documents and never
  carry product decisions.
* Tick the checkbox for a story in its milestone file when it meets the
  Definition of Done; tick a milestone in its track README when all its
  stories are done and the milestone demo has been shown.

## Architecture snapshot

Full text: [`docs/architecture.md`](../docs/architecture.md).

* One Rust binary. One process: the main thread owns all state and runs
  the command dispatcher; input, socket, signals, file watching and
  workers are threads feeding one channel.
* The core exposes a **semantic document model** (blocks, spans, links,
  each with a source range and a stable id). Each client lays out for
  its own surface. The core never assumes rows and columns.
* A directory listing and a search result list are documents, so
  history, marks, search and selection work in them.
* **Read-only, always.** Editing is a handoff to an external program.
* Terminal capabilities are progressive enhancements with fallbacks.
  Primary acceptance target: **kitty → Eternal Terminal → zellij →
  bash**.
* Default key bindings use only keys that survive a multiplexer.
* Code intelligence in tiers: none → the files themselves (the
  highlighter's scopes by rule files; tree-sitter grammars where the
  binary has them) → an index found in the project → a language
  server found on the path.
* Stack: Rust (edition 2024), ratatui + crossterm, comrak, syntect +
  two-face, ripgrep's library crates, serde. No C dependencies in the
  default build; tree-sitter's generated C behind a cargo feature, on
  in release binaries. Licence MIT.

## Phases

A phase is a set of milestones across tracks that ends in a demo. Within
a phase, milestones in different tracks can run in parallel as far as
their `Depends on:` lines allow.

| Phase | Name | Ends with | Stories | Points |
|---|---|---|---|---|
| 1 | First light | A markdown file rendered as markless would, scrolled by keyboard, suspended with Ctrl-Z | 50 | 171 |
| 2 | Navigator | Links followed and history walked back; directory and contents panes; drivable from bash over a socket | 45 | 182 |
| 3 | Daily driver | **MVP, version 0.1: replaces markless.** Search, reflowing tables, syntax highlighting, copy by keyboard and mouse, configuration | 79 | 254 |
| 4 | Pager and project | Version 0.2: usable as `$PAGER`; project search; source files; user commands; editor handoff; packages | 104 | 360 |
| 5 | Code and agents | Version 0.3: definitions and references without a language server; git blame and diff; send a selection to an agent; follow an agent's changes | 41 | 153 |
| 6 | Servers and web | Language servers, plugins, web client | 23 | 100 |
| | **Total** | | **342** | **1220** |

The MVP is phases 1 to 3: 174 stories, 607 points.

**Order after phase 5 (Andreas, 2026-10-27).** Phase 6 is no longer
next. First finish what is started and ship 0.3 (phases 4 and 5);
then, around a 0.4, in this order:

1. **Mermaid**, with images before it if mermaid needs them. It starts
   with an investigation that compares drawing diagrams as text with
   rendering them as images. Graphic rendering is wanted in the end, so
   text is chosen only if it is the shorter path to mermaid; no mermaid
   on a terminal without image support is acceptable.
2. **Mathematics, (La)TeX**: needed by one of Andreas's projects.
3. **Images**, where support can be detected.
4. **Everything else**, phase 6 (servers, plugins, web) included.

The entries are in [backlog.md](backlog.md) until they earn milestones.

Milestones per phase:

| Phase | Milestones |
|---|---|
| 1 | core 0, core 1, markdown 1, markdown 2, term 1, keys 1, tui 1 |
| 2 | core 2, nav 1, nav 2, nav 3, keys 2, tui 2, tui 3 |
| 3 | core 3, core 4, core 5, markdown 3, markdown 4, search 1, term 2, term 3, term 4, keys 3, tui 4, tui 5, tui 6, tui 8, tui 9, tui 11 |
| 4 | markdown 5, nav 4, nav 5, search 2, search 3, term 5, tui 7, ext 1, ext 2, code 1, release 1, release 2, release 3 |
| 5 | ext 3, ext 4, code 2, code 5, code 3, git 1, git 2 |
| 6 | ext 5, code 4, web 1, web 2, tui 10 |

## Tracks

Milestones are organized per track, each with its own directory and
numbering, so tracks can grow, gain milestones, or get reordered without
renumbering anything outside themselves.

All tracks are fully broken out to story files.

* [**Core**](core/README.md) — workspace and quality gates, text
  handling, the document model, the command dispatcher, the command
  line, sessions, the control socket, events, jobs, configuration.
  6 milestones (0–5), 111 pts.
* [**Markdown**](markdown/README.md) — markdown to model, the layout
  engine, tables that reflow, highlighting, themes, live documents.
  5 milestones, 147 pts.
* [**Navigation**](nav/README.md) — history with positions, marks,
  links, directories with cursor memory, file names in prose,
  file-manager conveniences. 5 milestones, 98 pts.
* [**Search**](search/README.md) — in-document and incremental search,
  project search with scopes, fuzzy finding. 3 milestones, 63 pts.
* [**Terminal**](term/README.md) — capabilities, lifecycle, suspend,
  clipboard, hyperlinks, mouse, old terminals, other platforms, and the
  pseudo-terminal test harness. 5 milestones, 102 pts.
* [**Keys**](keys/README.md) — key model, contexts, stacked profiles
  (vi, emacs, less), user key maps, and the lint that keeps defaults
  safe inside a multiplexer. 3 milestones, 57 pts.
* [**Terminal UI**](tui/README.md) — the document view, motions, link
  hints, panes, prompt with completion, selection, mouse, wide content,
  pickers. 11 milestones, 213 pts.
* [**Extension**](ext/README.md) — user commands as external programs,
  hooks, editor handoff, send to a terminal running an agent, follow an
  agent's changes, plugins. 5 milestones, 95 pts.
* [**Code**](code/README.md) — source files as documents, outline and
  name-based navigation from the highlighter's scopes, external
  indexes (tags, codegraph), language servers, tree-sitter as a
  feature; delimited files as tables. 5 milestones, 153 pts.
* [**Git**](git/README.md) — blame and review of working-tree changes,
  read-only. 2 milestones, 35 pts.
* [**Web**](web/README.md) — a web client as a second client of the
  core; web shell integration. 2 milestones, 42 pts.
* [**Release**](release/README.md) — pager integration, packaging,
  documentation. 3 milestones, 104 pts.

Recommended execution order: by phase, as in the table above. Within
phase 1 start with core milestones 0 and 1; then markdown 1 and 2,
terminal 1 and keys 1 can run in parallel, since they touch different
crates; terminal UI 1 closes the phase. Review the plan after phase 1:
it is the first real measurement of how much a point costs, and of
whether the look and feel is right.

## Where each wish went

The owner's wishes from `prompt.md` and the conversation of
2026-09-27, and where the plan answers them.

| Wish | Where |
|---|---|
| Keyboard first, mouse supported | tui 1–5, term 4 |
| Search: plain, case, word or part, regex | search 1 |
| Search in current document | search 1, tui 4 |
| Search in subtree, by file type, all text files, visited files | search 2, tui 7 |
| Directory and contents views, consistent | tui 3 |
| Navigation history with position in file or directory, back and forth | nav 1, tui 2 |
| Breadcrumbs, can be hidden | nav 3, tui 2 |
| Navigation history view | tui 2 |
| Navigate links by keyboard, more than nine | tui 2 |
| Navigate links by mouse | tui 5 |
| Symbols in code files | code 2, 3, 4, 5 |
| Symbols and file names in markdown and code comments | nav 4, code 2 |
| Move by line, paragraph, half screen, screen, percent, top and bottom | tui 1 |
| Incremental search | search 1, tui 4 |
| Markdown presented as in markless | markdown 2 |
| Syntax highlighting | markdown 4, code 1 |
| Sane tabs, `.editorconfig` | core 1, code 1 |
| Open and close side panes | tui 3 |
| Indicate the current line | tui 1 |
| Key bindings: vi, then emacs, then stacked profiles | keys 1–3 |
| kitty, ssh, mosh, Eternal Terminal, tmux, zellij | term 1–5 |
| Modern and old terminals (xterm, vt100) | term 2, term 5 |
| Not limited to Linux | term 5, release 2 |
| Suspend with Ctrl-Z | term 1 |
| Tables adjust instead of being cut off | markdown 3, tui 6 |
| Landing on the directory just left when going up | nav 3, tui 3 |
| Copy text with the mouse and with the keyboard | term 3, tui 5 |
| Navigation closer to a file manager | nav 3, nav 5, tui 3 |
| Search in the contents and directory panes | nav 3, tui 3 |
| Completion as in bash and emacs | tui 4 |
| `{` and `}` jump a paragraph | tui 1 |
| Scriptable on all levels, from external languages | core 1–2, ext 1, ext 5 |
| Tests at the script level before the user interface | execution guide, every story |
| Strict respect for licences | core 0, release 3 |
| One thing well; clean module interfaces | architecture, hard rules in `CLAUDE.md` |
| Read-only to start; editing through external programs or plugins | ext 2, ext 5 |
| Web interface add-on | web 1 |
| Integration with the web shell | web 2 |
| Language servers | code 4 |
| codegraph and ctags | code 3 |
| Git annotate | git 1 |
| Send a selection with an instruction to a terminal running an agent | ext 3 |
| Markdown editor; debugger | [backlog](backlog.md) |

## Backlog

Unscheduled ideas that are part of the vision live in
[backlog.md](backlog.md).
