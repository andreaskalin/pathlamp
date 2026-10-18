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
| D4 | Reserve the crate name `codeless` | **Decided 2026-10-03:** a name cannot be reserved without publishing code. Publish the whole workspace at 0.1 (about twenty `codeless-*` crates, each described as an internal crate with no stable API); test-only crates stay unpublished. crates.io login is GitHub-only: use the private account. | Publishing | release 2 |
| D5 | Control socket open by default | Yes | Nothing | core 2 |
| D6 | Bundled grammar set and binary size budget | **Decided 2026-10-12: scopes first, tree-sitter as a feature.** Ten grammars behind the feature (Rust, Python, TypeScript, JavaScript, Go, C, C++, Java, Bash, TOML; about 10 MB); Julia and C# on the scope tier. Budget: the measured size, revisited at release 2 | — | code 5 |
| D7 | Allow generated C for tree-sitter grammars | **Decided 2026-10-12: yes, behind the cargo feature `tree-sitter`, off by default, on in release binaries.** The default build stays free of C | — | code 5 |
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

**Decided by Andreas, 2026-10-12, after
`research/tree-sitter-consequences.md`: scopes first, tree-sitter as a
feature.** "Negative consequences are what is important, not some no C
dependencies dogma." The outline and name lookup come from the
highlighter's scopes, pure Rust, for every bundled syntax at once,
driven by rule files a user can add; tree-sitter sits behind a cargo
feature, on in release binaries, winning per language where it has a
working query. No one ever gets a build error. The whole replan is P50.

The measurement: the twelve proposed grammars add 22.6 MB to the
binary (14.4 MB today), of which Julia and C# are 12 MB, and neither
has a usable `tags.scm` (C#'s is rejected by `tree-sitter-tags`;
Julia's crate ships none). Their scope outlines looked fine (92 and 30
entries). So the feature covers **ten**: Rust, Python, TypeScript (with
TSX), JavaScript, Go, C, C++, Java, Bash, TOML, about 10 MB; Julia and
C# stay on the scope tier. A default Andreas can revisit: adding a
grammar is one dependency, one registry line and one query.

Languages he may want later (awk, Kotlin, a Lisp) cost a rule file
each on the scope tier, in the configuration directory or shipped; no
rebuild. "No rush."

### D7. Generated C

**Decided 2026-10-12: yes, behind the cargo feature `tree-sitter`.**
The rule "no C dependencies" exists so that a static binary stays
trivial to build, and it stands: the default build has no C, so `cargo
install` and the musl build are as they were. The feature compiles the
grammars' generated C with `cc` and links them statically; it needs a
C compiler at build time and no system library. It is on in the
release binaries the project ships, whose users build nothing. The
`linux-musl` CI job builds with the feature and `musl-tools`
installed, the proof that the exception keeps the purpose of the rule;
the glibc job builds without it, the proof that the default needs no
C. `CLAUDE.md`'s hard rule is unchanged.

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

## Taken after phase 1 (2026-10-03)

Phase 1 settled where things live (the main loop, view state and the
virtual client are in `codeless-tui`; client commands are registered
through `Session::with_extensions`). A review of the phase-2 stories
against that code found the questions below. They were decided by the
orchestrator, recorded in the contracts, and the stories were
corrected. They stand unless Andreas disagrees.

| Id | Question | Decision |
|---|---|---|
| P1 | Who holds the cursor and the view that history, marks, the directory cursor and breadcrumbs need | **The session holds the current location** (document, cursor `pos`, `view`), in source terms. The client moves the cursor and reports it with `nav.update`, which pushes no history. Commands that move (`nav.*`, `mark.jump`, `dir.enter`, `dir.up`, `doc.open`) set the location and raise its generation; after every dispatched command the client compares the generation and, if it changed, shows the current document at the location. With several clients the last report wins. |
| P2 | `Location.view` | `{ top_line, hscroll }`: the top as a 1-based source line, so it survives a resize. |
| P3 | Two holders of the open document (the client's `open_file`, the session's `doc.open`) | One: the view shows the session's current document. The client opens files with `doc.open`. Story "view follows the session" in core 2. |
| P4 | Documents keyed by id or path | By resolved absolute path, as the signatures say. |
| P5 | How socket traffic reaches the main loop without `codeless-rpc` depending on core or tui | The server hands each line to a sink the binary supplies; the main loop gains an event that carries a line and a reply channel and runs `wire::handle_line`. The crate table is unchanged. `codeless-platform`'s `ipc` exports its own listener and stream types. The line event is added by the story "main loop in the core" (P21). |
| P6 | Does `codeless FILE` open a socket in phase 2 | Yes (D5); story "viewer socket" in core 2, with `--no-socket`. |
| P7 | `events.*`: registry commands or connection-level | Connection-level, handled by `codeless-rpc`. They are also registered, so that `rpc.discover` lists them; dispatched without a socket they return 1004. |
| P8 | A typed count before a command that takes no `count` (`5 q` did not quit) | The count is dropped when the bound command's schema has no `count`. |
| P9 | Where key profiles live before `codeless-config` (core 3) exists | TOML data in `crates/codeless-keymap/profiles/`, embedded with `include_str!`, parsed in `codeless-keymap` (pure: it parses a string). The loader keeps raw entries so that the lint sees duplicates. New story "profile data and loader" in keys 2. |
| P10 | Bindings that take the typed key as a parameter (`m a` sets mark `a`) | A binding may end in the pseudo-key `<char>`; `{char}` in its command is replaced by the key typed there. |
| P11 | A new bare `z` for suspend; emacs `ctrl-c` and `ctrl-h` prefixes | No bare `z`; Ctrl-Z stays suspend, and the lint counts `:` (the command prompt) as its unmodified path, as for Ctrl-L. No `ctrl-c` or `ctrl-h` prefixes in the emacs profile. |
| P12 | The breadcrumbs toggle needs `config.toggle` (core 3, phase 3) | In phase 2 the bar is always shown. The option and its key arrive with core 3. |
| P13 | External URLs need `clip.copy` (term 3) and `config` (core 3) | In phase 2 `nav.follow` on an external URL returns it and does nothing else; the client shows it in the message line. Copying and the open policy move to term 3. |
| P14 | `nav.follow`'s result for targets that are not a location | `{ kind, location?, url? }`. |
| P15 | Link checking | `doc.links check=true` asks the registered link resolver, as the architecture says. Link-check creates that extension point; navigation registers the resolver. |
| P16 | Where `Location` lives | `codeless-model`, with `codeless_text::Pos`. |
| P17 | A cursor for directory documents (`dir.next`, `dir.select` exist nowhere) | The session cursor of P1. A directory is a document; the cursor moves with `view.*` like in any document. |
| P18 | Commands the stories need that the signatures lack | Added: `nav.update`; `toc.expand` and `toc.collapse`; `view.info` reports the document area. `hints.type key` is one key per call. `nav.follow` takes no "other pane" flag. |
| P19 | Jobs | The long-running test command is registered by tests through `with_extensions`, never shipped. `job.wait` waits in the connection thread on the job's completion event, never in the main loop. A finished job is kept until a hundred newer jobs have finished. Timeout and cancellation are both 1005. |
| P20 | Small points the story edits raised | `nav.update` does not raise the generation. A specific key binding wins over `<char>`. Panes use existing key contexts (history: `results`; help: `document`). `doc.text` and `doc.blocks` default to the current document too. `nav.follow` on an image returns `path`, `width`, `height`. `session.list` and `job.wait` are answered outside the dispatcher, like `events.*`. If `codeless FILE` cannot bind its socket, it shows a message and runs without one. |
| P21 | Phase 1 put the main loop in `codeless-tui` | **Moved to `codeless-core`** (Andreas, 2026-10-03), as the first story of core 2. The terminal and virtual clients plug in through a front-end trait; the core still depends on no terminal crate. Sockets, jobs, events and file watching are then core matters, tested without a terminal. |
| P22 | Two viewers that want their own position | **One position per session; separate positions mean separate sessions** (Andreas, 2026-10-03), as in screen, tmux and zellij. The client reports its cursor to `nav.update` as a byte `offset`, so a cursor on a wrapped row comes back to that row. |
| P23 | `term.suspend` with no terminal entered and no job-control shell (a headless session on a CI runner, `codeless run` under `setsid`): 1004 or 1006 | **1006, no terminal**: the more basic answer, and the same on every machine. 1004 is for an entered terminal with no shell to return to (the viewer as a zellij pane's direct command). Phase 1 had the opposite order; GitLab CI found it. |
| P24 | The emacs profile moved a line only with the arrows (`ctrl-n`/`ctrl-p` are zellij's), but keymap-lint requires a letter for line movement in every shipped profile | **`j` / `k` in the emacs profile too**, as in vi and less (orchestrator, 2026-10-04; Andreas may pick other letters). `n` stays `search.next`. |
| P25 | How a check command (keys.lint) reports failure so `codeless run` exits non-zero | **Error 1007, check failed**, with the report in `data`; 1000 stays for bugs. (orchestrator, 2026-10-04) |
| P26 | Pane focus is client state, but the key resolver (core) needs the active key context | **The client sets the core's key-context stack** through a Rust API, `Session::key_contexts_mut`, not a protocol command. The focused pane's context sits above `document`; overlays (hints, prompt) push on top and must be closed before focus changes, since the pane layer pops only its own entry. (orchestrator, 2026-10-04) |
| P27 | `dir.up` from a directory opened directly (no memory): first entry, as the story had it, or the directory just left | **Always the directory just left**, the papercut Andreas named in `prompt.md`; memory, then the first entry, only when that entry is not listed. `dir.enter` keeps its per-directory memory. (orchestrator, 2026-10-04) |
| P28 | The signatures have no command to move a selection in the TOC pane | **The TOC has no cursor of its own**: its selection is the heading at the reading position. In the `toc` context `j`/`k` are `view.goto target=heading`, `enter` returns focus to the document, left/right fold. A pane cursor (`toc.move`, `toc.select`) would be a contract change; revisit if the history or help panes need one (resolved by P29). (orchestrator, 2026-10-04) |
| P29 | The dir pane needs `dir.*` (which act on the current document) while a file is being read; the history pane and `pane.find` need a selection that P28 did not give panes | **Two kinds of pane.** A pane that shows a session document (`dir`, later `results`) has no selection of its own: it is the session cursor, moved with `view.*`. A pane that lists what the client fetched (`history`, `help`) has a client cursor, moved with `pane.move` and picked with `pane.pick` (new, view layer). The `toc` keeps P28. **The directory is current exactly while the dir pane has focus**: focusing it dispatches `dir.up`, which from a file opens its directory with the cursor on the file (a jump); leaving it dispatches `nav.goto` back to the file at its line and top (a jump), so history stays lossless and `nav.back` re-enters the listing. `dir.enter` on a file entry opens the file. The client keeps two document views (area and dir pane). `codeless-tui` may use `codeless-nav`'s list functions. Cost: a glance at the dir pane adds two history entries. New stories nav 3 up-and-enter, tui 3 two-document-views. (architect, accepted by the orchestrator, 2026-10-04; Andreas may revisit) |
| P30 | The breadcrumbs bar's story counted link follows ("three links, three entries"), but `nav.breadcrumbs` returns the path from the project root and the heading trail | **The bar draws `nav.breadcrumbs`**: the path segments, then the heading trail. After each follow it matches that command's result for the then current document. The chain of follows is the history pane's job. (orchestrator, 2026-10-04) |
| P31 | The history pane's `esc` must close it, but `pane.close` needed a `name` and the `results` context is shared by several panes; `end` had no way to say "the last entry" | **`pane.close` takes `name?`**, default the focused pane, so `esc` in `results` is `pane.close`. **`pane.move index` may be negative**, counting from the end: `end` is `pane.move index=-1`. (orchestrator, 2026-10-04) |
| P32 | The real-chain check (2026-10-05): `esc` closed the history pane, left the dir pane and did nothing in the toc; closing history after a pick took `g h` then `esc` | **One rule for every pane.** The pane's own key opens it with focus when closed and closes it when open, focused or not. `esc` in a pane leaves it: focus to the document, the pane stays open. `w` and `T` move focus without opening or closing (`T` opens the toc without focus when it is closed). The history pane stays persistent and keeps `g h` in vi (a single `h` would clash with the dir and toc panes' `h` and with horizontal scrolling); revisit after use. (Andreas, 2026-10-05) |
| P33 | `enter` in a directory shown in the document area (reached by a link) did nothing: it is `view.follow`, which needs a focused link | **`view.follow` with no focused link in a directory document enters the entry under the cursor** (`dir.enter`). A focused link still wins. (orchestrator, 2026-10-05) |

## Taken in phase 3 (2026-10-05)

| Id | Question | Decision |
|---|---|---|
| P34 | syntect and two-face pull in bincode 1.3.3, flagged unmaintained (RUSTSEC-2025-0141) | **A narrow ignore in `deny.toml`** (Andreas, after a look at the alternatives). syntect's `parsing` itself stores contexts as bincode, so no feature removes it; YAML loading adds yaml-rust (also unmaintained); every broad-coverage highlighter without bincode needs C or an unallowed licence. bincode only decodes dumps compiled into the binary. Revisit when syntect ships PR #694 (wincode) and two-face follows, when a vulnerability is filed against bincode 1.x, or if codeless loads syntaxes at run time. Fallback: vendor syntect 5.3 with the #694 backport (measured: identical output, +29 KB). |
| P35 | crossterm's input parser turns terminal query replies into keystrokes | **codeless-term reads `/dev/tty` itself** with its own decoder, which yields crossterm `KeyEvent`s so the key layer is unchanged. Replies are recognised only by reply-shaped prefixes; anything else decodes as crossterm did. A lone Esc resolves after 100 ms. Bracketed paste never times out. Consoles (`linux`, `vt*`, `ansi`, `dumb`) are not queried. |
| P36 | Options without a consumer yet | Registered with "not yet in effect" in their description, so files and `CODELESS` can name them; `config.dir` dropped (a file cannot move the directory it lives in). |
| P37 | Where the prompt's editing state lives (`prompt.edit`) | **In the client (`codeless-tui`)**, with tui-input; the line being edited is client state like the cursor of a pane, and the core may not depend on terminal-side crates. Completion stays a core function (`prompt.complete`), so a later client completes identically and edits with its own widget. `prompt.edit` adds `move_line` and `history` to the story's actions. |
| P38 | `codeless DIR` and `doc.open` on a directory failed with "Is a directory" | **`doc.open` on a directory opens the directory document** (as `dir.open`); `codeless DIR` and `render DIR` follow. Story tui 8, open-directory. (orchestrator, 2026-10-05) |
| P39 | Paragraphs kept every source line ending, unlike markless and CommonMark | **Soft breaks join as a space by default**; `break` gains `hard` in the document model; option `view.join_lines` (default true) keeps source line endings (Andreas: optional, default on). A reading-width cap (`view.max_width`) is wanted, not urgent: backlog. Story tui 8, join-soft-breaks. (2026-10-05) |
| P40 | Subagents skipped TDD's red step, though briefed to use the test-driven-development skill | **Red commits, checked by the orchestrator.** Every story branch has a `red:` commit per acceptance criterion (or group): tests, plus at most stubs so it compiles. The orchestrator runs `cargo xtask red main..<branch>` before merging: each red commit must compile and fail. A missing or passing red commit sends the story back. `cargo-mutants` on the changed code at milestone end; split test-writer and implementer agents for stories touching sanitising, layout mapping or the main loop. Rule in `CLAUDE.md`. (Andreas, 2026-10-06) |
| P41 | The render-ansi story wanted `--color=auto\|always\|never`, but the global `--color` already overrides the colour depth (`none\|16\|256\|rgb`, env-caps) | **One flag, both kinds.** The global `--color` takes `auto\|always\|never\|none\|16\|256\|rgb`. `auto` (default): colour only when output is a terminal, at the detected depth. `always`: colour even when piped, at the detected depth but at least 16, so it beats `NO_COLOR` and a monochrome `TERM` (no-color.org: command-line flags override `NO_COLOR`). `never`: no escape sequences at all. A depth value is `always` at that depth; `none` keeps bold, underline and the other attributes. In the viewer `always` and `never` act as the detected depth and `none`. `codeless caps` reports the override as before. (Andreas, 2026-10-06) |
| P42 | `tab` in the command prompt must complete the open prompt's line, but a profile binding is a plain command string and `prompt.complete` takes `line` and `cursor` | **`prompt.edit` gains the action `complete`** (client): it calls `prompt.complete` with the prompt's line and cursor and inserts the part of `prefix` after the longest tail of the text before the cursor that `prefix` starts with. Completion stays in core (P37); `prompt.complete`'s signature is unchanged. Story tui 4, command-prompt. (Orchestrator, 2026-10-06) |
| P43 | The help pane cut every line at the pane's width (tui 4 demo); Andreas wants a quick glance at the keys and a reference behind it, no popup, and `q` to leave help rather than quit | **Help is a generated document with a key sheet in front.** `help.open` (new namespace) makes a `help` document current, as `dir.open` and `search.filter_lines` make theirs: id and path `help:keys`, kind `help` (new document kind; its blocks are ordinary markdown blocks). It starts with the key sheet (one row per command string in effect: first key and label, grouped) and continues with the reference (every alias, command string, origin, summary). `help.open` takes `context` (default `document`: the context whose keys come first) and `columns` (1 to 4, default 1: how many groups stand side by side in the sheet; the client chooses it from its width and opens again after a resize, so the core still knows nothing of rows and columns). **New key context `help`**, in effect while the document area shows a `help` document and has focus; it falls through to `document`. The profiles bind `q` and their help keys there to `nav.back`, so the help key toggles and `q` leaves help; a second `q` quits. **`help` is no longer a pane.** Labels are data: `profiles/labels.toml` maps a command string to a group and a label, shared by all profiles; `keys.effective` reports `label` and `group`; `keys.lint` fails on a shipped binding without a label. The one-line hint bar is dropped (fifty bindings do not fit, and the key space is not hierarchical at rest); after a prefix the status line may list continuations (tui 10). Stories tui 9 help-readable, key-labels, key-sheet. (Andreas and the orchestrator, after an independent design pass by Fable, 2026-10-10) |
| P44 | Following an external URL must copy it or hand it to a program the reader chose, and never open a browser by itself (term 3, external-url-policy). The URL is file content. | **The client applies the policy, with three rules.** (1) A URL holding a control character or a bidi control is refused for copying and for a command; the message line says `refused` and shows it with those characters replaced. A silently altered URL is worse than a refusal. (2) The `command` policy runs only `http`, `https` and `mailto` URLs; others are shown. `nav.external_command` is split on whitespace into a program and fixed arguments, the URL is the last argument, there is no shell, and the program is started, not awaited. (3) `ask` is a yes/no question in the status row, answered by one key (`y` yes, anything else no); it is client state, not a `prompt.open` kind, and it never runs the command. Keys only call commands, so the answer is a command: **`view.answer answer=yes|no`** (client; 1002 `view.no_question` when none is open; on yes it returns what the asked action returned, on no `{}`), and there is a **key context `ask`**, in effect while a question is open, falling through nowhere: the profiles' base layer binds `y` to yes and every other key, `esc`, `enter`, `tab` and `space` included, to no. The first implementation answered through `hints.type`; that overloading was rejected. To start the program, **`codeless-tui` may depend on `codeless-platform`** (dependency table). `nav.follow` itself stays inert (P13). (Split roles: the test author proposed the rules, the orchestrator accepted them, 2026-10-10; Andreas may revisit.) |
| P45 | A keyboard selection is line by line: the view has a cursor line and no column, and the document context's keys (`w` next pane, `b`, `f`) are not to be taken for a cursor (Andreas: "we are not implementing a new vi clone", next pane matters more) | **A cursor mode, entered on purpose.** `view.column` turns a column cursor on: a character of the cursor line drawn reversed, kept as a source offset, moved over what the view shows (never onto markup that is not drawn, a gutter, a frame or a rule). New key context **`cursor`**, in effect while the column cursor is on, falling through to `document`: there `h l w b e 0 $ j k` and `f`/`t` plus a character move it (`view.goto` targets `char`, `word`, `word_end`, `line_start`, `line_end`, `find`, `till`), `v` anchors (`sel.start mode=char`, which now anchors at the cursor), the same motions extend, `y` copies and leaves, `esc` leaves. `select` stays the context of a selection made with the mouse or by lines, so `w` is still "next pane" after a drag. Entry: `v` in vi and emacs, `esc v` in less (`v` is less's editor key); `V` stays "select lines". No `sel.move` or `sel.anchor`. Milestone tui 11. (Andreas and the orchestrator, after an independent design by Fable, 2026-10-11) |
| P46 | Every mouse drag overwrote the clipboard on release, so text only marked while reading (a secret on the screen, say) left the machine and filled clipboard histories | **A drag selects; it copies only when asked to.** Option `tui.copy_on_select`, boolean, default false. The selection stays after the release in both modes and ends with a click, `esc`, a new drag or `y`. Copying to the primary selection (OSC 52 `p`) was considered and dropped: zellij and mosh would turn it into a clipboard write unseen. (Andreas, 2026-10-11) |
| P47 | Nothing could toggle mouse reporting: `term.mouse` with `enabled` omitted reports the state | **`term.mouse toggle=true`** flips it. Bound to `M` in all three profiles: a sequence under `ctrl-x` alone fails the safe-keys lint, and `M` is unbound everywhere. (Andreas, 2026-10-11) |
| P48 | Andreas tried the cursor mode and line selection (2026-10-11): `f` plus a character could not be typed in the mode (after 50 ms the document's `f` ran); `V` and a triple click took source lines, arbitrary pieces of the rows of a joined paragraph; `j`/`k` scrolled the text under the cursor so a selection's start left the screen; `0`/`$` went by source line; the cursor vanished on empty lines; `/` left the mode | **Selecting follows what is seen.** (1) *The innermost key context wins*: its fallback is asked only for a sequence the nearer context neither binds nor begins (`docs/architecture.md`). (2) *A line, when selecting, is a row as drawn*: `sel.start mode=line`, a triple click, `line_start`, `line_end`, `find` and `till` go by the row. (3) *In the mode the cursor moves, the text stays*: new target `view.goto target=row` (`j`, `k` in `cursor`), and every motion of the column cursor scrolls only when the cursor would leave the view. `sel.start` turns the column cursor on, so `V` from the document enters the mode with rows selected. (4) The column cursor shows on a row with nothing drawn, as one cell at its start. (5) A search made in the mode keeps the mode and puts the cursor on the match; `n` and `N` move it there. Other jumps still leave. Stories tui 11 innermost-context, rows-and-cursor, search-in-mode. (Andreas, 2026-10-11) |
| P49 | code 1's stories on tabs and long lines were written before the code: tabs are expanded by the client's layout, not by `doc.parse`, so the width a file's `.editorconfig` gives had no way to reach the client; highlighting is a job, so a guard on long lines cannot live in parsing alone; the story's default width of 8 differed from the layout's 4 | **Two fields in the document model, both serialised only when set**: `tab_width` on a document (from `.editorconfig`: `tab_width`, else a numeric `indent_size`; read by `codeless-fs` with ec4rs, since `codeless-source` is pure) and `guarded: true` on a `line` block longer than `source.long_line_threshold` bytes (default 20 000), which the highlighting job skips, in markdown code blocks too. **The default tab width stays 4 everywhere**; option `tabs.width` (1 to 16) sets it for every kind of document, and a document's `tab_width` wins over it. `charset = latin1` is honoured when a file is decoded; UTF-16 is not read. (Andreas, 2026-10-12) |
| P50 | code 2 was planned as "the tree-sitter tier": twelve grammars of generated C in the default build, against the hard rule, and the research (`research/tree-sitter-consequences.md`) found 22.6 MB of binary, two grammars without a usable query, a musl job that breaks without `musl-tools`, and that the highlighter's scopes already give an outline as good as the tags for Rust, Go, Python, C and JavaScript | **Scopes first, tree-sitter as a feature** (Andreas, 2026-10-12; D6, D7). (1) *The scope tier*: `codeless-highlight` extracts symbols from the scope stack of the same syntect pass that highlights, by a **TOML rule file per language** (`crates/codeless-highlight/rules/<language>.toml`, embedded; `[[definition]]` and `[[reference]]` rows of `scope`, `kind`, `within?`; `[ignore]` `scopes` and `names`); a user adds or replaces a language's file in `<config>/rules/` with no rebuild, `sym.rules` prints the one in effect; raw scopes never leave the crate. (2) *One type*: `Symbol { name, kind, role, location, extent?, level }` in `codeless-model`, with one closed `kind` vocabulary for every source (architecture, Symbols). (3) *The cost*: an open `source` document's symbols come from its highlighting job, no second parse; `doc.outline` and `sym.outline` answer `complete: false` and nothing until it finishes, then `sym.upgraded` (`command: sym.outline`) carries the outline, which the contents pane reloads on; `sym.outline path=` on a file not open extracts in the calling thread, as `doc.parse` parses, for `codeless run`. (4) *Shape*: `doc.outline` on a `source` document gives the symbols as headings (`level`, `slug`, `text`, `location`, plus `kind`), so the pane and `view.goto target=heading` (`] ]`) work for code with no new command; `sym.outline` gives the `Symbol`s. (5) *Commands*: `sym.index` (a job; the cache under the cache directory, keyed by root, invalidated per file by mtime and size and wholly by a change of rules or extractor), `sym.search`, `sym.definition` (one candidate followed, several opened as a `results` document, as nav 4 does for a bare file name; with no parameters, the identifier at the session cursor), `sym.references` (a `results` document), `sym.rules`. (6) *Crates*: `codeless-index` may depend on `codeless-highlight`; the project walk the index needs is `codeless_fs::walk`, shared with search 2 whichever lands first. (7) *Tree-sitter* is its own milestone, code 5: cargo feature `tree-sitter`, off by default, on in release binaries; ten grammars (D6), queries from the grammar crates (MIT) or our own, never Helix's (MPL-2.0); a user overrides a `tags.scm` in `<config>/queries/<language>/`; `tree-sitter-tags` kinds map to the one vocabulary; the `linux-musl` job installs `musl-tools` and builds with the feature. `CLAUDE.md`'s hard rule needs no change: the default build has no C. (8) *Deferred* to the backlog: user `.sublime-syntax` files (syntect's YAML loading brings yaml-rust, P34), identifiers in code and comments as links, the enclosing symbol in the breadcrumbs. (Architect, from Andreas's decision; the rule format, the kind vocabulary, the keys `g d`/`g r` and the ten languages are his to revisit.) **Added the same day, by the orchestrator, for Andreas to review with the rest:** a rule may have `after` and `before`, lists of literal texts that the nearest stretch before or after the name on the same line must equal (story rule-neighbours). The first rule files found no Rust or Julia constant (the name has the scope of its uses) and no call through a path (`Point::new`, where the name has no scope of its own). No patterns, no negation, nothing across lines; a rule on a language's base scope must have one of the keys. |
| P51 | On the real chain (2026-10-13) `y` inside a zellij session that had been started on the remote desktop itself copied to the desktop's clipboard, not the laptop's: `auto` saw the pane's environment, which is the session's start (`DISPLAY=:0`, no ssh variables), not where the reader sits | **Inside a multiplexer `auto` copies both ways.** Outside one (`ZELLIJ`, `TMUX` and screen's `STY` unset or empty) the rule of 2026-10-10 stands. Inside one the environment is no evidence, so the copy goes by OSC 52 and, when a display is set or the platform has a clipboard without one (macOS, Windows), by the native program as well: mechanism `osc52+native`, which is also a value of the option `clipboard`; with no display on a Unix, `osc52` alone. The cap applies once, to the text. The copy succeeds when either leg does; a leg that failed while the other went is in the result (`failed`: mechanism, kind, message), so a missing native program is no error there; both failing is the OSC 52 leg's error with the native leg's in `data`. P44's "one copy uses one mechanism" holds for the named mechanisms and is amended for `auto` inside a multiplexer and for `osc52+native`: both legs carry one text, so the race it warned of is harmless. tmux passes OSC 52 only with `set-clipboard on`, zellij unless `copy_command` is set; the guide says so with the stale-environment explanation. Story term 3, clipboard-in-a-multiplexer. (Andreas, 2026-10-13, demo; the rule by the orchestrator at his request) |
| P52 | `codeless --profile emacs` gave the vi keys (2026-10-13): `--profile` layers a configuration profile (`profiles/NAME.toml`), and the key profile could be set only in a running session with `keys.profile` | **Option `keys.profile`** (`vi`, `emacs`, `less`; default `vi`, D9), set in a file, a configuration profile, `--set` or `config.set`, in effect from the start; `--keys NAME` is short for `--set keys.profile=NAME`, as `--mouse` is for `term.mouse`. `CODELESS` cannot set it (letter flags without values). The option is the source of truth: `keys.profile name=` sets it, and the keymap follows it at start-up, after `config.set` and on `config.reload`. An unknown name is an invalid value, reported as any, and the layer below stays. Under the reserved `keys` table a sub-table is a context, a plain value an option. The `[keys.<context>]` layer applies over whichever profile. The help of `--profile` and the issue for a missing `profiles/<key profile>.toml` point to `--keys`. tui 10's active-profile is adjusted to the option. Story keys 3, key-profile-option. (Andreas, 2026-10-13) |
| P53 | The tui 11 demo passed but for two things (2026-10-13): a blank row inside `V j j` was not marked, and `j`/`k` stopped on one of two blank rows above a heading (the layout's second blank stands for the heading's start, which is drawn below, so it was no row to stand on) | **Every blank row is a row** (amends P48, points 3 and 4): `row` stops on every layout line with no runs, the layout's own spacers included; frame rows and rules are still stepped over. A blank row inside a selection shows one marked cell, in either mode, "the vim behaviour". A selection stays a range of the source: a row contributes what it shows, an empty source line its line end, a spacer nothing, so a row selection over a spacer yanks nothing extra, and one of spacers alone is empty. Accepted and kept: the cursor is invisible on a frame row or a rule, where the pager's motions may leave it (a copy takes the code, not the frame), and on a cell reversed already it shows by bold and underline flipped. `codeless-layout` is unchanged. Story tui 11, blank-rows. (Andreas, 2026-10-13, demo) |
| P54 | ext 2's editor table (not yet built) named nine editors, keyed the lookup by the basename of the whole `$EDITOR` value, passed the line only, and opened an unknown editor with no position. Andreas (2026-10-13): the editors to meet are the terminal ones on Linux and macOS, `nano` included because it is many distributions' default, and macOS needs strong support | **`+LINE` for the unknown, the table for the rest.** `$VISUAL`/`$EDITOR` is split into words and the lookup keyed by the first word's basename less a Windows executable extension, so `code --wait`, `emacsclient -t` and `notepad++.exe` resolve. The table covers `vi`, `vim`, `nvim`, `hx`, `emacs`, `emacsclient`, `nano`, `pico`, `micro`, `kak`, `joe`, `mcedit`, `code`, `cursor`, `windsurf`, `zed`, `subl`, `notepad++`, each with its line-and-column form as far as it has one, verified against the editor's own documentation when the table is built; an editor not in it gets `+LINE`, as less's `LESSEDIT` default has done for any editor. The column (`CODELESS_COL`) is passed where the form takes one; a row may say "no position" (`notepad`, which would read `+LINE` as a file name). macOS 13 and later ship pico under the name `nano` (no column), and no emacs. The table is data, `crates/codeless-ext/editors.toml`, with a user `<config>/editors.toml` replacing entries by name and the documentation's table generated from it, as P50's rule files; an entry carries `verified = false` instead of a code comment. Milestone ext 2, story open-in-editor, 3 → 5 pts. (Andreas, 2026-10-13) |
| P55 | ext 2's open-with story returned 1003 for a file kind with no configured rule, so a reader on a Mac had to write a rule before a PDF would open, and its examples named only `xdg-open`, which macOS lacks | **No rule means the platform's opener**: `xdg-open` on Linux and the BSDs, `open` on macOS, `cmd /c start "" FILE` on Windows (`start` is a `cmd.exe` builtin, and codeless runs programs without a shell), run `async`; a configured rule for the kind wins. The opener's name is `codeless-platform`'s to know and reaches the command through `codeless-core`. Only a file the classifier cannot place returns 1003. Story ext 2, open-with. (Andreas, 2026-10-13) |
| P56 | goto-definition (code 2) raised three things (2026-10-13): `g d` made the vi key sheet one row longer than an 80x24 screen; in the less profile's cursor mode `t <char>` (till) hid `t`, the profile's key for go to definition, in the only place where the cursor is on a name; and before the project is indexed a name defined once in the open file is followed at once though the project may define it elsewhere | **(1) 80x24 does not constrain the key sheet**: it may be longer than the screen there ("a theoretical form factor, not typical"); nothing is dropped from it and the groups keep their order. The sheet's budget of 48 entries is reached with `g r`; the next key after that needs a decision. **(2) The less profile's cursor mode has no till**: `t <char>` and `T <char>` go from its `cursor` context, so `t` and `T` there are go to definition and references, less's own tag keys; vi and emacs keep till. So the cursor mode's keys are no longer the same in every profile (P48). **(3) A single candidate is followed even when the answer is not complete**; a follow-up story makes the client ask again by itself when the index it started has finished, unless a key was pressed meanwhile. (Andreas, 2026-10-13, after a second opinion by Fable on all three; the group reorder Fable proposed for (1) was not taken.) |
| P57 | nav 4 (implicit links), adjusted against the code on 2026-10-14: a path in prose becomes a link only after a check against the filesystem, which runs as a job, so the links come after the document; a bare name can match several files; agents write partial paths; a mention can name a line past the file's end | **(1) `doc.links` says `complete`**, false while the document's `doc.implicit_links` job runs or has not been collected, as `doc.outline` does (P50). When the job ends, `doc.finished` (`command: doc.implicit_links`) is published and the viewer lays the document out again in that turn, so the links show and `tab` reaches them; a written link keeps its id, implicit ones are numbered after. Under `codeless run` the check runs in the calling thread and the answer is complete. **(2) A name with several matches** is a link; `nav.follow` on it opens a `results` document of the matches as a jump and returns `kind: location`, as `sym.definition` does with several candidates; no new kind. **(3) The suffix match** applies also to a mention with a directory part that does not resolve as written (`commands/doc.rs`). **(4) A line past the end** stays -32602 on `nav.follow`; no clamping. (Andreas, 2026-10-14) |
| P58 | markdown 5 (live documents), adjusted against the code on 2026-10-15: coloured input needs its SGR colours on spans, which carry only a class; a file beyond what memory allows needs a paged text store, a document-model change; reading a pipe still being written is a story of its own; copying coloured input meets "never discard text" | **(1) A style on the span (option B)**: `Span` gains `style?` (`fg?`, `bg?` in the theme's colour text form, and `bold`, `dim`, `italic`, `underline`, `strike`, `reverse`), serialised only when set; `Run` gains `style?`, merged over the class's theme style by the client; lossless for 256 colours and true colour. **(2) No paged store in this milestone**: large-files makes the layout compact and viewport-layout lays out what is near the view; files beyond memory go to the backlog. **(3) stdin-streaming stays in the milestone**; no follow mode as `less +F` (backlog). **(4) `doc.text` and a yank of coloured input give the sequences sanitised** (`^[[31m`), never raw. (Andreas, 2026-10-15, the recommended defaults) |
| P59 | viewport-layout (markdown 5): `view.info`'s `top`, and `view.scroll`'s result, count layout lines over the whole document (`percent` was never at risk: it counts source lines), which a viewer that lays out only a window of blocks no longer knows | **Option A: a height pass.** The client measures every block's height at the current width and options (no runs, no position map, no styling), so `top` stays exact and no contract changes; the window does the expensive layout. viewport-layout splits in two (the window with pager motions and jumps; then the column cursor, selection, mouse, hints, TOC and record view on the window), each at most 8 points. Option B, `top` by source line, was not taken: a contract change that would alter what scripts and existing tests see. (Andreas, 2026-10-15, the recommended default) |
| P60 | search 2 (project search), adjusted against the code on 2026-10-15: nine questions on the matcher, the results document, its events, the ignore rules, the list's shape, where history lives, two options, recording a recall, and the speed target | **(1) One matcher, no `grep-*` crates**: `codeless_search::matching_lines` over `regex` and `codeless_fs::walk_while` over `ignore`, for every search; a faster engine can replace the matcher later inside `codeless-search` with no contract change. **(2) One results document, `results:search.tree`**: a new search cancels a running one and replaces it; several result lists, as Visual Studio keeps, may come later as an added parameter, when a reader misses them. **(3) A growing list publishes `search.progressed` only**, never `doc.reloaded`. **(4) `ignore=false` turns off `.gitignore`, `.ignore` and hidden files together**; `.git` is never entered; a separate switch for hidden files, or for searching inside ignored directories, waits until it is needed. **(5) File-name lines are `line` blocks**; a heading per file is tui 7's. **(6) `codeless-platform` gains the XDG state directory**, shared with nav 5; none found means nothing persisted and nothing failing. **(7) `search.result_cap` 5 000 and `search.history_size` 200**, each at least 1. **(8) `search.recall` records too**, collapsing into the newest entry when it repeats it. **(9) The bench asserts 1 s and records the measured figure**; 100 ms is the target. (Andreas, 2026-10-17, the recommended defaults) |
| P61 | reload-stage (markdown 5): the status line's `reloaded; place found by …` was inferred by the client from the new text, and could say nothing when the session had fallen back to the line number on a line that happened to hold the snippet | **The session reports the stage**: `doc.reload`'s result and the `doc.reloaded` event gain `stage?` (`exact`, `text`, `heading`, `line`), present when the current location is in the reloaded document; the client's inference goes. An addition only; no script outside the repository exists yet. (Andreas, 2026-10-17) |
| P62 | viewport-layout (markdown 5) found that `doc.outline` parses any document that is not markdown or source as markdown, on the main loop: 30 s (debug) for a 100 000-line text file, before the first frame | **Plain text has no outline**: `doc.outline` gives headings for `markdown` and `source` documents only; a `text` or `table` file answers no headings and is not parsed, as reload already treats it. A small story (text-outline) before viewport-layout merges. Not taken: parsing it in a job (keeps a feature of doubtful value), or up to a size limit (behaviour that depends on size). (Andreas, 2026-10-17) |
| P63 | `g d`/`g r` on a line of a `results` document took the project root of the working directory, since the list has no file: a viewer started outside the project dropped its index and indexed another directory | **A results line uses its own target's project**: on a line that links to a file, `sym.definition`/`sym.references` take the project root of that file, as in a document of that file. A line with no target (a header) falls back to the session's last indexed root, then the working directory. Story results-root (release 2). Not taken: the last indexed root for every line, or the first line's target for the whole list (both wrong for a list that spans two projects). (Andreas, 2026-10-18) |
| P64 | The first `g d` in a fresh viewer answered 1001 `sym.not_found` ("the project is not indexed") and did nothing once the index it started was built; reask-after-indexing had ruled that a not-found answer is not asked again, so that a later jump never moves a reader who kept reading | **A not-found answer before the index is asked again too**: when the `sym.index` job the key started is done and no key was pressed meanwhile, the viewer asks again and follows a single definition (`indexed: 1 definition`) or opens the list, as for an answer that was not complete. Any key while indexing cancels it. Story reask-not-made (release 2). Not taken: saying it in the status line only, or keeping the old rule. (Andreas, 2026-10-18) |
