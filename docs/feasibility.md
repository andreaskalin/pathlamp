# Feasibility

Status: 2026-09-27, planning session. Based on five research reports in
`research/`, which read primary sources: the markless source, zellij's
key-handling code, crates.io and upstream changelogs. Nothing was built
or run, so everything here is a judgement from reading.

## Verdict

**Feasible, and the markdown half is low-risk.** Every hard part has a
maintained, permissively licensed library. The work is integration and
care, not invention.

The risk is not whether it can be built but whether it stays small
enough to finish. The plan has 228 stories. The first release that
replaces markless is 128 of them.

| Part | Feasibility | Main risk |
|---|---|---|
| Markdown viewing as good as markless | High | Table reflow is the one piece of real algorithm work |
| Browser-like navigation, directories | High | None technical; it is mostly careful state handling |
| Scripting through external programs | High | Keeping the command API stable once scripts depend on it |
| Working through kitty → et → zellij | High, with care | Key bindings that zellij intercepts; behaviour that cannot be tested automatically |
| Old terminals (vt100 class) | Medium | Not verifiable without hardware; tested by asserting on bytes sent |
| Code navigation without a language server | Medium | Name-based, so several candidates; usefulness depends on ranking |
| Language servers | Medium | A substantial client; start-up and indexing latency |
| Web client | High, later | Security of a program that serves files |
| Platforms other than Linux | macOS high; Windows medium | No suspend on Windows; named pipes |

## What makes it feasible

* **The libraries exist.** ratatui and crossterm, comrak, syntect with
  bat's syntax set, ripgrep's own search crates, tree-sitter. All
  permissively licensed, all maintained.
* **markless is MIT and readable.** Its visual conventions and a
  handful of functions can be ported with attribution. Its 113 parser
  tests are a behavioural reference.
* **Read-only removes a great deal.** No undo, no buffers against disk,
  no save semantics, no accidental edits.
* **The owner's complaints are a specification.** Each one was verified
  in the markless source and has a story.
* **Prior art for every design question.** lf for scripting by external
  programs, vim and Helix for jump lists, yazi for filter against find,
  Vimium and kitty for link hints, termimad for table fitting, Helix
  for suspend.

## What the research changed

| Assumption before | Finding | Consequence |
|---|---|---|
| Fix the markdown side through pull requests to markless | Upstream has had no commit since 2026-05-17; issues and pull requests unanswered since | Build fresh |
| Fork markless | It parses and wraps in one pass into flat lines, with no source mapping and no link columns; source files are shown as a fenced code block | Build fresh, with a model and a separate layout |
| crossterm may be too modern for old terminals | It sends fixed sequences and consults no terminfo; that is an advantage on remotes that lack the `xterm-kitty` entry | Keep crossterm; handle capabilities in our own layer |
| The emacs undo key fails in zellij for an unknown reason | Inside zellij, kitty sends keys in a newer encoding which zellij re-encodes; Ctrl-_ appears to be mistranslated, and fragmented input over slow links was a known bug fixed in 0.45.0 | Default bindings avoid such chords; upgrade zellij on remotes |
| Read codegraph's database | Its schema went from version 4 to 9 between the installed release and upstream | Use its command line |
| The `ctags` program is Universal Ctags | On the owner's machine it is the one from GNU Emacs | Detect by feature, not by name |
| Images in the first release | Through zellij they need 0.45.0 or later; never over mosh | Deferred |

## Risks

Ordered by how much they could hurt.

### 1. Scope

Markdown rendering, code navigation, git and search are four products.
The earlier idea review said the same.

*Mitigation.* Phases with demos. The first release is markdown only.
Code navigation starts in phase 5. Every track after phase 3 can be
dropped without harming what exists. Review the plan after phase 1.

### 2. Behaviour that cannot be tested automatically

The owner's everyday chain has three programs between the keyboard and
pathlamp. Automated tests run in a pseudo-terminal and inside zellij and
tmux in CI, but not across Eternal Terminal and a real network.

*Mitigation.* Short manual checklists at the milestones that change
terminal behaviour. A manual redraw key. Every resize is a full redraw.
Tests that feed input one byte at a time, which is how fragmented input
arrives.

### 3. Keys that do not arrive

zellij intercepts nine Ctrl chords and many Alt chords by default. An
emacs profile built the obvious way would be unusable inside it.

*Mitigation.* Every command in a shipped profile is reachable with
unmodified keys. A lint fails the build otherwise.

### 4. The command API becomes a burden

Every feature being a command is the design's strength. It is also a
promise: once scripts depend on a command, changing it breaks them.

*Mitigation.* Stability levels per command. No stability promised
before version 1.0. The reference is generated, so it cannot drift.

### 5. Table reflow

The one place with real algorithm work. Other tools have open bugs here.

*Mitigation.* A cascade with a fallback at each stage, ending in
horizontal scrolling, which always works. Property tests that no cell
text is ever lost.

### 6. Dependencies move

ratatui has about one breaking release a year. crossterm has had no
release in seventeen months, though its repository is active. Helix has
moved to a new terminal library of its own.

*Mitigation.* Only one crate depends on ratatui. All terminal output
goes through one crate of ours.

### 7. One maintainer

Tools of this kind often stall on the long tail of languages and
terminal quirks.

*Mitigation.* Small core, extension through external programs. Language
coverage comes from syntect's and bat's sets, not from us. Old terminals
get plain fallbacks, not special handling.

### 8. Competition

Helix could add a read-only mode. Agent command-line tools could grow
better viewers. markless could wake up.

*Mitigation.* None needed. The tool is for its owner first. If a better
one appears, use it.

## What is not verified

The research marks each of these; the stories that depend on them carry
verification as part of the work.

* Behaviour on real vt100 hardware and on the Linux console's alternate
  screen.
* Whether Eternal Terminal sets the environment variables that reveal a
  remote session.
* The detection of "no shell to return to" before suspending.
* The mistranslation of Ctrl-_ in zellij (inferred from source).
* How Claude Code treats pasted input.
* Size per tree-sitter grammar, and which grammars ship the query files
  needed.
* Start-up time of codegraph's command line.
* Several tmux flags used for sending text.
* The start-up and search time budgets (50 ms to first frame, 100 ms to
  first result) are targets to measure, not findings.

## Size

| | Stories | Points |
|---|---|---|
| Phase 1, first light | 43 | 157 |
| Phases 1–3, the first release | 128 | 460 |
| Everything planned | 228 | 865 |

Points are relative, not hours. There is no measured velocity for this
project yet, so no calendar estimate is given. Phase 1 is the
calibration: when it is done, the cost of a point is known, and the
rest of the plan can be priced.

For comparison, the owner's web shell plan is about 914 points.

## Recommendation

1. Accept the defaults in `decisions.md`, or change them. D1 and D3 are
   the only ones needed to start.
2. Reserve the crate name.
3. Run phase 1. It is 43 stories and ends with a markdown file on
   screen, rendered as markless would, in the real terminal chain, with
   Ctrl-Z working.
4. Then decide. Phase 1 tests the three things most likely to
   disappoint: the look, the feel through zellij, and the method of
   testing through commands. If any of them is wrong, it is cheap to
   find out there.
