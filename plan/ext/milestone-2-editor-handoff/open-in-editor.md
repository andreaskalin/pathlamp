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
* A small lookup table, keyed by the resolved program's basename, maps
  to that editor's line-number argument form; an editor not in the
  table is opened with just the file path. Building this table's
  entries is part of this story's work: an entry that cannot be
  confirmed from the editor's own `--help` output or documentation is
  marked unverified in a code comment, and the file still opens (with
  no line argument) rather than guessing at a flag.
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
- [ ] An editor not present in the lookup table is launched with the
      file path only, no line argument (the stub captures argv with
      exactly one entry).
- [ ] `codeless ctl user.open_editor` with no document open returns
      error 1002 (nothing to do), exercised through the dispatcher.

## Execution notes

* **Crates:** codeless-ext.
* **Commands:** adds user.open_editor.
* **Depends on:** ext/milestone-1.
* **Model:** sonnet.
