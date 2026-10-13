# Rule files of your own

As a reader with a language codeless has no rules for
I want to drop a rule file into my configuration directory, or
replace a shipped one, and see the outline change without rebuilding
so that adding awk, Kotlin or a Lisp is a few lines of data, and a
rule I disagree with is mine to fix.

## Refinement

* `<config>/rules/<language>.toml` (the configuration directory of
  `docs/configuration.md`: `$XDG_CONFIG_HOME/codeless`, or beside the
  file `--config` names) is read by `codeless-core`'s configuration
  loading (`config_files.rs`, which already reads the base file and
  the profiles), and its text is handed to `codeless-highlight`'s rule
  parser: the pure crate still reads no file. A user file **replaces**
  the shipped file of its language wholly; there is no merging, so
  what is in effect is always one file a user can read. A file for a
  language with no shipped rules adds the language.
* The rules reach the highlighter at construction (`with_rules`); the
  session builds the highlighter once (`Highlights` in `highlight.rs`)
  and `config.reload` rebuilds it, then highlights the current
  document again, so the new rules show on the next outline. The index
  (`symbol-index`) keys its cache by a hash of the rules in effect, so
  a changed rule file re-indexes.
* A user file that does not parse is reported as configuration errors
  are (file and line, in the start-up message and `config.sources`),
  and the shipped file, if any, stays in effect; codeless never fails
  to start over a rule file.
* **`sym.rules language?`** (`docs/command-signatures.md`): the
  language (default: the current document's), `source` (`builtin` or
  the user file's path) and `rules`, the file's text. So `codeless run
  sym.rules language=rust --raw > ~/.config/codeless/rules/rust.toml`
  is how a user starts editing. 1001 `sym.no_rules` for a language
  with no file anywhere.
* **The worked example is awk**, which the research found noisy (158
  hits, `if` and `for` among them): the story writes `awk.toml` with
  `ignore.names` for the keywords the syntax mislabels, first as the
  test's user file, then ships it as `rules/awk.toml` since it exists.
  Andreas's other wishes (Kotlin, a Lisp) are a file each, when
  wanted; the story records in "As built" which bundled syntaxes have
  no rule file yet.
* `docs/configuration.md` gains a section on rule files: where, the
  format with one example, that a user file replaces the shipped one,
  and `sym.rules`.
* Out of scope: `.sublime-syntax` files from the configuration
  directory (backlog: syntect's YAML loading brings yaml-rust, P34),
  rules merged from several files, tree-sitter query overrides
  (milestone 5).

## Adjusted 2026-10-13

Against the code after symbol-index and outline-without-colour
(orchestrator; for Andreas with P50):

* **Which languages a user file can name.** A rule file takes effect
  for a language id that `codeless_source::detect_language` gives
  (`highlighted-languages`, "As built": a language neither table names
  needs a rebuild). A file `rules/<name>.toml` whose name is no such
  id is reported as a configuration failure (its path, "unknown
  language") and ignored; `docs/configuration.md` says so and says
  where the ids are listed. Lifting that (languages from the
  configuration) is a story of its own, not this one.
* **The index uses the same rules.** symbol-index's `ScopeSource`
  takes its id from a hash of the rule files, and the session builds
  it in `crates/codeless-core/src/index.rs`. The rules in effect (the
  user's over the shipped) must reach both the highlighter of open
  documents and that source, from one place, so that an outline and
  the index never disagree; `config.reload` renews both. The index a
  session holds is then of another source id and `sym.search` must
  not answer from it as complete (the validity key of symbol-index
  does this once the source id changes; a test shows it).
* **After `config.reload`** the open source documents have no symbols
  for the new rules. Dropping their stored symbols is enough: the next
  `doc.outline` starts the job (outline-without-colour), and a client
  that paints colour starts its own.

## Acceptance criteria

- [ ] With `rules/rust.toml` in a temporary configuration directory
      that defines only `entity.name.function` as `function`,
      `codeless run sym.outline path=fixture.rs` lists the fixture's
      functions and no struct, enum or trait; without the file it
      lists them all.
- [ ] With `rules/awk.toml` in the configuration directory, an awk
      fixture with three functions, an `if` and a `for` has an outline
      of exactly the three functions; the same file shipped gives the
      same outline with no user file.
- [ ] `codeless run sym.rules language=rust` returns `source:
      "builtin"` and the shipped file's text; with the user file
      present, its path and its text; `language=zzz` is error 1001
      `sym.no_rules`; with no `language` in a session, the current
      document's language is used.
- [ ] A user file with an unknown kind is reported with its path and
      line (in `config.sources`' failures and the start-up message of
      a headless session), the shipped rules stay in effect, and the
      session starts.
- [ ] A file `rules/zzz.toml` (no detected language) is listed in
      `config.sources`' failures as an unknown language, and the session
      starts.
- [ ] With a user `rules/rust.toml`, `sym.index` of a fixture project
      gives the symbols that file's rules give; after the file is
      changed and `config.reload`, `sym.search` says `complete: false`
      until `sym.index` has run again, which reports `cached: 0`.
- [ ] In a session, after a user file is written and `config.reload`
      is called, the open Rust fixture's `doc.outline` reflects the
      new rules once its new highlighting job has finished
      (`sym.upgraded` seen).

## Execution notes

* **Crates:** codeless-core (`config_files.rs`, `highlight.rs`,
  `commands/sym.rs`), codeless-highlight (`rules/awk.toml`, parsing a
  user file's text; it adds no I/O).
* **Commands:** sym.rules (new); config.reload (rebuilds the
  highlighter).
* **Depends on:** source-outline.
* **Model:** sonnet.
