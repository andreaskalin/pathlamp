# Open in the editor

As a reader
I want to open the file I am viewing in my own editor at the exact
line I am reading
so that I can look closer or make a change without leaving my normal
editing setup.

## Refinement

* Adds `user.open_editor` (mode `foreground`), shipped in the default
  profile as an ordinary user command per this track's design stance,
  not a special-cased built-in.
* Resolution order for the program to run: `$VISUAL`, then `$EDITOR`,
  then a configured `[editor] command`. None set returns error 1004
  (unavailable), with a message naming which of the three the reader
  can set.
* The current file and line come from the session's navigation state,
  delivered through the same `CODELESS_FILE`, `CODELESS_LINE`,
  `CODELESS_COL` environment variables every user command receives
  (ext/milestone-1's context-passing story) — no new mechanism.
* The value of `$VISUAL`/`$EDITOR` is split into words; the first is
  the program and the rest are kept as its leading arguments. A lookup
  table keyed by the program's basename (less a Windows executable
  extension) maps to that editor's line-and-column argument form (the
  milestone's design notes list the editors and the rules); an editor
  not in the table is opened with `+LINE`, as less does.
* **The table is data, not a `match`**: `crates/codeless-ext/editors.toml`,
  embedded with `include_str!` and parsed by `codeless-ext`, in the
  shape the rule files of P50 set. One entry per editor; placeholders
  `{file}`, `{line}` and `{col}` are replaced in each argument, and an
  entry whose `args` names no `{col}` gets the line alone:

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

  `wait` is documentation only: the flag the reader puts in `$EDITOR`
  so that a GUI editor stays in the foreground; codeless never adds
  it. An entry may carry `verified = false`, which the documentation
  shows; it replaces the "unverified in a code comment" marking, since
  there is no code to comment.
* **A file of your own**: `<config>/editors.toml`, in the same shape,
  read by `codeless-core`'s configuration loading as the rule files
  are (`config_files.rs`) and handed to `codeless-ext` as text, so
  `codeless-ext` still depends only on `codeless-command`. An entry
  in the user file **replaces** the shipped entry for every name it
  lists and adds the names it is first to claim; a user `[fallback]`
  replaces the shipped one. A user file that does not parse is
  reported as configuration errors are (file and line), and the
  shipped table stays in effect. `config.reload` re-reads it.
* **The documentation's editor table is generated** from the shipped
  file, as the command reference is from `rpc.discover`: `docs/
  configuration.md` gains a section "Editors" that says where the file
  is, the format with the example above, that an entry replaces by
  name, and the generated table of editors, forms, wait flags and
  verification. Building the table's entries is part of this story's
  work: each is confirmed from the editor's own `--help` output or
  documentation, or marked `verified = false`.
* Out of scope: waiting for the editor to exit and reloading (next
  story); this story only launches it, correctly positioned.

## Adjusted (2026-10-28, against the code)

* **What exists and is reused.**
  * The document and the position: `Open::current()` and
    `Open::location()` (`crates/codeless-core/src/commands/open.rs`)
    give the current `Document` and `Location { path, pos: Pos {
    offset, line, col }, .. }`, 1-based. `watch::has_file(path, kind)`
    (`crates/codeless-core/src/watch.rs`) says whether the document is
    a file on disk (`-`, a directory, a results or a help document
    are not). `doc.reload` (`commands/doc.rs`) answers 1001
    `doc.no_current` with no document and 1003 `doc.not_a_file` for
    those; this command answers the same two, so the last criterion's
    1002 is 1001 now.
  * The runner: ext 1's `commands/user.rs` runs a `Declaration` as a
    job in its mode (`run_declaration`, named in the hooks story),
    `user_context.rs` builds `CODELESS_FILE`, `CODELESS_LINE` and
    `CODELESS_COL` from the same location, and the viewer's `Handoff`
    slot does the terminal handoff for `foreground` (foreground-mode).
    The editor is a declaration composed here, not read from a file:
    `run` the editor's argv, `mode = foreground`, no stdin wish (the
    child gets the terminal, P69 7), `stdout` ignored, no timeout.
    That needs an entry point of `commands/user.rs` that takes a
    composed declaration (argv, mode, stdin) instead of a name; this
    story adds it if user-commands left none, and open-with and ext 3
    use it. As for any foreground command the dispatch returns the
    job handle and `--wait` the result, whose `exit` is the editor's.
  * The editor's value: `VISUAL`, then `EDITOR`, from codeless's own
    environment (`std::env::var_os`), then the option
    `editor.command`, new, registered in
    `codeless_config::Options::builtin`
    (`crates/codeless-config/src/lib.rs`) in the form of
    `nav.external_command`: a string, empty by default, "split on
    whitespace into the program and fixed arguments". None of the
    three set: 1004 `editor.none`, the message naming all three.
  * The table: `crates/codeless-ext/src/editors.rs` (new, pure)
    parses the TOML of the refinement with `toml` and `serde`, which
    `codeless-ext` has from ext 1: `EditorTable::shipped()` from the
    embedded `crates/codeless-ext/editors.toml`, `replace(text)` for
    the user's file (an entry replaces the shipped one for every name
    it lists, a `[fallback]` replaces the fallback), and
    `argv(editor_words, file, line, col) -> Vec<String>`: the first
    word's basename less `.exe`, `.cmd` or `.bat` finds the entry;
    `{file}`, `{line}` and `{col}` are replaced in each of its `args`,
    alone in an argument or inside one (`{file}:{line}:{col}`); an
    entry with no `{col}` in its `args` gets no column; no entry:
    `+LINE` and the file after the editor's own words; `args =
    ["{file}"]` is the "no position" row. The file path is one
    argument as it is, never split or quoted.
  * The user's file: `config_files::load`
    (`crates/codeless-core/src/config_files.rs`) reads
    `rules/<language>.toml` of the configuration directory with
    `load_rules`, keeps the shipped set when a file does not parse and
    reports it as a `ConfigIssue` with the file and the line.
    `ConfigLoad` gains `editors: EditorTable`, loaded the same way
    from `editors.toml` of that directory, and `ConfigLoad::reload`
    (what `config.reload` calls) reads it again; the command reads
    the table from the `ConfigLoad` slot at each call. The issue is
    checked through the session's issue list (`Session::config_issues`),
    as `crates/codeless-core/tests/user_rules.rs` checks a bad rule
    file; `config.sources` lists option layers only, and the rule
    files are not in it either.
  * The documentation's table: nothing in `cargo xtask ci` compares a
    document with data today (`xtask/src/main.rs::ci` runs fmt,
    clippy, test, deny, third-party, publish-metadata), but tests that
    read `docs/*.md` exist (`crates/codeless/tests/run.rs`,
    `crates/codeless-core/tests/search_files.rs`). The check is a
    test in `codeless-ext` that renders the table from `editors.toml`
    and compares it with the text between two marker comments in
    `docs/configuration.md`; `cargo test`, and so `ci`, fails when
    they differ, and the test prints the expected text so the section
    is pasted, not typed.
  * Tests: a stub editor is a `#!/bin/sh` script in a temp directory
    put first on `PATH`, writing its arguments one per line to a file,
    as `crates/codeless/tests/external_policy.rs` does for the URL
    program; `serve --headless` with `codeless ctl user.open_editor
    --wait` runs it with no terminal (foreground-mode's sixth
    criterion), or an in-process `Session` with `wait_job`. No PTY
    test here: the handoff is ext 1's.
  * The rows, as the agent starts: `vi`/`vim`/`nvim` `+call
    cursor({line},{col})`; `hx`, `micro`, `zed`, `subl`
    `{file}:{line}:{col}`; `nano` `+{line},{col}`; `kak`, `emacs`,
    `emacsclient` `+{line}:{col}`; `code`/`cursor`/`windsurf` `--goto
    {file}:{line}:{col}`; `joe`, `mcedit`, `pico` `+{line}`;
    `notepad++` `-n{line} -c{col}`; `notepad` no position. Each is
    confirmed from the editor's own documentation or `--help` before
    it ships without `verified = false`.
* **What the story got wrong or left open.**
  * "Shipped in the default profile as an ordinary user command" is
    not possible with P69's `run` and parameter-less declarations
    (milestone, question 1): the command is a Rust command of
    `codeless-core` that composes the declaration.
  * `[editor] command` is the option `editor.command`.
  * 1002 for no document is 1001 `doc.no_current`; a document that is
    not a file is 1003 `doc.not_a_file`.
  * "Exercised through `config.sources`" is through the issue list.
  * "Generated table, `ci` fails when they differ" is a test with
    markers, since no document is generated by `xtask` today.
* **Files touched:** `crates/codeless-ext/src/editors.rs` (new),
  `editors.toml` (new), `lib.rs`, `crates/codeless-config/src/lib.rs`
  (the option), `crates/codeless-core/src/config_files.rs`,
  `commands/editor.rs` (new), `commands/user.rs` (the composed entry
  point), `commands/mod.rs`, tests under `crates/codeless-ext/`,
  `crates/codeless-core/tests/` and `crates/codeless/tests/`,
  `docs/configuration.md` (a section "The editor": the three places,
  the file, the format, the generated table between markers).
* **Split roles:** none.
* **Points 5 → 6**: the option, the composed entry point and the
  marker test are new to the story; the rows' verification is the
  work P54 counted.
* **Model:** sonnet.

## Acceptance criteria

- [ ] With `$VISUAL` unset and `$EDITOR=vim`, `codeless ctl
      user.open_editor --wait` on line 42 of a fixture file runs the
      stub `vim` with an argument that opens it at line 42 (the stub
      captures argv); the dispatch without `--wait` returns a job
      handle, and the result has `exit` 0.
- [ ] `$VISUAL` takes precedence over `$EDITOR` when both are set;
      with both unset, the option `editor.command` is used.
- [ ] With neither `$VISUAL` nor `$EDITOR` set and `editor.command`
      empty, the command returns error 1004 `editor.none`, naming the
      three in its message, and starts nothing.
- [ ] An editor not present in the lookup table is launched with
      `+42` and the file path (the stub captures argv with exactly two
      entries).
- [ ] With `$EDITOR=hx` on line 42, column 7, the stub is launched
      with `FILE:42:7`; with an editor whose form takes no column
      (`pico`), the stub receives the line alone.
- [ ] With `$EDITOR=notepad`, the stub receives the file path only:
      a table row may say "no position", and then `+LINE` is not sent.
- [ ] With `$EDITOR="code --wait"`, the program run is `code`, its
      first argument is `--wait`, and the file and position follow in
      that editor's form.
- [ ] With `$EDITOR=notepad++.exe` (or `code.cmd`), the lookup finds
      the `notepad++` (or `code`) row: the executable extension is not
      part of the key.
- [ ] A user `editors.toml` with an entry naming `vim` changes the
      arguments `vim` is launched with, and an entry naming an editor
      the shipped file lacks positions it instead of the fallback; a
      user file that does not parse is a configuration issue naming
      the file and the line, and the shipped entries stay in effect;
      after the user file is changed and `config.reload` runs, the
      new entry is used.
- [ ] The editor table in `docs/configuration.md` is the one rendered
      from `editors.toml`: a test compares them, so `cargo xtask ci`
      fails when they differ.
- [ ] `codeless ctl user.open_editor` with no document open returns
      error 1001 `doc.no_current`, and with a directory or results
      document current 1003 `doc.not_a_file`, exercised through the
      dispatcher; nothing is started.

## Execution notes

* **Crates:** codeless-ext, codeless-config (the option),
  codeless-core (the command, the user file).
* **Commands:** adds user.open_editor.
* **Depends on:** ext/milestone-1 (user-commands, context-passing,
  foreground-mode).
* **Model:** sonnet.
