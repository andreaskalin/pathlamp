# pathlamp

A read-only terminal viewer and navigator for markdown and source code:
`less` for agentic coding, where the human mostly reads. Rust, single
binary, useful with zero configuration, scriptable from any language
through one command API. See `plan/README.md` for the project plan and
`docs/architecture.md` for the design.

* Project language: English (code, docs, commits, plan, UI texts).
* Process: TDD (Detroit school), **inside-out**: pure library →
  command → CLI → key binding and widget. Demo → MVP → further
  functionality.
* There is no embedded scripting language. Every feature is a named
  command (`docs/command-api.md`, with parameters in
  `docs/command-signatures.md`), and is tested as a command before it
  has a key or a widget.
* Read-only, always. Editing is a handoff to an external program.

## Principles

Andreas's principles (P147). Use them to decide what the rules below do
not settle. When two of them pull apart, or one would change a contract,
say so and recommend; do not choose in silence.

**Finish before starting.**

* The current release goes first: its stories, and serious bugs in the
  released version. Before starting anything else, ask whether it moves
  the current release forward.
* Work on a later release only with capacity that the current one cannot
  use: its remaining work is blocked, or more hands would only wait for
  each other. Pause the later work when it takes machine time, reviews
  or files that the current release needs.

**One theme per release.**

* Each phase has a theme (`plan/README.md`). A new story belongs in it
  only if it serves that theme. If it does not, propose a later phase or
  the backlog, also when it is small and also when Andreas suggested it.
* New code is clean when it is merged. Do not add technical debt to
  finish sooner: make the scope smaller instead.

**Where a bug goes.** Serious means: a security fault, lost data, a
crash, a freeze in normal use, or something broken that worked in the
last release.

| Bug | What to do |
|---|---|
| Caused by the story in work | Mend it in that story, serious or not |
| Serious, in the released version | Mend it on the release branch, for the next patch version |
| Serious, only in unreleased code | A story in the current release |
| Not serious | An entry under "Bugs to triage" in `plan/backlog.md`: what happens, how to see it, where it was found. No story, no mend. Andreas chooses |

**Releases.**

* `main` is always stable and could be shipped: whole stories only, with
  all checks passed. Unfinished work stays on its branch.
* In x.y.z, z is for security fixes and serious bugs only. They are made
  on the branch `release-x.y` and merged into `main` as you go, not
  gathered up. The exception is a security fix, which reaches `main`
  when it is released (`docs/releasing.md`).
* When x.y is released, the version before it gets no more patches.

**Code is a toolbox; behaviour is chosen from outside.**

* Build a capability as a general tool, and let commands and
  configuration decide when and how it is used. Inner code never decides
  policy for outer code: it takes the choice as a parameter. This is the
  idea of dependency injection, and the reason for building inside-out.
* When about to write a key, a limit, an order or a "when X, do Y" into
  the code, first ask whether it can be a parameter of a command, an
  option, or a row in a profile or a table, with today's behaviour as
  the default.
* Each piece of knowledge has one owner, at least within a bounded
  context. Look for what exists before adding a second way.
* Limits: this guides new design and code that a story changes anyway.
  It is no reason to rewrite code that works, to add an option nobody
  has asked for, or to widen a story. The hard rules and safety limits
  below are not configurable. A larger step, such as the TOML files as a
  small language, waits for the study that begins 0.6 (P145).

## Where things live, and what may refer to what

* `docs/` holds stable documentation: it stays true and readable if
  `plan/` is removed.
* `plan/` holds planning and the execution of plans.
* `HANDOFF.md` is the current state only, for the next session: it
  is rewritten at the end of every session and stays under 120 lines.
  What a session did goes to `plan/journal.md`, one dated entry,
  newest first.
* The plan's READMEs and milestone files are indexes, small enough to
  read whole: milestones and stories with just enough context. Working
  notes (adjustment reports, review findings, demo results) go to the
  milestone's `notes.md`, beside its story files.
* `untracked/` holds temporary working files. It is not in git, so a
  clone or a worktree does not have it.

References go one way only: `untracked/` may refer to `plan/`, and
`plan/` may refer to `docs/`. Nothing tracked refers to a file under
`untracked/` (say what it found in words, or move what matters into
`docs/`), and `docs/` does not refer to `plan/`. The references from
`docs/` to `plan/` that exist are left as they are until `plan/` is
removed; do not add new ones.

## Definition of Done

A story is done when all of the following hold:

1. **Tests first, proven by red commits.** New behaviour was driven
   by tests (Detroit-school TDD); tests exist for every acceptance
   criterion. Property tests named in acceptance criteria are
   mandatory. The branch has a `red:` commit per acceptance criterion
   (or group of them): the tests, plus at most stubs so it compiles,
   and the implementation in later commits. `cargo xtask red
   main..<branch>` passes: every red commit compiles and has failing
   tests (P40). A change with no behaviour uses `--allow-none`.
2. **The tests pass** — `cargo xtask ci --affected main..<branch>`, run
   once per story by the orchestrator. The full suite (`cargo xtask
   ci`) runs on `main` before every push. Agents run only the tests of
   the crates they touch.
3. **Format and lint pass**: `cargo fmt --check` and
   `cargo clippy --all-targets -- -D warnings`, zero warnings.
4. **Command exposure.** User-facing functionality is reachable as a
   command through the dispatcher, and so through `pathlamp run` and
   `pathlamp ctl`. It is tested at that level. Key bindings and widgets
   come after, and only call commands.
5. **Acceptance criteria** in the story file are all checked off.
6. **Licences pass**: `cargo deny check`. Every new dependency is
   recorded in `THIRD-PARTY.md` with its licence.
7. **Docs updated** where behaviour or setup changed. The command
   reference is generated, never hand-written.
8. **Plan updated.** The story checkbox in the milestone file is
   ticked; the milestone checkbox in the track's README is ticked when
   the whole milestone is done and demoed.
9. **No dead code or commented-out leftovers**; code matches the style
   of its surroundings.

## Hard rules

These are architectural. Breaking one is a contract change, not a
shortcut (see `docs/execution-guide.md`).

* **Only `pathlamp-term` writes escape sequences.**
* **Only `pathlamp-platform` contains `cfg(unix)` or `cfg(windows)`.**
* **Only `pathlamp-tui` depends on ratatui**, and only `pathlamp-tui`
  and `pathlamp-term` on crossterm.
* **Pure crates do no I/O**: text, model, markdown, source, highlight,
  theme, layout, keymap, git, data, draw.
* **No C dependencies** in the build without default features
  (`--no-default-features`). The default build has the `tree-sitter`
  feature, whose grammars are generated C (D7, P81).
* **File content is sanitised before it reaches the terminal.** A
  viewed file must never be able to emit an escape sequence.
* **The core never assumes rows and columns.** Layout belongs to the
  client.
* **No command blocks the main loop** for longer than a frame. Long
  work is a job.
* **Default key bindings use safe keys.** Every command bound in a
  shipped profile is reachable with unmodified keys; Ctrl and Alt
  chords are aliases.
* **Nothing is downloaded automatically**, and nothing listens on TCP
  in the core.

## Execution

Working method details in `docs/execution-guide.md`. The
non-negotiables:

* One story per git worktree/branch, in the milestone's listed order.
  Subagents implement; **only the orchestrator verifies and ticks** —
  it runs the tests (item 2 above) and goes through the DoD checklist
  before any checkbox is ticked.
* **Red step enforced, not requested.** Every brief requires `red:`
  commits; the orchestrator runs `cargo xtask red` before merging and
  sends back a story whose red commit is missing or passes. At
  milestone end, `cargo-mutants` on the milestone's changed code.
  One agent does the whole story test-first, one red, green, refactor
  at a time; a fresh agent reviews the diff. **Only risky stories
  split roles** (P129): those that touch sanitising, layout's source
  mapping or the main loop. There one agent writes the failing
  acceptance tests, the orchestrator checks them red, and a second
  agent implements without editing them.
* **A story never exceeds 8 points.** If it proves larger during
  execution: stop, split, update the plan — never grind through.
* Before a milestone's first dispatch, its stories are adjusted against
  the code (`docs/execution-guide.md`).
* Subagents get a context pack (story + milestone goal + track README +
  touched contract files), never a bare story file.
* **Contracts** (`docs/architecture.md`, `docs/command-api.md`,
  `docs/command-signatures.md`, the document model, the crate
  dependency table) are never extended by a
  subagent to solve its story — fail loudly and report up.
* **Opus only when the story needs it.** Sonnet is the default for a
  well-specified story, haiku for mechanical work. A story gets opus
  only if it meets a criterion for it in `docs/execution-guide.md`
  ("Roles"), and its **Model** line names that criterion. Check the
  line before dispatch and correct it if no criterion holds.
* **Don't idle.** After a report, go on with the next story in the
  queue; stop only for Andreas's decisions. Stress runs weekly on
  `main` and for stories that change threads, scheduling or timeouts;
  an opus review of each day's merges (`docs/execution-guide.md`).
* Read milestone headers for ⚠️ (human dependencies) before starting a
  milestone; surface them to Andreas immediately.
