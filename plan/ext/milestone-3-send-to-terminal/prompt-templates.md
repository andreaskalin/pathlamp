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

## Adjusted (2026-11-15, against the code)

Little has moved under this story; where this section and the one of
2026-10-28 differ, this one holds.

* **Stale.**
  * The name of the facts. `codeless_ext::context::Facts` exists
    since ext 1 (the context variables). The template's facts are a
    type of their own in `templates.rs` (`Fill`: selection, path,
    line, language), not a second `Facts`.
  * "`send.rs` (skipping `templates` among the targets, if
    send-adapters merged first; else the reverse)": no longer shared.
    `templates.rs` reads `[send.templates.<name>]` from a file's
    text itself and touches nothing of `send.rs`; skipping
    `templates` among the tools, and the reserved table `send` in
    `codeless-config`, are send-adapters'. The two stories share
    only a line of `lib.rs` and the documentation section.
  * The project root is `commands/fs.rs::default_root(open)` (what
    `CODELESS_ROOT` carries, `commands/user_context.rs`); the
    language and the path are read as that file reads them. All of
    it is send-ui's to call; this story takes them as values.
* **Security.**
  * *One pass.* The template's text is scanned for placeholders
    once; what is put in is never scanned again. A selection that
    holds `{path}`, or a file named `{selection}`, stays as it is.
    Without this a file could make the template pull in more than
    the reader selected. It is a criterion and a property now.
  * *No sanitising here.* The rendered text is made safe in one
    place, the adapter's `Body` (send-adapters), with whatever a
    template's own text or a file's name holds. `render` passes its
    values through as they are, and its tests say so, so that
    nobody adds a second, different cleaning here.
  * *What a template cannot do.* It cannot make the selection
    harmless to an agent: the file's text is sent as part of an
    instruction, and an agent may act on what it says. The
    documentation says that (agent-recipe); no shipped template
    pretends otherwise.
* **Files touched:** `crates/codeless-ext/src/templates.rs` (new),
  `src/lib.rs`, tests under `crates/codeless-ext/tests/`,
  `docs/configuration.md` (the templates paragraph of "Sending to a
  terminal": the three shipped texts, the placeholders, replacing by
  name; the section is opened by whichever of this story and
  send-adapters merges first).
* **Split roles:** none: pure, no program started, nothing written
  to a terminal, and the cleaning is not here.
* **Points:** 3 (unchanged).
* **Model:** sonnet.

## Acceptance criteria

- [ ] Rendering the shipped `refactor` template against fixture
      values produces a text with `{selection}`, `{path}` and
      `{line}` all substituted for the fixture's concrete values,
      the selection's text byte for byte, control characters
      included.
- [ ] An unknown placeholder (`{bogus}`) is left in the rendered text
      unchanged and is listed in the result's `unknown`; the render
      is not an error.
- [ ] `{language}` substitutes the document's `language` as the model
      has it (`rust` for a `.rs` file); a document with none renders
      it empty.
- [ ] One pass: a selection whose text is `{path} {bogus}` renders
      with those characters as they are, `unknown` stays empty, and
      a path named `{selection}` is not replaced by the selection.
- [ ] With no `[send.templates.*]` configured, `refactor`, `explain`
      and `fix` exist and render; a `[send.templates.refactor]` in
      the user file replaces the shipped text, and a new name adds a
      template. A template without `text`, or with a `text` that is
      not a string, is an issue with its line, and the shipped or
      lower text stays.
- [ ] Property test: rendering never panics for any template text and
      any values, every substituted value occurs literally in the
      output, and for a template with no placeholder the output is
      the template.

## Execution notes

* **Crates:** codeless-ext.
* **Commands:** none (library-level; exposed through send-ui's
  `user.send`).
* **Depends on:** ext/milestone-1 (the crate, merged). Nothing of
  send-adapters.
* **Model:** sonnet.

**Documentation held back (orchestrator, 2026-11-15).** No command uses
templates until send-ui, so `docs/configuration.md` does not describe
them yet: a reader would configure `[send.templates]` and nothing would
happen. send-ui opens the section "Sending to a terminal" with the text
below, placed before "Inspecting":

````markdown
## Sending to a terminal

### Instruction templates

A template is a named text with the selection, the file and the
language filled in. Three ship with codeless, so sending works with no
configuration:

| Name | Text |
| --- | --- |
| `refactor` | `Refactor this code:\n\n{selection}\n\n{path}:{line}` |
| `explain` | `Explain what this code does:\n\n{selection}\n\n{path}:{line}` |
| `fix` | `Find and fix the bug in this code:\n\n{selection}\n\n{path}:{line}` |

Declare or replace a template by name in any configuration file:

```toml
[send.templates.refactor]
text = "Refactor this method:\n\n{selection}\n\n{path}:{line}"

[send.templates.review]
text = "Review this {language} code:\n\n{selection}"
```

A name that ships replaces the shipped text; a new name adds a
template. A later file replaces an earlier one. A table without `text`,
or with a `text` that is not a string, is reported with its line and
leaves the shipped or earlier text as it was.

The placeholders are:

| Placeholder | Filled with |
| --- | --- |
| `{selection}` | the selected text, exactly as the file has it |
| `{path}` | the file's path, relative to the project root when the file is under it |
| `{line}` | the first line of the selection |
| `{language}` | the document's language (`rust` for a `.rs` file), empty when it has none |

The template's text is read once, left to right. What is put in is never
read again: a selection that contains `{path}`, or a file named
`{selection}`, shows up as those characters. A name in braces that is
not a placeholder (`{bogus}`) stays in the text as written and is
reported as a warning; it does not stop the sending. Braces around
anything else are plain text.

A template cannot make the selection harmless to an agent. The file's
text is sent as part of an instruction, and an agent may act on what it
says; read what you send. Filling a template does not clean the text:
making it safe for a terminal is done once, when it is sent.
````

