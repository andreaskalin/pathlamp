# Open with another program

As a reader
I want files codeless cannot show, such as images and PDFs, opened in
the right external program automatically
so that "open" always does something sensible, even outside markdown
and source code.

## Refinement

* Adds `user.open_with`. Config: `[open_with.<kind>]` rules mapping a
  file classification, already produced by `fs.classify`, to a `run`
  program and a `mode` (default `async`, so a GUI viewer does not hold
  codeless's terminal; a rule can set `mode = "foreground"` for a
  program that wants it, reusing the same modes ext/milestone-1
  already built rather than inventing a sixth).
* Reuses `fs.classify`'s existing classification rather than defining a
  second notion of file kind, calling it as a command through the
  dispatcher rather than depending on `codeless-fs` directly (composition
  across domains happens in `codeless-core`, `docs/architecture.md`,
  Crates: "Rules"); example rules: `[open_with.image] run =
  "xdg-open"`, `[open_with.pdf] run = "xdg-open"`. The opener differs
  by platform: `xdg-open` on Linux and the BSDs, `open` on macOS
  (`open -W` waits, for a `foreground` rule). The documentation's
  examples show both, so a reader on a Mac is not sent to a program
  that does not exist there.
* A file kind with no configured rule returns error 1003 ("not
  permitted": binary file), unchanged from what happens today when
  codeless is asked to view an unclassified binary.
* The file path is passed as the program's single argument, not on
  stdin — there is no "document" to feed a binary file, so this command
  always declares `stdin = "none"`.
* This command is what the directory view's "open" action falls back
  to for a file codeless cannot show; wiring that fallback into the
  directory key handling belongs to the track that owns that view, not
  here.

## Acceptance criteria

- [ ] A fixture image file classified by `fs.classify` as `image`,
      opened via `codeless ctl user.open_with path=...`, spawns the
      configured `run` program with the file path as its only argument
      (stub captures argv).
- [ ] A file kind with no configured rule returns error 1003, unchanged
      from the no-open-with-configured case.
- [ ] `[open_with.pdf]` and `[open_with.image]` can be configured
      independently; changing one rule's `run` value does not affect
      the other's invocation.
- [ ] A rule with `mode = "async"` returns before the spawned program
      exits; a rule with `mode = "foreground"` restores and redraws
      codeless's screen after the program exits, exercised through the
      dispatcher in both cases.

## Execution notes

* **Crates:** codeless-ext, codeless-core (composes with codeless-fs's
  classification; codeless-ext itself depends only on codeless-command).
* **Commands:** adds user.open_with.
* **Depends on:** ext/milestone-1.
* **Model:** sonnet.
