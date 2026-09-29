# Instruction templates

As a reader
I want a named instruction template with the selection, path, line and
language filled in
so that sending code to an agent takes one keystroke and a choice, not
retyping the instruction every time.

## Refinement

* Templates declared in configuration: `[send.templates.refactor] text
  = "Refactor this method:\n\n{selection}\n\n{path}:{line}"`, and
  similarly for other named templates the default profile ships (for
  example `explain`, `fix`).
* Placeholders: `{selection}`, `{path}`, `{line}`, `{language}`.
  Rendering substitutes literal text; an unknown placeholder is left in
  the output unchanged and produces a warning, not an error — a typo in
  a configured template must not block sending.
* Rendering is a pure function in codeless-ext,
  `render_template(text, ctx) -> String`, unit-tested without spawning
  any process.
* The selection's path, line and language come from `sel.get` and
  `doc.info` (already in the catalogue), not a second lookup.
* A default template set ships so the feature works with zero
  configuration, per the project's "useful with zero configuration"
  principle.

## Acceptance criteria

- [ ] Rendering the "refactor" template against a fixture selection
      produces a string with `{selection}`, `{path}` and `{line}` all
      substituted for the fixture's concrete values.
- [ ] An unknown placeholder (`{bogus}`) is left in the rendered text
      unchanged and produces a warning-level message, not an error.
- [ ] `{language}` substitutes the value `doc.info` reports for the
      open file, for example `rust` for a `.rs` file.
- [ ] With no `[send.templates.*]` configured, at least one default
      template still renders successfully.
- [ ] Property test: rendering never panics for any combination of
      present or missing placeholders in a template string.

## Execution notes

* **Crates:** codeless-ext.
* **Commands:** none (library-level; exposed through send-ui's command
  in the next story).
* **Depends on:** send-adapters.
* **Model:** sonnet.
