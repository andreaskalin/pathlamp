# Open with another program

As a reader
I want files codeless cannot show, such as images and PDFs, opened in
the right external program automatically
so that "open" always does something sensible, even outside markdown
and source code.

## Refinement

Rewritten on 2026-10-31 against the code, with the milestone's
questions decided (P82; question 3 confirmed by Andreas himself: a
rule is keyed by the file's extension). The first adjustment
(2026-10-28) is kept at the end as history.

* **The command.** `user.open_with`, a Rust command of `codeless-core`
  in `crates/codeless-core/src/commands/open_with.rs` (new), shipped
  in the `user` namespace through `user.rs`'s `SHIPPED` list
  (open-in-editor builds the list and the replacement by a reader's
  declaration of the same name; this story adds one row). Parameter
  `path?`: resolved as `nav.goto` resolves one
  (`commands/fs.rs::resolve_path`: against the current document's
  directory, `~`, the root); absent, the current document's file,
  with 1001 `doc.no_current` for no document and 1003
  `doc.not_a_file` for one that is not a file on disk
  (`watch::has_file`), as `user.open_editor` answers (milestone
  question 5, the default).
* **The rules**: `[open_with.<ext>]`, keyed by the file's extension,
  lower case, without the dot, with the five fields of a
  `[commands.<name>]` table; `run` required, `mode` default `async`
  so that a GUI viewer does not hold codeless's terminal, `foreground`
  for a program that wants it (`open -W` on macOS), the modes ext 1
  built and no sixth. `stdin`, `stdout` and `timeout` are a
  declaration's and work as for a user command (milestone question
  6, the default): the file is the program's last argument, never its
  input, and the input is closed unless the rule says otherwise.

  ```toml
  [open_with.pdf]
  run = "zathura"

  [open_with.png]
  run = "feh --scale-down"

  [open_with.html]
  run  = "open -W"          # macOS; `xdg-open` on Linux returns at once
  mode = "foreground"
  ```

  Parsed by `crates/codeless-ext/src/open_with.rs` (new, pure) with
  `declare::parse_table(text, &Table { name: "open_with", label:
  |ext| format!("open_with.{ext}"), check, values_are_options: false })`:
  `check` accepts a key of lower-case ASCII letters and digits, at
  least one, and refuses any other (`Check::Invalid`, the message
  saying the extension is written lower case without the dot), so
  `[open_with.PDF]` and `[open_with.".pdf"]` are issues with their
  line. A bad `mode`, an empty `run` or a `filter` without `timeout`
  is the issue `declaration()` reports today. The table is reserved
  in `codeless_config::file` beside `commands` (`OPEN_WITH_TABLE`,
  skipped whole: nothing under it is an option), so the options loader
  reports nothing for it. The rules are read from every layer's text
  (`ConfigLoad::files`, lowest first) and merged by extension with
  `codeless_ext::merge`, the later layer replacing.
* **The slot**: `OpenWith { rules: BTreeMap<String, Declaration> }`
  in `commands/open_with.rs`, filled by `apply(registry)` at start
  (one line in `session.rs` after `apply_hooks`) and by `reload(ctx)`
  from `config.reload` (one line in `commands/config.rs` after
  `hooks::reload`), the issues joining `ConfigLoad::issues` as
  `user::declared` adds them. The command reads the slot at each
  call.
* **The lookup**: the path's `Path::extension()`, lower-cased; a file
  without one, or with one no rule names, goes to the platform's
  opener. `fs.classify` is not consulted (it knows `markdown`,
  `source`, `table`, `text` and `binary`, no `image` or `pdf`), and
  no file is refused for its kind: a markdown file with a rule for
  `md` goes to that program, which is the reader's choice.
* **The platform's opener** (P55): `codeless_platform::spawn::opener()
  -> Vec<String>`, `["xdg-open"]` on a Unix, `["open"]` on macOS,
  `["cmd", "/c", "start", ""]` on Windows (`start` is a `cmd.exe`
  builtin, and codeless runs programs without a shell; the empty
  string is `start`'s window title, so the path is not taken for
  one), chosen as `clipboard::current_os()` chooses, in the one crate
  that may know (hard rule). Core appends the path. The opener runs
  `async`; its stdin closed, its output captured and ignored, a
  nonzero exit (`xdg-open` says 3 for "no application") reaching the
  status line through `user.finished` as any user command's does.
* **Before anything starts**: `std::fs::File::open` of the resolved
  path for reading, closed again at once: not found is 1001
  `fs.not_found`, anything else (permission denied, an unreadable
  device) 1003 `fs.unreadable`, the messages `commands/fs.rs` gives
  them. A directory passes (the opener shows it in a file manager).
* **The run**: `run_composed(registry, argv, mode, stdin,
  "user.open_with")`, open-in-editor's entry point, with argv = the
  rule's `run` words (or the opener) and the path as the last
  argument, one argument as it is, never split or quoted. The first
  word is resolved as any `run`'s is (`~/`, absolute, else `PATH`;
  1004 `user.program_missing` when it is not there). `async` returns
  the job handle at once; `foreground` holds the loop as ext 1 does
  and returns a finished job.
* **The directory view**: `dir.enter` refuses a binary entry with
  1003 `fs.binary_file` and an image with `fs.image`, the `path` in
  the error's data (`commands/dir.rs`). The tui's fallback to
  `user.open_with path=` on those errors is the tui track's; what it
  needs is here.
* **The documentation**: `docs/configuration.md` gains a section
  "Opening a file with another program" after "The editor": the
  table, the fields, that the key is the extension in lower case, the
  opener per platform with examples for Linux and macOS (`xdg-open`
  and `open`, `open -W` with `foreground`), that a nonzero exit of
  the opener shows in the status line, and that a reader's
  `[commands.open_with]` replaces the shipped command. The User
  commands section's last paragraph (open-in-editor's) names
  `open_with` too.
* **Tests, inside-out.** `codeless-ext`: the parsing (keys, the
  refusals with their line, the five fields, the merge across layers).
  `codeless-core`, through `dispatch` on an in-process
  `Session::with_config` over a written `config.toml` whose rules name
  a stub by its absolute path (as `crates/codeless-core/tests/user_foreground.rs`
  does), `wait_job` for the result, and the foreground mutex for the
  `foreground` case: the argv the stub captured, the two errors, the
  layers and `config.reload`, the issue. The opener's case: the test
  reads `spawn::opener()` for the name (on this project's runners
  `xdg-open`), writes a stub of that name into a directory, and runs
  the binary with that directory first on the child's `PATH`
  (`crates/codeless/tests/open_with.rs`, under `serve --headless`
  with `ctl`), since the in-process tests must not set their own
  environment; the same file proves `async` against `foreground`
  through the dispatcher with `job.status`.

## Adjusted (2026-10-28; superseded 2026-10-31)

What the first adjustment said that no longer holds: a rule had `run`
and `mode` only and "always declared `stdin = none`"; it has the five
fields now, parsed by the same parser as a hook. The `path` was
required; it defaults to the current document's file. The "composed
entry point" is `run_composed` with a list of arguments, open-in-
editor's, so this story runs after it, not beside it. The rest (the
opener, the reserved table, the errors, the directory view) is in the
refinement above.

## Acceptance criteria

- [x] `codeless_ext::open_with::parse` (pure): `[open_with.pdf] run =
      "zathura"` gives one declaration named `pdf`, mode `async`,
      stdin unset; `[open_with.PDF]`, `[open_with.".pdf"]` and
      `[open_with.pdf]` without `run` are issues with their line and
      declare nothing, while the other rules of the text hold; `mode
      = "sideways"` is the issue `declaration()` gives; a later
      layer's `pdf` replaces an earlier's through `merge`.
- [x] Through `dispatch` on a `Session` with `[open_with.png] run =
      "<stub> --fit"`: `user.open_with path=…` on a fixture `.png`
      and on one named `.PNG` runs the stub with `--fit` and the file
      path as its last argument and nothing else (the stub captures
      argv); `[open_with.pdf]` and `[open_with.png]` are independent:
      changing one rule's `run` leaves the other's invocation as it
      was.
- [x] Through `dispatch`: a path that does not exist is 1001
      `fs.not_found`, a file without read permission 1003
      `fs.unreadable`; no program starts. Without `path`, no document
      is 1001 `doc.no_current` and a directory document 1003
      `doc.not_a_file`; with a file document current, its file is
      opened.
- [x] A rule in the user file replaces one for the same extension in
      `base.toml`; after the user file is changed and `config.reload`
      runs, the new `run` is used; a rule with a bad key or mode is in
      `Session::config_issues` with the file and the line, and the
      other rules of the file hold. The options loader reports nothing
      for `[open_with.<ext>]` (no "unknown option" issue).
- [x] A rule with `mode = "foreground"` runs through ext 1's
      foreground path (the logging handover of
      `user_foreground.rs` sees `leave`, the run, `enter`) and the
      result is the stub's exit status; a rule with `mode = "async"`
      returns a handle whose `job.status` is `running` while the stub
      sleeps and `done` after, through the dispatcher in both cases.
- [x] The binary (`crates/codeless/tests/open_with.rs`), under `serve
      --headless` with a stub named as `spawn::opener()` names the
      opener first on the child's `PATH`: a fixture `.pdf` with no
      rule, and a file with no extension, are each opened with that
      stub, the file path its only argument; `ctl user.open_with
      --wait` on a rule whose stub exits 3 returns `exit` 3 and is not
      an error.
- [x] `rpc.discover` lists `user.open_with` under `user`, and a
      configuration declaring `[commands.open_with]` replaces it (the
      declared stub runs, with no `path` accepted), as open-in-editor's
      mechanism promises.

## Execution notes

* **Crates:** codeless-ext (the rules), codeless-config (the reserved
  table), codeless-platform (the opener), codeless-core (the command,
  the slot).
* **Commands:** adds user.open_with; one row in `user.rs`'s `SHIPPED`.
* **Depends on:** ext/milestone-1 (merged); open-in-editor
  (`run_composed`, `SHIPPED`, the replacement). Runs in parallel with
  return-and-reload: the two share no source file, only
  `docs/configuration.md` in different sections.
* **Contracts:** the orchestrator adds the `user.open_with` row to
  `docs/command-signatures.md` as the milestone's "Contract edits"
  list says; the subagent does not.
* **Model:** sonnet.

## As built

* `codeless_ext::open_with::parse` (`crates/codeless-ext/src/open_with.rs`)
  is `declare::parse_table` over `[open_with.<ext>]`, the key checked to
  be lower-case ASCII letters and digits. `codeless_config::file` skips
  the table whole.
* `codeless_platform::spawn::opener()` / `opener_for(os)` name the
  platform's opener.
* `user.open_with` is `commands/open_with.rs`: the `OpenWith` slot,
  `apply` and `reload` (after hooks in `session.rs` and
  `config.reload`), one row in `user.rs`'s `SHIPPED`. A rule runs through
  a new `user::run_rule` (argv given, the rule's mode, stdin, stdout and
  timeout kept), because `run_composed` fixes `stdout = ignore` and no
  timeout; the opener runs through `run_composed`, `async`.
* The binary tests (`crates/codeless/tests/open_with.rs`) have no red
  commit: the layer below already did what they check, so they passed
  when written (the layers below were driven red).
