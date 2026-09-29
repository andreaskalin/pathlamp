# Passing context

As a script author
I want the file, line, column, language, root and socket available to
my command, and the selection or document text on its input
so that my script can act on exactly what the reader is looking at,
without codeless inventing a second way to pass data.

## Refinement

* Sets exactly the seven environment variables `command-api.md` names:
  `CODELESS_SOCKET`, `CODELESS_SESSION`, `CODELESS_FILE`,
  `CODELESS_LINE`, `CODELESS_COL`, `CODELESS_LANG`, `CODELESS_ROOT`. No
  new variable is introduced by this story.
* `stdin` accepts the three declared values: `selection` (the current
  selection's text, or empty if none), `document` (the whole open
  document's text), `none` (the child's stdin is closed, not inherited
  from codeless's own terminal).
* Large data only ever goes on stdin, never in the environment, per the
  milestone's design note and the research's stated environment-size
  limit (`docs/research/external-scripting.md`, Main risks). This is
  enforced by construction, since the only large values (`selection`,
  `document`) are the two `stdin` options, never environment variables.
* `CODELESS_LINE`/`CODELESS_COL` use the same 1-based convention as
  everywhere else in the API (`docs/architecture.md`, Positions), and
  `CODELESS_LANG` is the same language identifier `doc.info` already
  reports.
* `CODELESS_ROOT` is the project root as already resolved for
  `fs`/ignore-rule purposes, not the shell's current working directory.
* Applies uniformly to `async`, `filter` and `foreground` commands built
  in the previous two stories; this story does not add a fourth mode or
  a fourth `stdin` option.

## Acceptance criteria

- [ ] A fixture command with `stdin = "none"` that prints its
      environment shows all seven `CODELESS_*` variables set to the
      values of a fixture session at a known file, line and column.
- [ ] A fixture command with `stdin = "selection"` receives exactly the
      selected text on its stdin, byte for byte, for a multi-line
      selection.
- [ ] A fixture command with `stdin = "document"` receives the whole
      open document's text, unmodified.
- [ ] A fixture command with `stdin = "none"` reads EOF immediately on
      its stdin (codeless does not leak its own terminal stdin to the
      child).
- [ ] `CODELESS_LANG` for an open `.rs` file matches what `doc.info`
      reports for the same document.

## Execution notes

* **Crates:** codeless-ext, codeless-core.
* **Commands:** none new.
* **Depends on:** filter-and-foreground.
* **Model:** sonnet.
