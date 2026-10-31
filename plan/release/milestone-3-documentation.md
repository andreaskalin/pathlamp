# Milestone 3 — Documentation

Goal: a reader can start using codeless from nothing, a script author
can extend it without reading source code, and a user behind a
multiplexer can make clipboard and colour work on the first try
instead of debugging it themselves.

Phase: 4
Depends on: release/milestone-2 — only for the install part of the
user guide (see Adjusted). The rest of the milestone depends on
nothing that is not merged.

Demo: the terminal set-up guide, followed on a fresh zellij
configuration, gives working clipboard and colours.

## Stories

* [ ] [User guide](milestone-3-documentation/user-guide.md) — 5 pts
* [ ] [The user guide's install section](milestone-3-documentation/user-guide-install.md) — 2 pts (waits for release 2)
* [ ] [The generated command reference](milestone-3-documentation/command-reference.md) — 3 pts
* [ ] [Scripting guide](milestone-3-documentation/scripting-guide.md) — 3 pts
* [x] [Terminal set-up guide](milestone-3-documentation/terminal-setup-guide.md) — 3 pts
* [ ] [Acknowledgements](milestone-3-documentation/acknowledgements.md) — 5 pts

Total: 21 pts

## Adjusted (2026-10-31, against the code)

The stories were written on 2026-09-27, before any code. Read beside
the code on 2026-10-31. The milestone was 4 stories and 10 points; it
is 6 stories and 21 points now, for the reasons under each story.

### What already exists

* **Documentation.** `README.md` (27 lines: what codeless is, build
  from source with Rust 1.88, licence, three links). `docs/configuration.md`
  (1 368 lines; it is the user manual in all but name: files and
  profiles, key bindings and the help, the environment, colour,
  selecting, mouse, clipboard with the tmux, zellij and xterm notes,
  hyperlinks, external links, paths and symbols in prose, line numbers,
  tabs, long lines, files that change, rule files and queries, the
  symbol index, search history, bookmarks, visited files, previews,
  go to definition, references, user commands, hooks, inspecting).
  `docs/command-api.md` (wire protocol, layers, command line with exit
  statuses, events, jobs, extension, the catalogue, an example
  session). `docs/command-signatures.md` (hand-written; says
  `rpc.discover` is authoritative once code exists). `docs/releasing.md`
  (the publish runbook). `docs/architecture.md`. No guide exists, and
  no "Words used" section exists anywhere.
* **No generated command reference and no generated key sheet exist
  as files.** `rpc.discover` returns an OpenRPC document
  (`crates/codeless-core/src/discovery.rs`: `openrpc`, `info`,
  `api_version`, `methods[]` with `name`, `description`,
  `param_structure`, `params[]` (name, required, schema), `result`,
  `layer`, `stability`, `params_schema`); 98 commands are registered.
  `keys.effective format=markdown` returns a key table per context,
  and `help.open` builds the help document (key sheet and reference)
  inside the program. Nothing writes either to `docs/`, and nothing in
  CI checks a document against the program.
* **Script harness.** `cargo xtask scripts` (in `ci`) runs every
  `examples/scripts/*.sh` with the built binary first on `PATH`, a
  private `XDG_RUNTIME_DIR`, and compares stdout with `NAME.expected`
  (`xtask/src/scripts.rs`). `examples/scripts/lib/common.sh` gives a
  script a headless 40x8 server (`start_server`), `ctl`, and `plain`
  (the repository root replaced by `<root>`). Five scripts exist:
  `batch.sh` (`ctl --batch`, three requests, one an unknown command),
  `events-stream.sh` (`ctl --stream events.subscribe
  patterns=["doc.*"]`, then `doc.open` on a second connection, the
  event's name printed), `open-count.sh` (`doc.open`, `doc.text
  --raw`, an error's exit status), `render.sh` (`view.render --raw`
  and `codeless run doc.open`), `search-tree.sh` (a job handle, then
  `--wait`). The scripting guide's `--batch` and events criteria are
  already demonstrated by the first two.
* **Licences.** `cargo xtask third-party` (in `ci`) compares the crate
  table of `THIRD-PARTY.md` with `cargo metadata --all-features` both
  ways. `THIRD-PARTY.md` has the crate table (crate, version,
  licence), the 59 syntax definitions two-face embeds grouped by
  licence, the tree-sitter grammars and queries, and the ported
  markless code (five functions, each with "MIT, Copyright (c) 2026
  Josh V" and where the notice sits in the source). two-face 0.4.5's
  `two_face::acknowledgement::listing().for_syntaxes()` is not behind
  a feature and gives every syntax's name, licence and full licence
  text (`License::write_md`). comrak 0.55.0's `COPYING` is
  BSD-2-Clause, "Copyright (c) 2017–2025, Comrak contributors". Only
  `codeless-highlight` may depend on two-face (the crate table in
  `docs/architecture.md`).
* **The binary.** `codeless [FILE…]`, subcommands `run`, `caps`,
  `render`, `serve`, `ctl`; `--version`/`-V` since release 2
  (`crates/codeless/tests/version.rs` is the pattern for a flag's
  black-box test: stdout, exit status, listed by `--help`). The
  binary crate excludes `/tests` from its package and has its own
  `crates/codeless/README.md`: a file outside `crates/codeless/`
  cannot be `include_str!`-ed, since `cargo publish` would not ship it.
* **Keys.** Profiles vi (default), emacs, less in
  `crates/codeless-keymap/profiles/`; labels and groups in
  `labels.toml`. In vi: `t` toggles the table of contents, `T` opens it
  without focus, `-` toggles the directory pane, `w` moves focus, `g h`
  toggles the history pane, `f1` and `g ?` open the help, `q` quits
  (and leaves the help), `g /` the project search, `g f` the file
  finder, `g t` the heading finder, `M` releases the mouse to the
  terminal, `y` copies. `docs/configuration.md` "Key bindings"
  describes the help, the finders and the fall-through rule.
* **Terminal.** term milestones 1 to 4 are done, and of milestone 5
  the old terminals, plain output and the multiplexer smoke tests
  (macOS and Windows are open). `crates/codeless/tests/mux_smoke.rs`
  runs codeless in a real tmux and a real zellij (ignored tests; the
  `multiplexer-smoke` CI job and `cargo xtask mux-smoke`), with the
  versions pinned in `xtask/src/mux.rs`: tmux 3.5a, zellij 0.45.1.
  Its tmux configuration has `set-clipboard on` and reads the copy
  back with `show-buffer`. The clipboard rules (`auto`: `osc52`
  remote, `native` local, `osc52+native` inside a multiplexer; the
  tmux, zellij `copy_command` and xterm notes; mosh not re-sending an
  identical copy) are in `docs/configuration.md` "Clipboard".
  Hyperlinks are off inside tmux ("Hyperlinks"). Andreas checked the
  real chain on 2026-10-17: `y` works in kitty → et → zellij, local
  kitty → zellij and plain kitty. The research
  (`docs/research/terminal-compatibility.md`) has the chain in
  section 0, the clipboard table in section 4, colour in section 5
  and the compatibility matrix at the end; every claim carries [V],
  [I] or [U].
* **Extension.** ext milestone 1 is built: user commands
  (`[commands.<name>]`, modes `async`, `filter`, `foreground`), hooks,
  the `CODELESS_*` environment. ext milestone 2, the editor handoff
  (`open-in-editor`, `open-with`), is **not built**: there is no
  built-in editor key. A user can wire one today as a foreground user
  command with `$CODELESS_FILE` and `$CODELESS_LINE`.
* **Release 2.** Nothing is published; the rename waits for Andreas;
  release builds, packages, the man page and completions are not
  built. The install methods that exist are `cargo build --release`
  (README) and `cargo install --path crates/codeless`
  (`scripts/install-smoke.sh --path`). Tree-sitter becomes a default
  feature (P81; story tree-sitter-default, not merged yet).

### What was stale in the stories

* **User guide.** It promised to explain the `$EDITOR` handoff (not
  built) and to link to a generated key cheat sheet (none exists);
  its install criterion cannot be met before release 2. The guide's
  key check needs a key-to-command mapping the test can read: the
  guide's key tables carry the command string as a third column.
* **Scripting guide.** The story bundled the generator and the guide;
  the generator is real code in xtask with a CI drift check, so it is
  a story of its own that the guide depends on. The `--batch` and
  events examples exist as scripts already; the events criterion is
  rewritten to the script that exists (`doc.*`, a second connection
  running `doc.open`) instead of `nav.*` and `nav.follow`. The
  example session of `docs/command-api.md` uses `jq`; the scripts do
  not (`sed`), and neither may the guide's checked examples, since CI
  has no `jq`.
* **Terminal set-up guide.** Half of its content is already in
  `docs/configuration.md` ("Clipboard", "Hyperlinks", "Colour",
  "Mouse"); the guide links there and adds the settings per layer.
  The tmux criterion (a line present in a fixture file) proved
  nothing; the real tmux and zellij of the smoke tests are the proof
  now: they take their configuration lines from the guide. The
  version numbers are the ones CI pins. `docs/configuration.md` says
  `set -g set-clipboard on` in one place and `set -s set-clipboard on`
  in another (the research says `-s`; orchestrator item below).
* **Acknowledgements.** The licence list is not "generated from the
  manifests": `THIRD-PARTY.md` is hand-maintained and checked against
  the manifests in CI, which is what the DoD asks. The syntax licences
  come from two-face's own API at run time, so they can never be
  omitted. The embedded file must live inside `crates/codeless/` to
  be publishable. The notice texts (comrak's BSD-2-Clause, the MIT
  notices) are not in `THIRD-PARTY.md` today; how far to go is an
  open question below. 2 points and haiku were wrong for a story with
  a generator, a flag, a drift check and a packaging constraint: 5
  points, sonnet.

### What can go now and what waits

| Story | Now or waits | Why |
|---|---|---|
| User guide | Now | Everything it describes is merged, except the install section (split out) and the tree-sitter default (one paragraph; write it from `docs/configuration.md` as it is when the story starts, after tree-sitter-default merges) |
| The user guide's install section | Waits for release 2: crate-publish, release-builds, packages, man-and-completions | It may name only install methods that exist |
| The generated command reference | Now | `rpc.discover` and `keys.effective` are the sources |
| Scripting guide | After the command reference | It links to `docs/commands.md` and its test reads it |
| Terminal set-up guide | Now | The term track is built as far as the guide needs; the smoke tests exist |
| Acknowledgements | Now | `THIRD-PARTY.md`, two-face's API and the flag pattern exist |

The rename (release 2, waits for Andreas) does not block any of this:
the guides, the generated files and the scripts are written under the
current name, and the rename story renames docs mechanically (its
third criterion already names the example scripts and the command
reference; the orchestrator adds the guides and the acknowledgements
file to it).

### Files each story touches

| Story | Files |
|---|---|
| User guide | `docs/user-guide.md` (new); `README.md` (the Documentation list); `examples/scripts/user-guide.sh` and `.expected` (new); `crates/codeless/tests/user_guide.rs` (new) |
| Install section | `docs/user-guide.md` (one section); `crates/codeless/tests/user_guide.rs` |
| Command reference | `xtask/src/docs.rs` (new), `xtask/src/main.rs` (`CI_ORDER`, usage); `docs/commands.md` and `docs/keys.md` (generated, new); `docs/command-api.md` and `docs/command-signatures.md` get one line each pointing at the generated file (orchestrator, below) |
| Scripting guide | `docs/scripting-guide.md` (new); `examples/scripts/jobs.sh` and `.expected` (new, if the guide needs one the five do not cover); `crates/codeless/tests/scripting_guide.rs` (new) |
| Terminal set-up guide | `docs/terminal-setup.md` (new); `crates/codeless/tests/mux_smoke.rs` (reads its configuration lines from the guide); `crates/codeless/tests/terminal_setup.rs` (new) |
| Acknowledgements | `crates/codeless/src/main.rs` (the flag), `crates/codeless/acknowledgements.md` (generated, new), `crates/codeless-highlight/src/lib.rs` (the syntax listing), `xtask/src/licences.rs` (the generator and the check), `THIRD-PARTY.md` (a pointer), `crates/codeless/tests/acknowledgements.rs` (new) |

### Parallel work

User guide, command reference, terminal set-up guide and
acknowledgements are independent and can run beside each other: each
adds its own test file and script, and only the command reference
edits `xtask/src/main.rs` (the acknowledgements check goes into the
existing `third-party` task, so no two stories edit `CI_ORDER`). The
scripting guide follows the command reference. The install section
follows release 2 and is the last story of the milestone.

### Points and models

| Story | Was | Now | Model |
|---|---|---|---|
| User guide | 3 | 5 | sonnet (writing for a reader; three tests) |
| Install section | — | 2 | haiku (facts from the release 2 stories' "As built") |
| Command reference | — | 3 | sonnet (xtask code, a drift check, config isolation) |
| Scripting guide | 3 | 3 | sonnet |
| Terminal set-up guide | 2 | 3 | sonnet (every claim traced to the research; the smoke tests touched) |
| Acknowledgements | 2 | 5 | sonnet (licence facts and publishing need care) |

### For the orchestrator

* `plan/release/README.md`: milestone 3 is 21 pts and the track 98
  (with release 2 at its real 61); `plan/README.md`: phase 4 becomes
  102 stories and 353 pts, the grand total 340 and 1213, the release
  track line 98 pts (`python3 plan/check.py .` on 2026-10-31; it
  already failed on release 2's total, 61 against 57, and on ext 1's,
  94 against 90; fix all at once).
* `docs/command-api.md` "Self-description" and
  `docs/command-signatures.md`'s preamble: name the generated file,
  `docs/commands.md`, once it exists (one line each; contract files,
  so the orchestrator's).
* `docs/configuration.md` "Clipboard": `set -g set-clipboard on` →
  `set -s set-clipboard on` (`set-clipboard` is a server option; the
  research and the later paragraph say `-s`).
* The rename story's third criterion: add the three guides,
  `docs/commands.md`, `docs/keys.md` and
  `crates/codeless/acknowledgements.md`.
* The man-and-completions story (release 2) plans the same drift
  check; point it at `cargo xtask docs` so the man page and
  completions are generated by the same task.
* ext 2 (editor handoff), when it is built, replaces the user guide's
  "Editing" section (a user command today) with the built-in key.

### Open questions (recommended defaults, not decided)

1. **How complete the acknowledgements are.** (a) What
   `THIRD-PARTY.md` has: crate, version, licence name, the syntax
   list, the ported notices. (b) Also the notice texts: comrak's
   BSD-2-Clause `COPYING` and every dependency's `LICENSE*`/`COPYING*`
   file from the cargo registry, identical texts shown once with the
   crates that share them. MIT and BSD ask for the notice in binary
   distributions, so (b) is the complete answer; the generated file is
   a few hundred KB in a 13 to 25 MB binary. Default: (b).
2. **A flag or a command.** `--acknowledgements` as a flag, like
   `--version`, or a command (`session.acknowledgements`) too. The
   DoD's "reachable as a command" is about functionality; a licence
   listing is informational. Default: the flag only.
3. **File names.** `docs/user-guide.md`, `docs/scripting-guide.md`,
   `docs/terminal-setup.md`, `docs/commands.md`, `docs/keys.md`.
   Default: these.
4. **The user guide's key tables show the command string** in a third
   column (key, what it does, command). It is what makes the key check
   testable and it teaches the one idea of the program. Default: yes.
5. **The scripting guide's extra script.** The five scripts cover
   `run`, `ctl`, `--batch`, `--stream`, `--wait` and `view.render`.
   Default: one more, `jobs.sh`, for `job.status` and `job.wait`, only
   if the guide's jobs section needs output the five do not show.
