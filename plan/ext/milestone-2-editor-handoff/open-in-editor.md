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
  table keyed by the program's basename maps to that editor's
  line-and-column argument form (the milestone's design notes list the
  editors and the rules); an editor not in the table is opened with
  `+LINE`, as less does. Building this table's entries is part of this
  story's work: an entry that cannot be confirmed from the editor's
  own `--help` output or documentation is marked unverified in a code
  comment and uses the `+LINE` fallback rather than a guessed flag.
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
- [ ] `codeless ctl user.open_editor` with no document open returns
      error 1002 (nothing to do), exercised through the dispatcher.

## Execution notes

* **Crates:** codeless-ext.
* **Commands:** adds user.open_editor.
* **Depends on:** ext/milestone-1.
* **Model:** sonnet.
