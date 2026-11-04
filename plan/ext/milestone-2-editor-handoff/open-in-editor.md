# Open in the editor

As a reader
I want to open the file I am viewing in my own editor at the exact
line I am reading
so that I can look closer or make a change without leaving my normal
editing setup.

## Refinement

Rewritten on 2026-10-31 against the code, with the milestone's
questions decided (P82). The first adjustment (2026-10-28) is kept at
the end as history.

* **The command.** `user.open_editor`, a Rust command of
  `codeless-core` in `crates/codeless-core/src/commands/editor.rs`
  (new), no parameters, `Layer::Session`, `Stability::Unstable` like
  the other core commands. It is not a `[commands.<name>]`
  declaration: ext 1 fixed `run` as a program with fixed arguments
  split on whitespace, and the editor's arguments change with every
  call (`+120`, `README.md:120:7`). It is shipped in the `user`
  namespace (P82, question 1): `user.rs` gets a list `SHIPPED:
  &[(&str, Register)]` of the commands codeless ships there, and
  `user::register` registers each after the slots, so `rpc.discover`
  lists `user.open_editor` under `user`.
* **A declaration of the same name replaces it.** Today
  `user::install` drops a declaration the registry refuses
  (`registered.is_ok()`), and a registered `user.open_editor` would
  make it refuse `[commands.open_editor]`. `install` changes: before
  registering the declarations it unregisters every shipped name a
  declaration claims; after, it registers again (through its
  `Register`) every shipped name no declaration claims and that is
  not registered now. So a reader's `[commands.open_editor]` is the
  command, with no parameters and its own mode, as any user command;
  removed from the file, `config.reload` brings the shipped one back.
  `refresh_discovery` runs at the end of `install` already.
* **The runner takes a list of arguments.** `run_declaration` and the
  functions under it (`program`, `foreground`, `start`) take a
  `&Declaration` and call `Declaration::argv()`, which splits `run`
  on whitespace. The story refactors them around a private struct of
  what they use (`argv: Vec<String>`, `mode`, `stdin`, `stdout`,
  `timeout`) and adds `pub(super) fn run_composed(registry: &mut
  Registry, argv: Vec<String>, mode: Mode, stdin: Option<Stdin>,
  command: &str) -> Result<Handle, Error>`: `stdout` ignored, no
  timeout, no `commands` follow-up. `run_declaration` keeps its
  signature and behaviour (hooks and declared commands call it); its
  tests stand. The first element of `argv` is resolved as a declared
  `run`'s first word is (`spawn::resolve`: `~/`, absolute, else
  `PATH`); the rest are passed as they are, one argument each, a path
  with a space included. open-with and ext 3's adapters run through
  `run_composed`.
* **The program to run**: `$VISUAL`, else `$EDITOR`, else the option
  `editor.command`, in that order, each read at the call. The choice
  is a pure function of `codeless-ext::editors`, `choose(visual:
  Option<&str>, editor: Option<&str>, configured: &str) ->
  Option<Vec<String>>`, the words of the first that is set; a value
  that is empty or only whitespace counts as unset, and so does one
  that is not UTF-8. The command reads the two variables through a
  slot `EditorEnv` in `commands/editor.rs` (a `Box<dyn Fn(&str) ->
  Option<OsString> + Send>`, by default `std::env::var_os`) that a
  test replaces through `Session::state_mut`, as a test installs a
  handover through `Handoff`: an in-process test must neither set its
  own environment (`std::env::set_var` is not safe across the test
  threads) nor depend on what the developer's shell has in `EDITOR`.
  `ConfigSpec::environment`, the lookup for `CODELESS`, is the
  precedent. The option is registered in
  `codeless_config::Options::builtin` as `nav.external_command` is: a
  string, empty by default, "the editor `user.open_editor` runs when
  neither `VISUAL` nor `EDITOR` is set: the program and fixed
  arguments, split on whitespace, no shell; the file and the position
  are added in the editor's form". None of the three set: error 1004
  `editor.none`, the message naming `VISUAL`, `EDITOR` and
  `editor.command`, and nothing starts.
* **The document and the position**: `Open::current()` and
  `Open::location()` (`commands/open.rs`), 1-based line and column,
  the same facts `CODELESS_LINE` and `CODELESS_COL` carry. No document
  is 1001 `doc.no_current` (`doc::current`); a document that is not a
  file on disk by `watch::has_file(path, kind)` (a directory, results,
  the help, standard input) is 1003 `doc.not_a_file`, the message
  `doc.rs::not_a_file` gives. The path passed to the editor is the
  document's `path` as the session holds it.
* **The editor's form** comes from a table that is data, not a
  `match`: `crates/codeless-ext/editors.toml`, embedded with
  `include_str!` and parsed by `crates/codeless-ext/src/editors.rs`
  (new, pure: `toml` and `serde`, which the crate has):

  ```toml
  [fallback]
  args = ["+{line}", "{file}"]

  [[editor]]
  names = ["vi", "vim", "nvim"]
  args = ["+call cursor({line},{col})", "{file}"]

  [[editor]]
  names = ["hx"]
  args = ["{file}:{line}:{col}"]

  [[editor]]
  names = ["pico"]
  args = ["+{line}", "{file}"]

  [[editor]]
  names = ["notepad"]
  args = ["{file}"]

  [[editor]]
  names = ["code", "cursor", "windsurf"]
  args = ["--goto", "{file}:{line}:{col}"]
  wait = "--wait"
  ```

  `EditorTable::shipped()`, `EditorTable::replace(text) ->
  Result<(), Issue>` for a user file (an entry replaces the shipped
  entry for every name it lists and adds the names it is first to
  claim; a user `[fallback]` replaces the shipped one; `Issue` has the
  line), and `EditorTable::argv(words: &[String], file: &str, line:
  usize, col: usize) -> Vec<String>`: `words` is the editor value
  split on whitespace; the first word's basename, less `.exe`, `.cmd`
  or `.bat`, finds the entry; `{file}`, `{line}` and `{col}` are
  replaced in each of the entry's `args`, alone in an argument or
  inside one; an entry whose `args` name no `{col}` gets the line
  alone; no entry is the `[fallback]` (`+LINE` and the file, as less
  does, P54); `args = ["{file}"]` is the "no position" row. The
  result is the words, then the arguments; the file path is one
  argument as it is, never split or quoted. `wait` is documentation
  only: the flag the reader puts in `$EDITOR` so that a GUI editor
  stays in the foreground; codeless never adds it. An entry may carry
  `verified = false`, which the documentation shows.
* **The rows to ship**, each confirmed from the editor's own `--help`
  or manual on the machine, or its documentation, before it ships
  without `verified = false`: `vi`/`vim`/`nvim` `+call
  cursor({line},{col})`; `hx`, `micro`, `zed` and `subl` (`wait =
  "-w"`) `{file}:{line}:{col}`; `nano` `+{line},{col}` (on macOS since 13
  `nano` is pico, which takes `+LINE` only, so the row must not break
  pico: check and say which form it has); `kak`, `emacs`,
  `emacsclient` `+{line}:{col}`; `code`/`cursor`/`windsurf` `--goto
  {file}:{line}:{col}` with `wait = "--wait"`; `joe`, `mcedit`, `pico`
  `+{line}`; `notepad++` `-n{line} -c{col}`
  with `wait = "-multiInst"`; `notepad` no position. An editor the
  agent cannot confirm ships `verified = false`, never a guess.
* **A file of your own**: `<config>/editors.toml`, the same format.
  `config_files::load` reads it beside `load_rules`
  (`crates/codeless-core/src/config_files.rs`): `ConfigLoad` gains
  `pub editors: EditorTable`, the shipped table with the user file
  over it; a user file that does not parse, or an entry without
  `args`, is a `ConfigIssue` with the file and the line, and the
  shipped table stays in effect; no file is no issue.
  `ConfigLoad::reload` loads everything again, so `config.reload`
  needs no new line. The command reads the table from the `ConfigLoad`
  slot at each call. The issue is checked through
  `Session::config_issues`, as `crates/codeless-core/tests/user_rules.rs`
  checks a bad rule file.
* **The run**: `run_composed(registry, argv, Mode::Foreground, None,
  "user.open_editor")`: the program gets the terminal through ext 1's
  handoff (no stdin declared, so `Input::Terminal` under a handover,
  codeless's own streams without one), and the dispatch returns a job
  handle whose job has finished, result `{exit, stdout: "", stderr:
  "", truncated: false}`; `--wait` returns the result, and
  `user.finished` carries it, so the status line (ext 1) shows
  `user.open_editor: exit 1` for an editor that failed. A program
  that is not there is 1004 `user.program_missing` as for any user
  command. No PTY test here: the handoff is ext 1's and tested.
* **The documentation**: `docs/configuration.md` gains a section "The
  editor" after "Hooks": the three places the program comes from and
  their order, that a GUI editor needs its wait flag in `$EDITOR`,
  the user file, the format with the example above, that an entry
  replaces by name, and the table of editors, forms, wait flags and
  verification, generated from `editors.toml` between the markers
  `<!-- editors: generated from crates/codeless-ext/editors.toml -->`
  and `<!-- /editors -->`. A test in `crates/codeless-ext/tests/editors.rs`
  renders the table from the shipped file and compares it with the
  text between the markers (the file is at
  `CARGO_MANIFEST_DIR/../../docs/configuration.md`, as
  `crates/codeless/tests/run.rs` reads docs); it fails when they
  differ and prints the expected text, so the section is pasted, not
  typed. The User commands section's last paragraph gains: a
  declaration named `open_editor` (or, after open-with, `open_with`)
  replaces the command codeless ships under that name, and
  `config.reload` brings the shipped one back once the declaration is
  gone.
* **Tests, inside-out.** `codeless-ext`: the table (parsing,
  replacement, `argv` for each form, the fallback, the basename rule,
  a property test that `{file}` is always one argument whatever the
  path holds). `codeless-core`, through `dispatch` on an in-process
  `Session::with_config`, the `EditorEnv` slot replaced by a lookup
  over a map the test owns (`VISUAL`, `EDITOR`, or neither), and the
  stub editor named by its absolute path there or in
  `editor.command`, so that nothing depends on the test process's
  environment: the precedence, the errors, the argv the stub captured
  (a `#!/bin/sh` script writing `"$@"` one per line to a file, as
  `crates/codeless-core/tests/user_foreground.rs` makes a program),
  the user `editors.toml`, the replacement by a declaration, with
  `wait_job` for the result and the foreground mutex of that file's
  pattern. `crates/codeless/tests/editor.rs`, the binary: `codeless
  run user.open_editor --wait` and `serve --headless` with `ctl`, the
  child's environment holding `EDITOR` and a `PATH` with the stub
  directory first, for the real lookup and the `PATH` resolution of
  a bare name. The core tests may set the environment of a child,
  never their own.
* Out of scope: the reload after the editor exits (return-and-reload
  adds it to this command's handler); a key binding (milestone
  question 4).

## Adjusted (2026-10-28; superseded 2026-10-31)

What the first adjustment said that no longer holds, so that nobody
builds it: the "composed entry point" was to take a composed
`Declaration`, which cannot carry a path with a space
(`Declaration::argv` splits `run`); it is `run_composed` with a list.
A shipped `user.open_editor` was to be "replaced by name" with no
mechanism named; `install` must unregister and re-register (above).
The stub editor was to go "first on `PATH`" in every test, and the
command was to read `VISUAL` and `EDITOR` straight from its own
environment; the in-process tests replace the `EditorEnv` lookup and
name the stub by its absolute path, and only the binary's tests set a
child's environment. The rest of
that section (the document and position, the option, the table, the
user file, the marker test, the rows) is folded into the refinement
above.

## Acceptance criteria

- [x] `EditorTable::argv` (pure, `codeless-ext`): for `["vim"]` on
      line 42, column 7 the arguments are `vim`, `+call cursor(42,7)`,
      the file; for `["hx"]` `hx`, `FILE:42:7`; for `["pico"]` (no
      `{col}` in its row) `pico`, `+42`, the file; for `["notepad"]`
      `notepad`, the file alone; for an editor not in the table, the
      editor, `+42`, the file; for `["code", "--wait"]` `code`,
      `--wait`, `--goto`, `FILE:42:7`; for `["notepad++.exe"]` and
      `["code.cmd"]` the `notepad++` and `code` rows. A property test:
      whatever the path holds (spaces, `{line}`, a colon), it arrives
      as one argument, unchanged, in every row.
- [x] A user table text with an entry naming `vim` changes what `vim`
      gets; an entry naming an editor the shipped file lacks positions
      it instead of the fallback; a user `[fallback]` replaces the
      shipped one; text that does not parse, or an entry without
      `args`, is an `Issue` with its line and leaves the table as it
      was (pure, `codeless-ext`).
- [x] `choose` (pure): `VISUAL` wins over `EDITOR`, `EDITOR` over the
      option, the option alone when neither is set; an empty or
      whitespace value, or one that is not UTF-8, counts as unset;
      `"code --wait"` is the words `code`, `--wait`.
- [x] Through `dispatch` on a `Session` whose `EditorEnv` lookup gives
      `EDITOR` as a stub editor's absolute path and no `VISUAL`, with
      a fixture file open at line 42: `user.open_editor` returns a job
      handle, `wait_job` gives `exit` 0, and the stub captured `+42`
      and the file path as its two arguments. With the lookup giving
      `VISUAL` as a second stub, that one runs and the first does
      not. With neither and `editor.command` naming a stub under a
      name in the table (a copy called `hx`), the stub captured
      `FILE:42:7` for column 7.
- [x] Through `dispatch`, with the lookup giving neither and
      `editor.command` empty: error 1004 `editor.none`, its message
      naming `VISUAL`, `EDITOR` and `editor.command`; nothing started
      (the stub's capture file is absent).
- [x] Through `dispatch`: with no document open, 1001
      `doc.no_current`; with a directory document current, 1003
      `doc.not_a_file`; nothing started.
- [x] A `Session` over a configuration directory with
      `editors.toml` naming `vim` with other `args` launches the stub
      called `vim` with those; after the file is changed on disk and
      `config.reload` runs, the new `args` are used; a file that does
      not parse is in `Session::config_issues` with the file and the
      line, and the stub still gets the shipped form.
- [x] A `Session` whose configuration declares
      `[commands.open_editor]` with `run` a stub runs that stub, with
      no `$EDITOR` lookup (the editor stub is not run, and with
      `editor.command` empty there is no 1004); `rpc.discover` lists
      `user.open_editor` once, with the declaration's description;
      after the declaration is removed from the file and
      `config.reload` runs, `user.open_editor` is the shipped command
      again (1004 `editor.none` with nothing set) and `rpc.discover`
      lists it once, under `user`, with the shipped description.
- [x] The binary (`crates/codeless/tests/editor.rs`), the real
      lookup: `codeless run user.open_editor --wait` on a fixture, the
      child's environment holding `EDITOR=vim` and a `PATH` whose
      first directory holds the stub `vim`, prints a result with
      `exit` 0, and the stub captured `+call cursor(42,7)` and the
      file; with `EDITOR="code --wait"` the stub `code` captured
      `--wait`, `--goto`, `FILE:42:7`. Under `serve --headless`,
      `codeless ctl user.open_editor` returns a job handle and
      `--wait` the result.
- [x] The editor table in `docs/configuration.md` between the markers
      is the one rendered from `editors.toml`: a test compares them,
      so `cargo xtask ci` fails when they differ, and prints the
      expected text.
- [x] `run_declaration`'s existing tests
      (`crates/codeless-core/tests/user_commands.rs`,
      `user_foreground.rs`, `hooks.rs`) pass unchanged after the
      refactor: a declared command and a hook behave as before.

## Execution notes

* **Crates:** codeless-ext (the table), codeless-config (the option),
  codeless-core (the command, the runner's entry point, the shipped
  list, the user file).
* **Commands:** adds user.open_editor; changes `user.rs` (`SHIPPED`,
  `install`, `run_composed`).
* **Depends on:** ext/milestone-1 (all merged). Not in parallel with
  ext 1's missing-program-warning (both edit `user.rs`).
* **Contracts:** the orchestrator edits `docs/command-api.md` and
  `docs/command-signatures.md` as the milestone's "Contract edits"
  list says, before or at the merge; the subagent does not.
* **Model:** opus.

## As built (orchestrator's notes)

* Verified by the orchestrator, 2026-11-03: `cargo xtask ci` green
  (after main was merged in), red 2 of 2, `cargo xtask stress` 10 of
  10; an independent review (opus) found no correctness bug.
* Review fixes by the orchestrator: the path property draws `{line}`,
  `{col}` and `{file}` whole, so that a path holding a placeholder is
  tested; `position` uses `doc::current` and `doc::not_a_file`; a stale
  comment in `user.rs`'s `install`.
* The command reference (`cargo xtask docs`) lists `user.open_editor`;
  xtask's docs test now allows the shipped `user.*` commands and still
  refuses a declared one.
* Two criteria are met in a slightly different form, accepted: the
  binary's `exit 0` case runs through `codeless run --batch`
  (`nav.goto`, then the command, then `job.wait`), since a one-shot
  `codeless run` has no document open; and the `user_methods` helpers
  of both `user_commands.rs` files leave out `user.open_editor`, since
  the shipped command is now among the `user.*` methods.
* Not done, noted for later: editor names match case-sensitively
  (`Code.exe` on Windows falls back to `+LINE`); a user row without
  `{file}` is accepted silently.
