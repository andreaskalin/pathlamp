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

## Re-adjusted (2026-10-31, against the code)

The section above was written before ext 1 merged. Ext 1 is all on
`main` now, and Andreas accepted the three questions as recommended
(P82). This part says what the code is today, what the stories do
with it, and what the orchestrator edits in the contracts. Each story
file is rewritten to match; read the story, not the 2026-10-28 text,
when dispatching.

* **What exists now.**
  * The runner: `crates/codeless-core/src/commands/user.rs`.
    `run_declaration(registry, &Declaration, command, wrap)` runs a
    declaration in its mode as a job named `command`: `start` for
    `async` and `filter` (a worker, `spawn::run` with the child in its
    own group, `Output::Capture`), `foreground` for `foreground` (the
    client's `Handoff`, `Input::Terminal` when the declaration names
    no stdin, `Output::Inherit`, the program waited for on the main
    thread; without a handover, as in `codeless run` and `serve
    --headless`, the program has codeless's own streams). A
    `foreground` call returns a job that has already finished, result
    `{exit, stdout: "", stderr: "", truncated: false}`. **The program
    and its arguments come from `Declaration::argv()`, which splits
    `run` on whitespace** (`program()` in `user.rs`): a composed call
    cannot go through a `Declaration`, since a file path with a space
    would be split. open-in-editor adds the entry point that takes the
    arguments as a list.
  * The context: `commands/user_context.rs::prepare(registry, stdin)`
    builds the seven variables from `Open::current()`,
    `Open::location()` and `SocketSlot`, and the stdin
    (`Input::Closed` for `none` or nothing declared). Reused as is.
  * The follow-up: `Jobs::after(number, FollowUp)` runs on the main
    thread with the registry once the job's result is in
    (`jobs::follow_up`, called by `Session::dispatch`, `collect_jobs`
    and `wait_job`). Not needed by this milestone: a `foreground`
    program has exited when `run_declaration` returns, so the editor
    command does its after-work in its own handler.
  * The set of user commands: `user::install` unregisters the names
    registered before, registers each declaration with
    `register_with_context`, and **drops one the registry refuses**
    (`registered.is_ok()`). A shipped Rust `user.open_editor` would
    hold the name, so a reader's `[commands.open_editor]` would be
    dropped silently today. open-in-editor builds the replacement
    (below).
  * Configuration: `codeless_config::file::apply_table` skips the
    `commands` table whole and the sub-tables of `keys` and `hooks`;
    `codeless_ext::declare::parse_table(text, &Table {name, label,
    check, values_are_options})` parses any top-level table of
    declarations (`hooks::parse` is the second user). `ConfigLoad`
    (`crates/codeless-core/src/config_files.rs`) keeps every file's
    text in `files`, the rule files in `rules` (`load_rules`: the
    shipped `RuleSet`, the user's `rules/<language>.toml` over it, a
    bad file a `ConfigIssue` with its line), and `reload` loads
    everything again. Options are registered in
    `codeless_config::Options::builtin` (`crates/codeless-config/src/lib.rs`;
    `nav.external_command` is the model for `editor.command`).
    `config.reload` (`commands/config.rs`) runs `ConfigLoad::reload`,
    `user::reload`, `hooks::reload`, `keys::reload_user_file`,
    `renew_rules`, in that order.
  * The reload: `doc.reload path=` (`commands/doc.rs`) replaces the
    document one revision higher, finds every location again
    (`Open::reload`, `codeless_nav::re_anchor_location`: offset, line
    text, heading, line number) and publishes `doc.reloaded` `{path,
    revision, stage?}`. A session with a change poster (the viewer,
    `serve`) reloads a changed open file by itself, debounced 100 ms,
    and since watch-failure-shown (today) the watcher is retried after
    every command and `doc.info` says `unwatched?` with the reason
    while it is not. `codeless run` and an in-process `Session`
    without a poster watch nothing.
  * The file: `watch::has_file(path, kind)` says whether a document is
    a file on disk; `doc.rs::current` is 1001 `doc.no_current`;
    `not_a_file` is 1003 `doc.not_a_file`. `commands/fs.rs` has
    `resolve_path(open, typed)` (the current document's directory,
    `~`, the root), `home_dir()`, and the errors 1001 `fs.not_found`
    and 1003 `fs.unreadable`.
  * The platform: `codeless_platform::spawn` has `start` (fire and
    forget, used for the URL program), `run`, `resolve(program, home,
    path)` and the `RunSpec`; `clipboard::current_os()` is the one
    `cfg!` switch on the operating system. No opener yet.
  * Tests: `crates/codeless-core/tests/user_foreground.rs` (an
    in-process `Session::with_config` over a written `config.toml`, a
    `#!/bin/sh` stub, `wait_job`, a logging handover, a mutex so the
    foreground tests take turns) and `crates/codeless/tests/
    user_commands.rs` and `user_foreground.rs` (the binary, `serve
    --headless` and `ctl`, `codeless run --wait`, a `PATH` and
    environment of the test's choosing) are the patterns.
* **Pending ext 1 stories, as context.** hook-on-every-open edits
  `commands/doc.rs` and `nav.rs`; missing-program-warning edits the
  user command loading in `user.rs`, `hooks.rs` and the tui. Nothing
  here depends on either. missing-program-warning and open-in-editor
  both change `user.rs`: not in parallel; whichever is second
  rebases. The pending `doc.text` change (an open document's id)
  touches `user_context.rs`'s `stdin = "document"` at most, not this
  milestone.
* **The decisions, applied to the code (P82).**
  * (1) `user.open_editor` and `user.open_with` are Rust commands of
    `codeless-core` (`commands/editor.rs`, `commands/open_with.rs`),
    registered in the `user` namespace by `user::register` from a
    list `SHIPPED` in `user.rs`, so that `rpc.discover` lists them
    under `user` with the others. A reader's `[commands.open_editor]`
    replaces the shipped command: `install` unregisters a shipped name
    a declaration claims before registering the declaration, and
    registers a shipped command again when no declaration claims its
    name (so `config.reload` after the declaration is removed brings
    it back). Everything ext 1 built for `user.*` (the job,
    `user.finished`, the status line, hooks, key bindings) works for
    them unchanged, since they run through the same runner. Both need
    the runner to take a list of arguments: `run_composed(registry,
    argv, mode, stdin, command)` in `user.rs`, which open-in-editor
    adds and open-with and ext 3 use. `user.open_editor` reads
    `VISUAL` and `EDITOR` through a slot a test can replace
    (`EditorEnv` in `commands/editor.rs`, default `std::env::var_os`),
    since an in-process test can neither set its own environment
    safely nor rely on the developer's shell having `EDITOR` unset.
  * (2) `user.open_editor` takes the file's size and modification
    time before the program starts and again when it has exited, in
    its handler (the program has exited when the runner returns), and
    dispatches `doc.reload path=` when they differ. No follow-up, no
    `Jobs::after`. In a viewer the watcher's own reload may come too,
    after the command returns: one more revision, `stage: exact`. A
    GUI editor that returns at once (no `--wait` in `$EDITOR`) has
    changed nothing when it returns, so nothing reloads then; the
    watcher reloads the save later in a viewer, and `codeless run`
    sees nothing, which the documentation says.
  * (3) `[open_with.<ext>]` is a table of declarations keyed by the
    extension, lower case, without the dot, parsed by `parse_table`
    with a `check` that refuses a key that is not lower-case letters
    and digits; the five fields of a declaration, `run` required,
    `mode` default `async`. A file with no rule goes to the platform's
    opener, `spawn::opener()` in `codeless-platform`. `fs.classify` is
    not consulted.
* **Files per story.**
  * open-in-editor: `crates/codeless-ext/src/editors.rs` (new),
    `crates/codeless-ext/editors.toml` (new), `crates/codeless-ext/src/lib.rs`,
    `crates/codeless-config/src/lib.rs` (the option `editor.command`),
    `crates/codeless-core/src/config_files.rs` (`editors`),
    `crates/codeless-core/src/commands/editor.rs` (new),
    `crates/codeless-core/src/commands/user.rs` (`run_composed`,
    `SHIPPED`, `install`), `commands/mod.rs` (`mod editor;`), tests in
    `crates/codeless-ext/tests/editors.rs`,
    `crates/codeless-core/tests/editor.rs`,
    `crates/codeless/tests/editor.rs`, `docs/configuration.md`
    (section "The editor", with the generated table between markers),
    and the User commands section's last paragraph (a declaration
    replaces a shipped command).
  * return-and-reload: `crates/codeless-core/src/commands/editor.rs`
    (the stat and the reload), tests in
    `crates/codeless-core/tests/editor_reload.rs` and
    `crates/codeless/tests/editor_reload.rs`, `docs/configuration.md`
    (two paragraphs in "The editor").
  * open-with: `crates/codeless-ext/src/open_with.rs` (new),
    `crates/codeless-ext/src/lib.rs`, `crates/codeless-config/src/file.rs`
    (`OPEN_WITH_TABLE`), `crates/codeless-platform/src/spawn.rs`
    (`opener`), `crates/codeless-core/src/commands/open_with.rs`
    (new), `commands/user.rs` (one row in `SHIPPED`), `commands/mod.rs`
    (`mod open_with;`, `apply_open_with`), `session.rs` (the apply at
    start, one line), `commands/config.rs` (the reload, one line),
    tests in `crates/codeless-ext/tests/open_with.rs`,
    `crates/codeless-core/tests/open_with.rs`,
    `crates/codeless/tests/open_with.rs`, `docs/configuration.md`
    (section "Opening a file with another program").
* **Waves.** Wave 1: open-in-editor alone; it adds `run_composed` and
  `SHIPPED`, which open-with needs, and the section "The editor",
  which return-and-reload extends. Wave 2, two parallel worktrees:
  return-and-reload (`commands/editor.rs` and its tests only) and
  open-with (none of those files). Their one overlap is
  `docs/configuration.md`, in different sections: expected, merged by
  hand. The 2026-10-28 waves (open-in-editor and open-with in
  parallel, "the first to merge adds the entry point") are withdrawn:
  both would write `run_composed` and the `SHIPPED` list in `user.rs`.
* **Split roles:** none, as before: no sanitising, no source mapping,
  no main loop. No document text enters a command line: the editor's
  argv comes from the table, `$EDITOR` and a path; the opener's from
  the platform and a path.
* **Points 12 → 13**: open-in-editor 6 → 7 (the argv entry point is
  a refactor of `program`, `foreground` and `start`, and the
  shipped-command replacement is new to the story); return-and-reload
  2, open-with 4 unchanged. Models: opus for open-in-editor (it
  reworks the runner), sonnet for the other two. The track README's
  12 is the orchestrator's to update.
* **New questions the code raises** (recommended default in
  brackets; the decisions do not answer them):
  (4) *A key for `user.open_editor`.* No story in this milestone binds
  one; the demo is `ctl`. `less` opens the editor with `v`; vi and
  emacs have no such key, and Andreas does not want common keys
  taken. [None in ext 2. A later keys story binds `v` in the `less`
  profile only, and the other profiles leave it to the reader's
  `[keys.document]`.]
  (5) *`user.open_with` without a path.* The story gave it a required
  `path`. The directory view's fallback passes one, but a key bound
  in a document has none to give. [`path?`, defaulting to the current
  document's file, with 1001 `doc.no_current` and 1003
  `doc.not_a_file` as `user.open_editor` answers.]
  (6) *The other fields of an `[open_with.<ext>]` rule.* The story
  said a rule has `run` and `mode` and "always declares `stdin =
  none`". Parsed by `parse_table`, a rule has a declaration's five
  fields for free, and the runner honours them. [Accept the five;
  `stdin` is closed unless the rule says otherwise, as for a user
  command, and the documentation says the file is an argument, never
  the input. Nothing is special-cased.]
  None blocks a wave if the defaults are taken; (5) and (6) are
  written into open-with as the defaults.

### Contract edits for the orchestrator

Not a subagent's. The exact changes the decisions imply:

* `docs/command-api.md`, Naming, the sentence "`user.*` is reserved
  for commands defined in configuration or registered by plugins."
  becomes: "`user.*` is reserved for commands defined in configuration
  or registered by plugins, and for the commands codeless ships there
  (`user.open_editor`, `user.open_with`), which a declaration of the
  same name replaces."
* `docs/command-signatures.md`, Layer 2 table, the row `user.<name>`:
  its Parameters cell "as declared" gains "; a declaration named
  `open_editor` or `open_with` replaces the shipped command of that
  name". Two rows after it:
  * `user.open_editor` | — | a job handle; the job has finished when
    the command returns, its result a `foreground` user command's
    (`exit`, empty `stdout` and `stderr`). The program is `$VISUAL`,
    else `$EDITOR`, else the option `editor.command`, opened on the
    current document at the current line and column in that editor's
    form (`<config>/editors.toml` over the shipped table). When the
    file's size or modification time changed while the program ran,
    `doc.reload path=` runs before the command returns, so
    `doc.reloaded` comes before `user.finished`. 1004 `editor.none`
    when none of the three is set; 1001 `doc.no_current`; 1003
    `doc.not_a_file`; 1004 `user.program_missing` as for any user
    command | ext 2, open-in-editor; return-and-reload
  * `user.open_with` | `path?` (default the current document's file;
    resolved as `nav.goto` resolves one) | a job handle (`async`
    unless the rule says otherwise; the job's result a user command's).
    The program is the `[open_with.<ext>]` rule for the file's
    extension (lower case, without the dot), else the platform's
    opener (`xdg-open`, `open`, `cmd /c start ""`), with the path as
    the last argument. 1001 `fs.not_found`, 1003 `fs.unreadable`;
    without a path 1001 `doc.no_current` or 1003 `doc.not_a_file` |
    ext 2, open-with
* `docs/architecture.md`, Crates table: the `codeless-ext` row's
  responsibility becomes "User commands as external programs, hooks,
  the editor table and the open-with rules"; the `codeless-platform`
  row's gains "the program that opens a file (`xdg-open`, `open`,
  `start`)". The rule "No command may block the main loop for longer
  than a frame" needs no edit: `user.open_editor` holds the loop
  through the `foreground` path, which P69 (7) recorded as the one
  exception beside `term.suspend`.
* `docs/configuration.md` is not a contract; the stories write its
  sections ("The editor", "Opening a file with another program", and
  one paragraph at the end of "User commands": a declaration named
  `open_editor` or `open_with` replaces the command codeless ships
  under that name, and `config.reload` brings the shipped one back
  once the declaration is gone). Listed so that the orchestrator
  knows the shape when reviewing.
* `plan/ext/README.md`: milestone 2's points 12 → 13 (plan, not
  contract; outside this adjustment's files).

## Stories

* [x] [Open in the editor](milestone-2-editor-handoff/open-in-editor.md) — 7 pts
* [x] [Return and reload](milestone-2-editor-handoff/return-and-reload.md) — 2 pts
* [x] [Open with another program](milestone-2-editor-handoff/open-with.md) — 4 pts

Total: 13 pts
