# Milestone 2 — Editor handoff

Goal: open the file being read in the reader's editor at the current
line, and be at the same place after returning. Editing stays a
handoff — codeless never writes a viewed file itself — but the handoff
should feel seamless: one key out, one quit back, no manual reload.

Phase: 4
Depends on: ext/milestone-1, markdown/milestone-5

Demo:

```
$ codeless ctl doc.open path=README.md
$ codeless ctl nav.goto path=README.md line=120
$ codeless ctl user.open_editor
```

`$EDITOR` (or `$VISUAL`, or the configured editor command) opens
`README.md` at line 120. The reader changes a line above 120 and quits.
codeless reloads the document and shows the new content at the same
text — the same key that opened the editor is what a later, key-bound
version of this demo presses, per the milestone design.

## Design notes (apply to all stories)

* Resolution order for the program to run: `$VISUAL`, then `$EDITOR`,
  then a configured editor command. None set is an error, naming which
  of the three the reader can set.
* **The editor's argument.** `$VISUAL` and `$EDITOR` may hold
  arguments (`code --wait`, `emacsclient -t`): the value is split into
  words, the first word is the program, and the lookup is keyed by its
  basename, with a Windows executable extension (`.exe`, `.cmd`,
  `.bat`) removed, so `code.cmd` and `notepad++.exe` find their rows.
  The table covers the editors a terminal user is likely to
  have, on Linux and macOS, with their line-and-column forms as far as
  each supports them: `vi`, `vim`, `nvim`, `hx`, `emacs`,
  `emacsclient`, `nano`, `pico`, `micro`, `kak`, `joe`, `mcedit`, and
  the GUI editors `code`, `cursor`, `windsurf`, `zed`, `subl` and
  `notepad++`, which cost a row each and are a common `$EDITOR` on
  macOS and Windows. A GUI editor returns at once unless told to wait
  (`code --wait`, `subl -w`, `notepad++ -multiInst`); the flag belongs
  in the reader's `$EDITOR`, and the documentation says so per editor. **An editor not in the table
  gets `+LINE`**, as less has passed to any editor for decades through
  `LESSEDIT`'s default; nearly every terminal editor accepts it, so the
  unknown case is positioned, not bare. Both the line and the column
  come from `CODELESS_LINE` and `CODELESS_COL`; an editor whose form
  takes no column gets the line alone. On macOS since 13 `nano` is a
  symlink to pico, which takes `+LINE` but no column, so the `nano`
  row must work with pico behind the name. `notepad` takes no position
  at all and would read `+LINE` as a file name, so it has a row that
  says "no position": the one known exception to the `+LINE` fallback,
  and the reason the table can say so for an editor. (P54.)
* **The table is data.** `crates/codeless-ext/editors.toml`, embedded,
  with a user file `<config>/editors.toml` that replaces entries by
  name, in the pattern of P50's rule files; the documentation's editor
  table is generated from the shipped file. The `open-in-editor` story
  has the format.
* **Verified, not recalled.** The forms above are not established by
  this track's research and are verified against each editor's own
  documentation or `--help` as part of building the table (see the
  `open-in-editor` story); an entry that cannot be confirmed carries
  `verified = false`, which the documentation shows, rather than a
  guess.
* After return: reload and re-anchor, as in markdown/milestone-5. This
  milestone consumes that reload-and-re-anchor mechanism; it does not
  build it.
* Shipped as user commands, using the foreground mode built in
  ext/milestone-1's foreground-mode story.

## Adjusted (2026-10-28, against the code)

Each story carries its own section. What applies to the milestone:

* **Where the milestone stands.** `codeless-ext` is not on `main` yet
  (ext 1 is being built in its own worktrees). This milestone starts
  after ext 1's user-commands, context-passing, output-handling and
  foreground-mode have merged, and it uses what those stories build:
  `spawn::run` in `crates/codeless-platform/src/spawn.rs` (today the
  file holds only `start`, the fire-and-forget starter of the URL
  program), the `user.*` runner in
  `crates/codeless-core/src/commands/user.rs`, the `Handoff` slot the
  viewer fills for `foreground`, the environment of
  `commands/user_context.rs`, and `Jobs::after` (output-handling), the
  follow-up that runs with the registry once a job is collected.
  Markdown 5's part is built: `doc.reload` finds every location again
  (`commands/doc.rs::replace`, `Open::reload` in `commands/open.rs`,
  `codeless_nav::re_anchor_location`) and reports the `stage`; a
  session with a change poster watches its open files
  (`crates/codeless-core/src/watch.rs` over
  `crates/codeless-fs/src/watch.rs`), and `Runtime::new`
  (`crates/codeless-core/src/runtime.rs`) sets that poster to an
  `Event::Command doc.reload`, for the viewer and for `serve
  --headless` alike. So an open file that changes on disk is reloaded
  in the loop's next turn, and while a `foreground` program holds the
  loop that turn comes when the program has exited. That is most of
  what return-and-reload asked for.
* **The demo.** Lines 1 to 3 hold as written once question 1 keeps
  the name `user.open_editor`. The last paragraph ("codeless reloads
  the document and shows the new content at the same text") is the
  watcher's reload, with the reload return-and-reload adds for the
  cases the watcher misses; the status line says `reloaded` (markdown
  5) and, for an editor that exited nonzero, ext 1's status-line
  message.
* **The design notes, corrected.**
  * "Shipped as user commands": ext 1 decided (P69, 2) that `run` is
    a program with fixed arguments, split on whitespace, no
    placeholders, and a declared `user.<name>` takes no parameters
    (`command-signatures.md`: "as declared", the five fields). The
    editor's arguments change with every call (`+120`,
    `README.md:120:7`), and `user.open_with` needs a `path`. So
    neither command can be a `[commands.<name>]` declaration. Both
    are Rust commands in `codeless-core` that compose a declaration
    at each call and run it through ext 1's runner, under their
    planned names in the `user` namespace (question 1). The track
    README's "shipped scripts are ordinary user commands" stays true
    of what has fixed arguments; ext 3 and ext 4 say what that is for
    them.
  * "A configured editor command" is the option `editor.command`,
    registered in `codeless_config::Options::builtin`
    (`crates/codeless-config/src/lib.rs`) as `nav.external_command`
    is, and read in-process at each call.
  * "The table is data": holds. `crates/codeless-ext/editors.toml` is
    embedded with `include_str!` and parsed by `codeless-ext` (pure);
    the user's `<config>/editors.toml` is read by
    `codeless_core::config_files::load` beside `load_rules`
    (`crates/codeless-core/src/config_files.rs`), which is P50's
    pattern exactly: the shipped set, the user's file over it, a file
    that does not parse reported as a `ConfigIssue` with its line.
  * P69 (3) said "a shipped layer embedded in the binary comes with
    ext 2". With question 1 as recommended nothing in ext 2 declares
    a command, so no shipped layer is built here; ext 3's section
    says it needs none either.
  * "After return: reload and re-anchor, as in markdown 5": built,
    and the watcher reloads by itself in a viewer or a served
    session. return-and-reload adds the reload for the case the
    watcher misses (question 2), and the proof.
  * open-with: `fs.classify` (`crates/codeless-fs/src/classify.rs`)
    knows `markdown`, `source`, `table`, `text` and `binary`; there is
    no `image` or `pdf` class, so `[open_with.image]` has nothing to
    key on. Rules are keyed by extension now (question 3).
* **Waves.** Wave 1, two parallel worktrees: open-in-editor
  (`crates/codeless-ext/src/editors.rs` and `editors.toml`,
  `config_files.rs`, `commands/editor.rs`, config `lib.rs` for the
  option) and open-with (`crates/codeless-ext/src/open_with.rs`,
  config `file.rs` for the reserved table, `commands/open_with.rs`,
  platform `spawn.rs` for the opener). Both add a line to
  `commands/mod.rs` and a section to `docs/configuration.md`, and
  both need an entry point of ext 1's runner that takes a composed
  declaration (`commands/user.rs`; open-in-editor's section): the
  first to merge adds it, the other rebases. Wave 2:
  return-and-reload alone.
* **Split roles:** none (no sanitising, no source mapping, no main
  loop). The editor's argv and the opener's are built from the table,
  the environment and a path; no document text enters a command line,
  as ext 1's security notes require. A `foreground` child owns the
  terminal, as ext 1 says; nothing new there.
* **Contracts.** Question 1 touches one sentence of
  `command-api.md` ("`user.*` is reserved for commands defined in
  configuration or registered by plugins"): the orchestrator's. The
  option `editor.command`, the `[open_with]` table and the editors
  file are `docs/configuration.md` matter and extend no contract.
* **Decided by Andreas on 2026-10-31: every open question below as
  recommended (the default in brackets), P82 in `docs/decisions.md`.**
  The ⚠️ human dependencies (checks on real tools) are not questions
  and stay open.
* **Open questions for Andreas** (recommended defaults in brackets):
  (1) *Where the two commands live.* Ext 1 fixed `run` as a program
  with fixed arguments and gave a declared `user.<name>` no
  parameters; `user.open_editor` builds the editor's arguments at
  each call and `user.open_with` needs a `path`, so neither can be a
  declaration (story open-in-editor, open-with). Options: (a) Rust
  commands in `codeless-core` under the planned names
  `user.open_editor` and `user.open_with`, listed under `user` in
  `rpc.discover`, which a reader's own `[commands.open_editor]`
  declaration replaces by name; `command-api.md`'s sentence on
  `user.*` gains "and the commands codeless ships there, which a
  declaration of the same name replaces". Everything ext 1 built for
  `user.*` (the job, `user.finished`, the status line, hooks, key
  bindings) works for them unchanged. (b) A helper subcommand
  `codeless edit` started by a shipped declaration: keeps the
  "script" stance, but cannot take a path parameter, needs `codeless`
  on `$PATH`, and does not see the session's options. (c) Names
  outside `user`, such as `nav.edit` and `nav.open_with`: a catalogue
  change, and the status line would have to listen to `nav.finished`
  as well [a]. Blocks both wave-1 stories.
  (2) *Reload after the editor.* The watcher reloads a changed open
  file by itself, but not where it could not start (inotify limits:
  nav 5's watch tests ran out of instances) and not under `codeless
  run`, which has no loop. Proposal: `user.open_editor` stats the
  file before the program starts and again in the job's follow-up,
  and reloads it when the size or the modification time differ; a
  quit without saving reloads nothing, and the watcher's own reload,
  when it comes too, finds everything in place (`stage: exact`, one
  more revision). The story's "reload even when nothing changed" is
  dropped (story return-and-reload) [yes]. Blocks return-and-reload.
  (3) *The key of an `[open_with.<kind>]` rule.* `fs.classify` has
  no `image` or `pdf` (story open-with). Options: (a) the file's
  extension, lower case, without the dot: `[open_with.pdf]`,
  `[open_with.png]`, one table per extension; a file without a rule,
  whatever it is, goes to the platform's opener (P55); 1001 for a
  file that does not exist and 1003 for one that cannot be read, the
  classifier's own errors, and no other refusal. (b) A sub-kind of
  binary (`image`, `audio`, `video`, `pdf`, `archive`, `font`,
  `office`) added to `codeless-fs::classify` and reported by
  `fs.classify`: a change to a layer-1 command's result, and an
  extension list to maintain [a]. Blocks open-with.
* **Points 10 → 12**: open-in-editor 5 → 6, open-with 3 → 4,
  return-and-reload 2 unchanged. Models: sonnet for all three.

## Stories

* [ ] [Open in the editor](milestone-2-editor-handoff/open-in-editor.md) — 6 pts
* [ ] [Return and reload](milestone-2-editor-handoff/return-and-reload.md) — 2 pts
* [ ] [Open with another program](milestone-2-editor-handoff/open-with.md) — 4 pts

Total: 12 pts
