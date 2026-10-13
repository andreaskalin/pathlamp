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

- [x] With `rules/rust.toml` in a temporary configuration directory
      that defines only `entity.name.function` as `function`,
      `codeless run sym.outline path=fixture.rs` lists the fixture's
      functions and no struct, enum or trait; without the file it
      lists them all.
- [x] With `rules/awk.toml` in the configuration directory, an awk
      fixture with three functions, an `if` and a `for` has an outline
      of exactly the three functions; the same file shipped gives the
      same outline with no user file.
- [x] `codeless run sym.rules language=rust` returns `source:
      "builtin"` and the shipped file's text; with the user file
      present, its path and its text; `language=zzz` is error 1001
      `sym.no_rules`; with no `language` in a session, the current
      document's language is used.
- [x] A user file with an unknown kind is reported with its path and
      line (in `config.sources`' failures and the start-up message of
      a headless session), the shipped rules stay in effect, and the
      session starts.
- [x] A file `rules/zzz.toml` (no detected language) is listed in
      `config.sources`' failures as an unknown language, and the session
      starts.
- [x] With a user `rules/rust.toml`, `sym.index` of a fixture project
      gives the symbols that file's rules give; after the file is
      changed and `config.reload`, `sym.search` says `complete: false`
      until `sym.index` has run again, which reports `cached: 0`.
- [x] In a session, after a user file is written and `config.reload`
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

## As built (2026-10-13)

* **One place**: `ConfigLoad::rules` (`config_files.rs`), a
  `codeless_highlight::RuleSet` that `load` builds from the shipped
  files and `<config>/rules/*.toml`, sorted by name. `RuleSet` is pure
  (`rules.rs` in `codeless-highlight`): `shipped()`, `replace(language,
  file, text)` (parses; unchanged on error), `has`, `text`, `origin`,
  `files()` (by language id, which is what identifies the rules) and
  `rules()`. From it come the session's highlighter (`Highlights::set_rules`),
  the index's scope source (`Indexing::set_rules`,
  `ScopeSource::with_rules`, so `codeless-index/src/source.rs` changed,
  which the brief's file list did not name) and `sym.rules`. At
  start-up `Session::with_config` puts it in effect; `config.reload`
  reads the files again and does the same.
* **What a reload does**: `Highlights::set_rules` compares the files
  (language and text, not where they came from) with those in effect.
  Unchanged: nothing is dropped, no job started, only the origin the
  `sym.rules` reports is renewed. Changed: the highlighter is rebuilt
  on next use, the stored symbols and the record of what an outline
  asked for are dropped, the running highlighting jobs are stopped and
  cancelled, and then `config.reload` (`commands/config.rs`,
  `renew_rules`) starts the ordinary highlighting job again, with no
  viewport, for each open `source` document that has symbol rules in
  the new set or lost its job; that start counts as the document's
  ask for its revision (`first_ask`). `sym.upgraded` follows when the
  main loop collects each, so a pane or a script refreshes as it does
  for any job (found in the terminal walkthrough: before this the pane
  kept the old outline until something asked `doc.outline`). With
  colour on a client's `tokens::refresh` finds spans arriving from the
  reload's job and starts none: one job ends `done` after the reload
  (`codeless-tui/tests/user_rules_reload.rs`, colour on and off). The
  index in the session keeps the id of the source that made it;
  `Indexing::index` now compares it to the current source's (with the
  long-line threshold) before answering, so after a reload
  `sym.search` is `complete: false` until `sym.index` has run, whose
  cache is of the old id: `cached: 0`. That check also makes a changed
  `source.long_line_threshold` void the session's index for
  `sym.search`, which only the cache and `sym.index` did before.
* **Which names a file can have**: the language id itself
  (`resolve_language(name)` giving an id equal to `name`), so `rs.toml`
  is "unknown language". A file with another extension than `.toml` is
  not looked at. Failures are `ConfigIssue`s with the file's path, and
  the line for a parse error (the message is the `RuleErrorKind`, now
  `Display`); they are in the start-up message of `codeless run` and
  in `config.reload`'s `failures`. **`config.sources` lists options
  only**, so "`config.sources`' failures" in the criteria is read as
  `config.reload`'s `failures` and `Session::config_issues` (the
  start-up message); the contract for `config.sources` was not
  extended.
* **`sym.rules`**: `language` as `resolve_language` takes it (an alias
  such as `rs` too; the answer's `language` is the id), else the
  current document's language; 1001 `sym.no_rules` with `data.language`
  for a language with no file, also when none is given and no document
  has one.
* **`--raw` does not give the file**: `raw_text` prints a result of
  one field as text, and `sym.rules` has three, so `codeless run
  sym.rules language=rust --raw` prints JSON; the guide uses `| jq -r
  .rules`. Changing `--raw` is outside this story (main.rs); to be
  decided if the story's one-liner is wanted.
* **awk**: `rules/awk.toml` ships. The installed syntax scopes both
  the definition and the call of a function `entity.name.function`, and
  `if(` and `for(` are `keyword.control` here, so the file finds a
  definition by `after = ["function", "func"]`, takes every other as a
  reference, and `ignore.names` guards the keywords older syntaxes
  call functions. Fixture `fixtures/code/functions.awk`.
* **Bundled syntaxes with no rule file yet**: of the languages
  `detect_language` names, those without a shipped file are: ruby,
  json, yaml, markdown, html, css, sql, diff, kotlin, scala, swift,
  php, perl, lua, r, haskell, ocaml, elixir, erlang, clojure, dart,
  zig, fish, batch, xml, scss, sass, less, ini, latex, cmake,
  makefile, dockerfile, lisp, scheme (powershell has no syntax).
  Kotlin or a Lisp is one file in `<config>/rules/` by this story.
* **Tests**: `codeless-highlight/tests/user_rules.rs`, `awk_rules.rs`;
  `codeless-core/tests/user_rules.rs`, `user_rules_stale.rs`;
  `codeless/tests/user_rules.rs`. The black-box file and
  `user_rules_stale.rs` passed when first written, as the
  implementation they test was already in; the red commits are those
  of the library and of core. The command lists in `commands.rs`,
  `discover.rs`, `run.rs` gained `sym.rules`; `rules.rs`'s list of
  shipped files gained `awk`.
* **Limits**: a rule file for a language neither table names needs a
  rebuild (`highlighted-languages`); `rules/` is read at start-up and by
  `config.reload` only, not watched; the job a reload starts has no
  viewport, so a colour client's tokens arrive from the top of the
  document, not from where it is; `sym.search` after a
  reload answers `complete: false` and leaves the old index unused,
  also if the changed file was for a language the project has no file in.
* **Verified by the orchestrator** (2026-10-13): red check 4 of 4,
  `cargo xtask ci`, stress 10 of 10, and a walk through with the
  binary and in `tmux`. The walk found the contents pane stale after
  `config.reload`; the reload now starts the job again for the open
  source documents that had one, and the pane changes by itself.
  Mutants on the diff: 64 then 75. A test was added for a `rules`
  directory that cannot be read; the reload's choice of documents was
  cut to one condition after three mutants survived in it; one is left
  as equivalent (`Indexing::set_rules` building the source again for
  the same rules costs a rebuild and changes nothing).
* **For Andreas**: `config.sources` has no failures, so a broken or
  unknown rule file is reported by `config.reload`'s `failures` and
  the start-up message; `sym.rules --raw` prints JSON (three fields),
  the guide uses `jq -r .rules`.
