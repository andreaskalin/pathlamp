# Handoff — planning session 2026-09-27

Report from the planning session, and handoff to the next session.
Written by Claude; Andreas was mostly away from the keyboard.

## What was asked

From `prompt.md`: a detailed plan for codeless, usable for
implementation and as a feasibility study. Additions during the
session:

* Scripting through **external languages** (bash, for example), not an
  embedded one. Tests therefore go through the command interface.
* **Read-only** to start. Editing later through external programs, and
  possibly plugins.
* **Markdown first.**
* **Inside-out** test-driven development.
* Not limited to Linux. Modern terminals and old ones.
* The everyday stack is **kitty → Eternal Terminal → zellij → bash**.
  zellij causes recurring trouble; the emacs undo key is one case.
* Use subagents freely, and cheaper models where they suffice.

## What was done

### Research

Five reports, read from primary sources, in `docs/research/`:

| File | Subject |
|---|---|
| `markless.md` | markless's source, licence, architecture, limitations; alternatives |
| `terminal-compatibility.md` | The terminal stack, the everyday chain layer by layer, old terminals, other platforms |
| `external-scripting.md` | How other tools are scripted from outside; a recommended design |
| `code-intelligence.md` | Highlighting, tree-sitter, tags, codegraph, language servers, search, blame, licences |
| `web-and-navigator-ux.md` | Web client options; file managers, link hints, key maps, completion, wide tables |

### Contracts

| File | Subject |
|---|---|
| `CLAUDE.md` | Definition of Done; hard architectural rules |
| `docs/architecture.md` | Process model, crates, document model, terminal tiers, stack |
| `docs/command-api.md` | Protocol, discovery, command line, events, jobs, extension, catalogue |
| `docs/command-signatures.md` | Every command's parameters; conventions; decisions |
| `docs/execution-guide.md` | Roles, the inside-out loop, test levels, escalation |

### Assessment

| File | Subject |
|---|---|
| `docs/feasibility.md` | Verdict, what the research changed, risks, what is unverified, size |
| `docs/decisions.md` | Nine decisions for Andreas, with defaults; four actions; decisions taken |

### Plan

`plan/README.md`, `plan/backlog.md`, and twelve tracks, all broken out
to story files: **228 stories, 865 points, six phases.**

| Phase | Name | Stories | Points |
|---|---|---|---|
| 1 | First light | 43 | 157 |
| 2 | Navigator | 39 | 142 |
| 3 | Daily driver: version 0.1, replaces markless | 46 | 161 |
| 4 | Pager and project | 56 | 206 |
| 5 | Code and agents | 25 | 107 |
| 6 | Servers and web | 19 | 92 |

Each story has a three-line user story, refinement, acceptance
criteria, and execution notes naming the crates, the commands, the
dependencies and a model. Recommended models: 15 stories for Haiku, 184
for Sonnet, 29 for Opus.

## Verdict

**Feasible; the markdown half is low-risk.** Every hard part has a
maintained, permissively licensed library. The risk is scope, not
technology. Details in `docs/feasibility.md`.

## Key decisions taken (revisit if you disagree)

The full list with reasons is in `docs/decisions.md`.

1. **Build fresh, not a fork of markless.** Its line model has no
   mapping back to the source and no link columns, which blocks most of
   what is wanted. Upstream has been silent since 2026-05-17.
2. **One command API for everything**: keys, prompt, scripts, tests,
   later clients. JSON-RPC, one object per line, over a Unix socket.
   `codeless ctl` for a running session, `codeless run` for a single
   command with no server.
3. **The core holds a semantic model; each client lays out.** This is
   what makes a web client cheap later, and what makes precise links,
   selection and table reflow possible now.
4. **Directories and result lists are documents**, so history, marks,
   search and selection work in them.
5. **Default keys survive a multiplexer.** Every command in a shipped
   profile is reachable with unmodified keys; a lint enforces it.
6. **No kitty keyboard protocol and no images in the first release.**
7. **Code intelligence in tiers**, never waiting for a language server,
   never downloading one.
8. **A crate of its own for platform differences**
   (`codeless-platform`), so that `codeless ctl` does not pull in the
   terminal stack.

## What needs Andreas

### Decisions, in `docs/decisions.md`

**D1 is decided: MIT** (Andreas, 2026-09-27).

**D3 is decided: GitLab, public from the start** (Andreas,
2026-09-27). How macOS is tested is open until term 5; there is no Mac
for a runner of our own. The other seven have defaults and come up
later.

### Actions

| Action | Why |
|---|---|
| Reserve the crate name `codeless` on crates.io | It was free on 2026-09-27 |
| ~~Upgrade zellij to 0.45.1~~ | Done (2026-10-04). Ctrl-_ still fails inside zellij, in a local session too; not caused by et. Outside codeless; the profiles never rely on it |
| Leave `copy_command` unset in the remote zellij configuration | Otherwise copying never reaches the local clipboard |

### Milestones that wait on Andreas (⚠️)

| Milestone | For |
|---|---|
| core 0 | Creating the GitLab project |
| term 1, term 3, keys 2, tui 1, tui 5 | Acceptance checklists on the real terminal chain |
| term 5 | Hosted CI with macOS and Windows runners |
| code 2 | Grammar set and binary size budget |
| ext 3 | kitty remote control enabled; how Claude Code treats pasted input |
| web 2 | The web shell's runtime API |
| release 2 | Accounts: crates.io, AUR, Homebrew |

## One thing that went wrong

A research agent put Andreas's email address in the User-Agent header
of one batch of requests to the crates.io API. It should not have been
sent to a third party. The agent switched to a generic string for later
requests. The requests already made cannot be recalled.

## State of the repository

Updated 2026-09-29, end of the phase-1 implementation session.

* **Phase 1 is done** (2026-10-03). Andreas ran
  `plan/phase-1-demo.md` on the real chain; every check passed, and
  term 1 and tui 1 are ticked. One bug it found is fixed: blank lines
  between blocks reported the line number of the block below them.
* What exists: `codeless FILE` (the viewer: markless-like layout,
  current line, status line, vi/emacs/less placeholder keys, Ctrl-Z,
  resize), `codeless render FILE` (plain text; also `codeless FILE |
  cat`), `codeless run CMD` (any command, JSON; `--batch`),
  `codeless caps`. Commands: `rpc.*`, `doc.parse|blocks|text|links|
  outline`, `keys.*` incl. `keys.feed`, `term.caps|suspend`,
  `view.render|info|scroll|goto|cursor|redraw`, `session.close`.
* Git: branch `main`, identity `andreas.kalin@gmail.com`. **No remote
  yet** (GitLab project pending); `.gitlab-ci.yml` has never run.
* `cargo xtask ci` passes on glibc and on musl.
* `deny.toml` duplicate exceptions, all approved by Andreas: bitflags 1
  and syn 2 (portable-pty, ratatui), hashbrown 0.16 (ratatui),
  thiserror 1 (filedescriptor). `Unicode-DFS-2016` allowed (comrak).

### Decisions taken during implementation (all recorded in docs or plan)

* Error kinds `namespace.snake_case`; unknown parameters rejected;
  JSON output escapes C1/bidi; offsets count bytes of decoded text.
* Spans nest (`children`); tables carry `widths`, footnotes a `label`,
  documents `front_matter`.
* Core may not depend on the terminal crate: client-side commands
  (`term.*`, `view.*`) are registered by the client through
  `Session::with_extensions`; view state lives in the client.
* ratatui is used for buffers and diffing only; `codeless-term` writes
  every escape byte (frame API, synchronised output, degradation).
* Themes are foreground-only; `reverse` is an attribute (status line).
* Keys: Ctrl-Z suspends (bound in the profiles, not base); the keys
  milestone-2 lint will count the command prompt as the unmodified
  path. Ctrl-L redraws. Profiles are a placeholder in core until keys
  milestone 2 ships them as data.
* Plan changes: several criteria that needed later work moved (ctl
  checks to core 2, view.render equality to tui 1, `g g` scrolling to
  motions); resize-and-redraw ran inside tui 1.

### Known wrinkles

* Tables render one cell per line until markdown milestone 3.
* No highlighting in code blocks until markdown milestone 4.
* After a typed count, `q` does not quit until `esc`.
* `xtask/src/licences.rs` has a hand-written JSON parser; replace with
  `serde_json`.
* Some agents skipped TDD's red step on parts of their stories; the
  tests exist and pass.
* Suspend tests use `/bin/sh -i` (verified with dash, not bash).

## How the plan was made, and what that means for trusting it

* The contracts, the phases, the tracks and the list of stories with
  their points were designed in the main session.
* The story files were written by Sonnet agents, one or two per track,
  from outlines, the contracts and the research. Each agent reported
  what it found wrong in its outline; those reports led to about twenty
  corrections, among them the platform crate, link providers, and the
  signature contract.
* The authors worked in parallel and guessed parameter names
  differently. An audit of eight tracks found ten conflicts. They were
  decided in `docs/command-signatures.md`, and the stories were
  corrected against it.
* The three key binding tables (vi, emacs, less) were then read by
  hand. Several bindings would not have worked and were corrected: the
  history view and help bound to commands that only return data, yank
  bound to the clipboard command with no text, percent and line jumps
  with no way to receive the typed number. This is a sign of what a
  by-hand reading finds that the audit did not.
* A script checks the tree: every link resolves, every total is the sum
  of its parts, every story has its sections and a model, phase totals
  match `plan/README.md`. It passes.
* **What was not checked**: that every acceptance criterion is
  achievable as written. Of 228 stories, about a dozen were read in
  full in the main session. The rest were checked for form by the
  script and for command names by the audit, not for sense. Stories far from phase 1 will be stale by the
  time they are reached; the execution guide says to skim them first.

## Next step

Updated 2026-10-04, second phase-2 session (after the codegraph
restart).

**Phase 2's stories are all in: 45 of 45** (two were added, see P29).
Every story was verified by the orchestrator with `cargo xtask ci` and
`cargo xtask stress`; linear history on `main`, no worktrees left.

| Milestone | State |
|---|---|
| core 2, nav 1, nav 2 | done, ticked |
| nav 3 directories | **done, ticked**: breadcrumbs, target-kinds, and the added up-and-enter. Demo runs over ctl (its find step now names `docs`, not `arch`) |
| tui 2 navigation UI | **done, ticked**: breadcrumbs bar added; demo runs as a test |
| tui 3 side panes | **done, ticked**: two-document-views (added), dir pane, history view, pane filter. Demo runs over ctl; typing to filter waits for the prompt (tui 4) |
| keys 2 profiles | stories done; **milestone not ticked: ⚠️ Andreas's real-chain check** |

⚠️ **keys 2 real-chain check** (kitty → et → zellij → bash), now
ready: vi and emacs profiles — scroll, follow a link (`tab`/`enter`,
hints `f` in vi, `o` in emacs), go back, open and close each pane
(toc, dir, history: `g h` in vi, `H` in emacs), move in the history
and pick with `enter`, `esc` out of each pane, quit, without unlocking
zellij. "Search" cannot be tried until search 1 (phase 3). When it
passes, tick keys 2 and phase 2 is done.

Decisions this session (all in `docs/decisions.md`; Andreas may
revisit):

* **P29, two kinds of pane** (architect, accepted). The directory is
  the session's current document exactly while the dir pane has focus:
  focusing it runs `dir.up` (from a file: its directory, cursor on the
  file), leaving it jumps back to the file at its line and top. History
  stays lossless, but **each visit to the dir pane adds two history
  entries**. History and help panes have a client cursor:
  `pane.move`, `pane.pick` (new). The client keeps two document views.
  `codeless-tui` may depend on `codeless-nav`. Added stories: nav 3
  up-and-enter (2), tui 3 two-document-views (3); history-view 3 → 5.
* **P30**: the breadcrumbs bar draws `nav.breadcrumbs` (path from the
  project root, then the heading trail), not a chain of follows.
* **P31**: `pane.close` takes `name?` (the focused pane), so `esc`
  closes the history pane; `pane.move index` may be negative (`end` is
  `index=-1`).
* Smaller: `dir.enter` on an image entry is 1003 `fs.image`; a
  document outside the project root has breadcrumbs from `/`; the
  breadcrumbs bar takes the first row, so the document area is the
  screen less two rows.

Wrinkles found and left:

* In the less profile `esc` is also the prefix of `esc u`, so leaving
  the dir pane with `esc` waits for the key-sequence timeout.
* After `dir.up` the jump scrolls the selected entry to the pane's top
  row, hiding the entries above it.
* Several subagents skipped TDD's red step again (tests exist and pass).
* Still open: `xtask/src/licences.rs` hand-written JSON parser.

Fixed in passing: a racy PTY test (`--help` checked text before it had
arrived; stress hit it once in ten); pane command descriptions named
error 1005 where the code returns -32602.

Standing items:

1. GitLab project `andreas.kalin/codeless` (public); Andreas pushes
   (his key needs its passphrase; the agent cannot push). This
   session's commits and the previous session's are not pushed yet.
2. crates.io, at release 2 (D4): login is GitHub-only (the private
   account, never `andreaskalin-rs`); publish the whole workspace from
   GitLab CI with trusted publishing.
3. Offered, not yet decided: `cargo xtask ci-container`, the GitLab-like
   container run as one command.

Next after keys 2: phase 3 (daily driver, version 0.1), starting with
the milestones whose dependencies are met; read the phase-3 milestone
headers for ⚠️ first.
