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
| Upgrade zellij on remote hosts to 0.45.1 or later | Fixes for fragmented key input; a likely cause of the undo key failing |
| Test the undo key: `kitten show-key -m kitty` outside zellij, `cat -v` inside, press Ctrl-/ and Ctrl-_ | The cause was inferred from zellij's source, not observed |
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

Updated 2026-09-29, after core milestone 1.

* **Core milestone 0 (Foundation) is done**: the workspace, the
  toolchain pin (1.98.1, MSRV 1.88, with the musl target), `cargo xtask
  ci` (fmt, clippy, test, deny, third-party, scripts), `deny.toml`,
  `THIRD-PARTY.md`, `fixtures/` and `.gitlab-ci.yml`. `cargo xtask ci`
  passes on glibc and musl; adding a GPL crate makes it fail.
* Git: branch `main`, local identity `andreas.kalin@gmail.com`. **No
  remote yet**: the GitLab project (⚠️ core 0) does not exist, so
  `.gitlab-ci.yml` has never run on GitLab. Nothing has been pushed.
* **Core milestone 1 (Text, model and commands) is done**: text store
  and positions, width and tabs, sanitising, the document model, the
  command registry and dispatcher, command strings, `codeless run`
  (`rpc.ping`, `doc.parse`, `doc.text`, `--raw`, `--json`, `--batch`)
  and `rpc.discover`. The milestone demo runs. Decisions taken on the
  way are in the contract docs: error kinds `namespace.snake_case` and
  the dispatcher's `rpc.*` kinds, unknown parameters rejected, JSON
  output escapes C1 and bidi controls, offsets count bytes of the
  decoded text.
* Follow-ups:
  * `xtask/src/licences.rs` carries a small hand-written JSON parser,
    because xtask was kept dependency-free. The workspace now has
    `serde_json`; replacing the parser with it is a small cleanup.
  * `cargo xtask deny` fetches the RustSec advisory database over the
    network (cargo-deny's normal behaviour). The scratch tests avoid it
    with `--deny-checks licenses,bans`.
* `prompt.md` and `idea-review.md` are untouched; copies live in
  `fixtures/markdown/`.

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

1. Create the GitLab project, add it as `origin`, push `main`, and
   check that both CI jobs pass there.
2. Continue phase 1: markdown 1 and 2, term 1 and keys 1 in parallel;
   then tui 1. Term 1 and keys 1 have ⚠️ acceptance checks on the real
   terminal chain.
3. Phase 1 ends with a markdown file on screen in the real terminal
   chain, rendered as markless would, with Ctrl-Z working. It tests the
   three things most likely to disappoint: the look, the feel through
   zellij, and testing through commands.
4. Review the plan then. Phase 1 is the first measurement of what a
   point costs.
