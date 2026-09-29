# Arguments in the manner of less

As a reader
I want the `+N`, `+/pattern` and `+G` conventions, and to move between
several files on the command line
so that habits built from years of `less` carry over without
relearning anything.

## Refinement

* `+N` opens at line `N` (1-based, matching `docs/architecture.md`'s
  `line`/`col` convention). `+/pattern` opens with the first match of
  `pattern` (a `text.search` call under the hood) already found and
  the view positioned there. `+G` opens at the end of the file, the
  same target `G` reaches interactively.
* These are parsed at the CLI layer and translated into the same
  commands a key binding or script would issue — `view.goto`,
  `search.start`/`search.accept`, and `view.goto` at end-of-file
  respectively — so the CLI does not gain a second way of moving the
  cursor that key bindings do not share.
* Several files on the command line (`codeless a.md b.md c.md`)
  behave like `less`: the first opens, and next/previous file
  commands (`:n`/`:p` in `less`'s own vocabulary, reachable in
  codeless through existing navigation commands operating over the
  file list) move between the rest without re-invoking the binary.
  Reaching the end of the last file with `+G`-style "quit at end"
  behaviour is out of scope here; that is `less -e`-style
  auto-quit, which this story does not add unless requested.
* `+cmd` for an arbitrary command string, beyond the three named
  forms, is out of scope for this story — only `+N`, `+/pattern` and
  `+G` are implemented.
* A `+/pattern` with no match in the target file opens the file at
  the top and reports that nothing matched, rather than failing to
  open the file at all.

## Acceptance criteria

- [ ] `codeless +42 fixture.md` opens with the view positioned at line
      42.
- [ ] `codeless +/needle fixture.md` opens with the cursor at the
      first match of `needle` in the file, exercised through the
      command line and matching what `codeless run text.search
      path=fixture.md pattern=needle` finds as the first hit.
- [ ] `codeless +G fixture.md` opens positioned at the last line of
      the file.
- [ ] `codeless a.md b.md` opens `a.md` first; the next-file command
      moves to `b.md`; the previous-file command returns to `a.md`.
- [ ] `codeless +/missing fixture.md` where `missing` has no match
      opens at the top of the file and reports no match, rather than
      exiting with an error.

## Execution notes

* **Crates:** codeless.
* **Commands:** none (CLI argument handling that dispatches to
  existing `view.goto`, `search.*` commands).
* **Depends on:** pager-mode.
* **Model:** sonnet.
