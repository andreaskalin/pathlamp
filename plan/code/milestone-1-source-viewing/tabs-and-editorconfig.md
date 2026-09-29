# Tabs and editorconfig

As a reader
I want tabs expanded at the width the project itself declares
so that indentation lines up the way the file's own author intended,
without me setting anything.

## Refinement

* Tab width resolution order, per the milestone's design notes:
  `.editorconfig` (via `ec4rs`, Apache-2.0) for the file being viewed,
  then the `tabs.width` config option, then a hard default of 8.
  `.editorconfig`'s `charset` key is read and applied when the file's
  bytes are decoded, alongside `codeless-text`'s existing lossy UTF-8
  handling.
* `.editorconfig` lookup walks from the file's directory upward,
  matching sections by glob against the file's relative path, per the
  EditorConfig format; `ec4rs` implements this matching, this story
  does not reimplement glob matching.
* Tab expansion itself is `codeless-text`'s existing display-width
  logic (`docs/architecture.md`, Crates table: "tab expansion" is
  listed under `codeless-text`'s responsibilities); this story wires
  the resolved width into it for source documents, it does not write a
  new expansion algorithm.
* `indent_style` (tabs vs. spaces) and other EditorConfig keys besides
  `tab_width`/`indent_size` and `charset` are out of scope: codeless
  never writes, so indent style has nothing to normalise.
* A file outside any project root, or with no `.editorconfig`
  anywhere above it, falls through cleanly to the config option and
  then to 8, with no error and no warning spam.
* `fs.stat`/`fs.resolve` (existing commands) already establish the
  project root walked for other purposes; this story reuses that walk
  rather than defining a second notion of "project root".

## Acceptance criteria

- [ ] A fixture project with a `.editorconfig` setting `tab_width = 2`
      for `*.py` renders a Python file's tabs at 2 columns; a `.go`
      file in the same tree, not matched by that section, falls back
      to the `tabs.width` option or 8.
- [ ] A fixture with `charset = latin1` decodes correctly where a
      naive UTF-8 decode would corrupt the file (verified against a
      byte sequence that is invalid UTF-8 but valid Latin-1).
- [ ] With no `.editorconfig` anywhere above the file and no
      `tabs.width` set, tabs expand at 8 columns.
- [ ] `codeless run config.set name=tabs.width value=4` then opening a
      file with no `.editorconfig` expands tabs at 4 columns.
- [ ] `.editorconfig` section matching respects glob precedence
      (a more specific pattern such as `Makefile` overrides a broader
      `*` section in the same file), checked against an `ec4rs` test
      fixture.

## Execution notes

* **Crates:** codeless-source, codeless-text.
* **Commands:** doc.parse (existing, extended: tab width applied to
  `source` documents), config.get / config.set (existing, for
  `tabs.width`).
* **Depends on:** source-documents.
* **Model:** sonnet.
