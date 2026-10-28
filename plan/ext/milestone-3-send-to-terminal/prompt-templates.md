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

## Adjusted (2026-10-28, against the code)

* **What exists and is reused.**
  * The facts: the selection's text and `range` from `sel.get`
    (`crates/codeless-tui/src/selection.rs`, reached by
    `Context::dispatch` as context-passing does); the document's path
    and `language: Option<String>` from `Open::current()`
    (`crates/codeless-model/src/lib.rs`: `Document::language`, what
    `CODELESS_LANG` carries); the project root from
    `commands/fs.rs::project_root`. `doc.info` does not report the
    language (`DocInfo` is `path`, `kind`, `revision`, `blocks`;
    context-passing found the same), so the third criterion names the
    model, not `doc.info`.
  * The pure part: `crates/codeless-ext/src/templates.rs` (new):
    `Templates::shipped()` with `refactor`, `explain` and `fix`,
    `replace(name, text)` from `[send.templates.<name>] text` of every
    layer (the `send` reserved table, shared with send-adapters),
    `render(text, &Facts) -> Rendered { text, unknown: Vec<String> }`
    with the four placeholders; literal text and unknown placeholders
    pass through unchanged; a missing language renders empty. Unit
    and property tests here, no process started. `codeless-ext` has
    `proptest` through the workspace as `codeless-keymap` does.
  * `{path}`: relative to the project root when the document is
    under it (what an agent in that project can open), else as the
    document has it. `{line}`: the selection's first line, from
    `sel.get`'s `range.start.line`, not the cursor's.
* **What the story got wrong or left open.**
  * `{language}` "as `doc.info` reports it": `doc.info` has no such
    field; the model's `language` is the source.
  * "A warning-level message": `render` returns the unknown names,
    and send-ui's `user.send` reports them as `warnings` in its
    result; nothing is drawn by this story.
  * `{path}` relative to the root, `{line}` the selection's start:
    unsaid before, said above.
  * The DoD's command exposure comes with send-ui, as the story
    says; this story is the library and the configuration.
* **Files touched:** `crates/codeless-ext/src/templates.rs` (new),
  `lib.rs`, `send.rs` (skipping `templates` among the targets, if
  send-adapters merged first; else the reverse), tests under
  `crates/codeless-ext/`, `docs/configuration.md` (the templates
  paragraph of "Sending to a terminal": the three shipped texts, the
  placeholders, replacing by name).
* **Split roles:** none.
* **Points:** 3 (unchanged).
* **Model:** sonnet.

## Acceptance criteria

- [ ] Rendering the shipped `refactor` template against fixture
      facts produces a text with `{selection}`, `{path}` and `{line}`
      all substituted for the fixture's concrete values, the
      selection's text byte for byte.
- [ ] An unknown placeholder (`{bogus}`) is left in the rendered text
      unchanged and is listed in the result's `unknown`; the render
      is not an error.
- [ ] `{language}` substitutes the document's `language` as the model
      has it (`rust` for a `.rs` file); a document with none renders
      it empty.
- [ ] With no `[send.templates.*]` configured, `refactor`, `explain`
      and `fix` exist and render; a `[send.templates.refactor]` in
      the user file replaces the shipped text, and a new name adds a
      template.
- [ ] Property test: rendering never panics for any template text and
      any facts, and every substituted value occurs literally in the
      output.

## Execution notes

* **Crates:** codeless-ext.
* **Commands:** none (library-level; exposed through send-ui's
  `user.send` in the next story).
* **Depends on:** ext/milestone-1 (the crate); send-adapters only for
  the shared `[send]` table, which either story may add first.
* **Model:** sonnet.
