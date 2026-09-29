# Decisions

Status: 2026-09-27, planning session; D1 and D3 decided the same day.
Two lists: decisions that are
Andreas's to make, each with a proposed default so that work is not
blocked; and decisions the planner took, which stand unless Andreas
disagrees.

## Open: for Andreas

| Id | Decision | Proposed default | Blocks | Needed by |
|---|---|---|---|---|
| D1 | Licence of codeless | **Decided 2026-09-27: MIT** | — | core 0 |
| D2 | Allow MPL-2.0 dependencies | No, for now | Choice of fuzzy matcher and language server table | search 3, code 4 |
| D3 | Where the repository and CI are hosted | **Decided 2026-09-27: GitLab, public from the start.** macOS testing is open until term 5. | macOS and Windows testing in term 5 | term 5 |
| D4 | Reserve the crate name `codeless` | Yes, now | Publishing | release 2 |
| D5 | Control socket open by default | Yes | Nothing | core 2 |
| D6 | Bundled grammar set and binary size budget | Twelve languages; budget set after measuring | The grammar story | code 2 |
| D7 | Allow generated C for tree-sitter grammars | Yes, as the one exception to "no C" | The tree-sitter tier | code 2 |
| D8 | Level of Windows support | Best-effort: builds and passes a smoke test | Scope of term 5 | term 5 |
| D9 | Default key profile | vi | Nothing | keys 2 |

### D1. Licence

**Decided by Andreas, 2026-09-27: MIT.**

It is compatible with every dependency chosen. The allow-list in
`deny.toml` is about dependencies and does not change: a project under
MIT may depend on crates under Apache-2.0 and the other permissive
licences. Their notices go in `THIRD-PARTY.md`. Code ported from
markless (MIT) keeps its notice.

### D2. MPL-2.0 dependencies

MPL-2.0 is file-level copyleft: linking is allowed, but the source of
those files, and of changes to them, must be published. It is
compatible with a permissive project. The affected choices:

| Dependency | MPL-2.0 option | Permissive alternative chosen |
|---|---|---|
| Fuzzy matching | nucleo (Helix's; better known) | frizbee (MIT) |
| Language server table | Helix's `languages.toml`, about 221 servers | Our own table of about 25 |
| Highlighting with tree-sitter | tree-house | Not needed; syntect |

Saying yes to MPL-2.0 later costs little: the matcher is behind one
wrapper function.

### D3. Hosting and CI

**Decided by Andreas, 2026-09-27: GitLab, for now. The repository is
public from the start.** There is no Mac available, so a self-hosted
macOS runner is not an option.

How macOS is tested is still open, and is not needed before term 5.

Andreas usually uses GitLab, has a local Forgejo, and has two GitHub
accounts: a private one, and one tied to a customer that has nothing to
do with this work. `gh` is not used in phases 1 to 3.

All checks run through `cargo xtask ci`, so the host is a thin
configuration file and can be changed or doubled without rewriting
them.

What each host offers for macOS, as found on 2026-09-27:

| Host | Linux CI | macOS CI |
|---|---|---|
| GitLab.com, free tier | Yes, within a monthly allowance | No. Hosted macOS runners are for Premium and Ultimate, and in beta. |
| Forgejo, self-hosted | Yes, on your own runner | No. The runner is officially supported on Linux only. |
| GitHub, public repository | Yes, free | Yes, free |
| GitHub, private repository | Yes, within 2,000 minutes a month | Yes, but each macOS minute counts as ten: about 200 minutes a month |
| Any host, with your own Mac | | Yes, as a self-hosted runner, if there is a Mac |

**For term 5, two routes to macOS testing, to choose between then:**

1. A push mirror to a **public** repository on the **private** GitHub
   account, whose only purpose is to run the macOS and Windows jobs.
   Free, since the project is public. The customer account is never
   used for this project.
2. GitLab's programme for open source projects. The research found
   that hosted macOS runners are open to it as well as to paying
   tiers. Whether codeless qualifies, and what applying involves, was
   not checked.

Either costs one configuration file of a few lines, because the jobs
only call `cargo xtask ci`.

### D4. Crate name

`codeless` was unregistered on crates.io on 2026-09-27. Reserving it
needs a crates.io account and publishing a placeholder. It is cheap and
cannot be done later if someone else takes the name.

### D5. Control socket by default

The socket is in a directory only the user can enter, and is itself
readable only by the user. With it on by default, scripts and hooks
work without the user having planned for them. `--no-socket` turns it
off.

### D6. Grammar set and size

Proposed set: Rust, Python, TypeScript, JavaScript, Go, C, C++, Java,
C#, Julia, Bash, TOML. The only size figure found in the research is
alarming but for a much larger set: one project grew from 22 MB to
171 MB with 96 grammars. Size per grammar could not be verified. The
grammar story measures first; the budget is set from the measurement.

### D7. Generated C

The rule "no C dependencies" exists so that a static binary stays
trivial to build. Tree-sitter grammars are generated C, compiled by the
build and linked statically; they need a C compiler at build time but
no system library. The static musl build in CI is the test that the
exception has not broken the purpose of the rule.

### D8. Windows

Suspend does not exist there, the socket must be a named pipe, and the
owner does not use it. Best-effort keeps the platform code honest
without costing much.

### D9. Default profile

The owner asked for vi first. A user can set another in one line of
configuration.

## Also for Andreas: not decisions, but actions

| Action | Why |
|---|---|
| Upgrade zellij on the remote hosts to 0.45.1 or later | Fixes for fragmented key input over slow links landed in 0.45.0. The installed 0.44.3 predates them. This is a likely cause of the emacs undo key failing. It also brings images through zellij. |
| Test the undo key: run `kitten show-key -m kitty` outside zellij and `cat -v` inside it, and press Ctrl-/ and Ctrl-_ | The research inferred from zellij's source that Ctrl-_ is mistranslated to a plain `-`, and that Ctrl-/ works. It was not run. |
| Leave `copy_command` unset in the remote zellij configuration | If set, it runs on the remote host and copying never reaches the local clipboard. |
| Run the acceptance checklists on the real chain at the milestone demos that carry one | Automated tests cannot cover kitty → Eternal Terminal → zellij → bash end to end. |

## Taken by the planner

These stand unless Andreas disagrees. Each has its evidence in
`research/`.

| Decision | Instead of | Reason |
|---|---|---|
| Build fresh on the libraries markless uses | Forking markless | Its flat, pre-wrapped line model has no source mapping and no link columns; upstream is dormant. `markless.md` |
| Rust, ratatui, crossterm | termion, termwiz, cursive | The default and best-tested pairing; the only one covering Windows; needs no terminfo on the remote. `terminal-compatibility.md` |
| comrak | pulldown-cmark | An AST with source positions; GitHub-flavoured markdown. Replaceable behind the crate boundary. |
| syntect with two-face | tree-sitter for highlighting | Pure Rust, small, what bat and markless use. `code-intelligence.md` |
| JSON-RPC 2.0, one object per line, Unix socket | msgpack; Content-Length framing; a plain text protocol | Usable from a shell with ordinary tools; structured, so no quoting problems. `external-scripting.md` |
| A hand-written wire layer | jsonrpsee, jsonrpc-core | The first is HTTP-oriented, the second has had no release since 2021. |
| No embedded scripting language | Lua, Rhai, TypeScript | The owner's direction. External programs in any language, through the command API. |
| Threads and channels, no asynchronous runtime | tokio | A deterministic, single-threaded dispatcher is easier to test. Revisit with the language server client. |
| The canonical position is a byte offset; the API also gives 1-based line and column | 0-based, UTF-16 as in the language server protocol | What users and other tools write: `file:12:5`. |
| Directories and result lists are documents | Special cases | History, marks, search and selection then work everywhere. |
| Layout belongs to the client | The core produces screen lines | So that a web client is cheap later. `web-and-navigator-ux.md` |
| Kitty keyboard protocol off | On where available | A viewer does not need it; zellij passes only its first level. |
| Images deferred | Images in the first release | They fail over the owner's everyday chain unless zellij is upgraded, and over mosh always. |
| codegraph through its command line | Reading its SQLite database | The schema changed from version 4 to 9; reading it needs a bundled C library. |
| git through the `git` program | gix, libgit2 | `git blame --incremental` is complete and streaming; gix's blame is not ready. |
| Language servers discovered on the path, never downloaded | Automatic download | Not acceptable on remote hosts without consent. |
| The web client is a separate program | A web server in the core | The core never listens on TCP. |
| Native clipboard through external programs | A clipboard library | Keeps the dependency tree small and free of C. |
| Our own pseudo-terminal test harness | microsoft/tui-test, termlens, testty | Those are young or mid-rewrite; ours is about 200 lines. |
