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

## Acceptance criteria

- [ ] With `$VISUAL` unset and `$EDITOR=vim`, `codeless ctl
      user.open_editor` on line 42 of a fixture file spawns `vim` with
      an argument that opens it at line 42 (asserted against a fake
      `vim` stub capturing argv).
- [ ] `$VISUAL` takes precedence over `$EDITOR` when both are set.
- [ ] With neither `$VISUAL` nor `$EDITOR` set and no `[editor]
      command` configured, the command returns error 1004.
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
      user file that does not parse is reported as a configuration
      error and the shipped entries stay in effect, exercised through
      `config.sources`.
- [ ] The editor table in `docs/configuration.md` is generated from
      `editors.toml`; `cargo xtask ci` fails when they differ.
- [ ] `codeless ctl user.open_editor` with no document open returns
      error 1002 (nothing to do), exercised through the dispatcher.

## Execution notes

* **Crates:** codeless-ext, codeless-core (reads the user file),
  xtask (the generated table).
* **Commands:** adds user.open_editor.
* **Depends on:** ext/milestone-1.
* **Model:** sonnet.
