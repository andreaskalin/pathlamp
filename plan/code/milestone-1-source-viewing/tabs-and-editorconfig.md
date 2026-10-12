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

## Adjusted 2026-10-12 (orchestrator, against the code as built; P49)

These rulings replace what the refinement and the criteria say where
they differ. Tabs are not expanded by `doc.parse`: the document keeps
its tabs, and the client's layout expands them
(`LayoutOptions::tab_width`, 4 today, in `codeless-layout`).

* **Default 4, everywhere** (Andreas, 2026-10-12), not 8. Where a
  criterion says 8, read 4.
* **Option** `tabs.width`: an integer from 1 to 16, default 4. It is
  the tab width of every document a client lays out: source, text and
  the code blocks of markdown. The viewer and `codeless render` both
  honour it; a change in a running viewer lays the document out again,
  as `view.join_lines` does.
* **Model** (`docs/architecture.md`, approved by Andreas): a document
  has `tab_width`, serialised only when set. Core sets it when it
  parses a file (`doc.parse`, `doc.open`, reload) from the file's
  `.editorconfig`: `tab_width`, else `indent_size` when that is a
  number. A value outside 1 to 16 is no value. A client uses the
  document's `tab_width`, else the option.
* **Where the lookup lives:** `codeless-source` is pure and stays so.
  `codeless-fs` reads `.editorconfig` with `ec4rs` (the dependency is
  `codeless-fs`'s; recorded in `THIRD-PARTY.md`; `cargo deny check`
  passes) and gives core the two properties. The walk upward is
  EditorConfig's own, ending at `root = true` or the file system's
  root; it is not cut at the project root, and it is not
  reimplemented. Standard input and generated documents (directory,
  results, help) have no lookup. An `.editorconfig` that cannot be
  read or parsed is as if absent: no error, no message.
* **Charset:** with `charset = latin1` core decodes the file's bytes as
  ISO 8859-1 (each byte is its code point; `codeless-text` gets the
  pure constructor); offsets are into the decoded text, as
  `docs/architecture.md` (Positions) says already. `utf-8`,
  `utf-8-bom` and no charset decode as today. `utf-16be` and
  `utf-16le` are not read: the file decodes as today (out of scope,
  noted in the user documentation).
* Criterion 4 is checked with `codeless --set tabs.width=4 ...` or a
  `run --batch`: one `codeless run` is one transient core.
* **Stability:** with no `.editorconfig` and the option unset, every
  existing snapshot is unchanged. A file without tabs is drawn the
  same whatever the width. Walk through in a terminal: a Go file and a
  Makefile with tabs, with and without an `.editorconfig`, the column
  cursor and a mouse selection across tabs at width 2 and 8, and
  `config.set name=tabs.width value=8` through `ctl` in a running
  viewer.
* User documentation: `docs/configuration.md` (the two options of this
  milestone that exist by then, and what `.editorconfig` gives).
* Model: opus (five crates, one model field).

## Acceptance criteria

- [x] A fixture project with a `.editorconfig` setting `tab_width = 2`
      for `*.py` renders a Python file's tabs at 2 columns; a `.go`
      file in the same tree, not matched by that section, falls back
      to the `tabs.width` option or 8.
- [x] A fixture with `charset = latin1` decodes correctly where a
      naive UTF-8 decode would corrupt the file (verified against a
      byte sequence that is invalid UTF-8 but valid Latin-1).
- [x] With no `.editorconfig` anywhere above the file and no
      `tabs.width` set, tabs expand at 8 columns.
- [x] `codeless run config.set name=tabs.width value=4` then opening a
      file with no `.editorconfig` expands tabs at 4 columns.
- [x] `.editorconfig` section matching respects glob precedence
      (a more specific pattern such as `Makefile` overrides a broader
      `*` section in the same file), checked against an `ec4rs` test
      fixture.

## Execution notes

* **Crates:** codeless-fs, codeless-text, codeless-model, codeless-config, codeless-core, codeless-layout (read), codeless-tui, codeless (render).
* **Commands:** doc.parse (existing, extended: tab width applied to
  `source` documents), config.get / config.set (existing, for
  `tabs.width`).
* **Depends on:** source-documents.
* **Model:** sonnet.

## As built (2026-10-12)

* `codeless_fs::editorconfig(path)` (`crates/codeless-fs/src/
  editorconfig.rs`, ec4rs 1.2) gives `tab_width` and whether the file
  is Latin-1; core's `read` decodes by it and `parse` sets
  `Document.tab_width` (`doc.parse`, `doc.open`, `doc.text`, `nav.*`,
  `dir.enter`, `mark.*`). `TextStore::from_latin1` in `codeless-text`.
  Option `tabs.width`. The viewer (`view.rs`: `own_tab_width`,
  `set_tab_width`, followed from the configuration) and `render`
  use the document's width, else the option's; the record view too.
* **The glob criterion was wrong as written:** in EditorConfig the
  later section of a file wins, whatever its pattern; `[*]` then
  `[Makefile]` gives the Makefile's value, the other order `*`'s.
  Both orders are tested, and the documentation says it so.
* Rulings of the implementer, kept: a `tab_width` out of range falls
  through to `indent_size`; an `.editorconfig` that does not parse is
  skipped alone and those above it still apply; the lookup uses the
  path as given (`doc.open` has resolved it first); the files are read
  when a document is parsed, and there is no reload of an open
  document to hook (it keeps its width until opened again).
* The repository has an `.editorconfig` with `root = true` and no
  section, so no fixture or snapshot reads one from above it. Tests in
  the temp directory are not protected from a `/tmp/.editorconfig`.
* Found, older, not fixed: an invalid `--set` value (`--set
  tabs.width=17`) is ignored without a message; `config.set` refuses
  it. And the record view's row in a CSV file: story csv-record-row.
* Walked through by the orchestrator in `tmux` (4, 2 from
  `.editorconfig`, 8 by `--set` and by `config.set` in a running
  viewer, a refused 40, a Latin-1 file whose C1 byte is replaced).
  Stress 10 of 10. Mutants on the diff: 32, none missed.

