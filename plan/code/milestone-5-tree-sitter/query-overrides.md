# Queries of your own

As a reader with a release binary
I want to replace a bundled `tags.scm` from my configuration
directory
so that a query that misses a construct, or one that is broken as
shipped, is mine to fix without a rebuild, as a rule file is.

## Refinement

* `<config>/queries/<language>/tags.scm` replaces the bundled query of
  that language wholly; the path is the one Helix and nvim-treesitter
  users know, so a query written for the same grammar version drops
  in. It is read by `codeless-core`'s configuration loading
  (`config_files.rs`, beside the rule files of `user-rules`) and
  handed to `codeless-index` as text; the registry compiles it at
  start and after `config.reload`.
* A query for a language the feature has no grammar for is ignored
  with a message (file and reason, as configuration errors are
  reported); so is one that does not compile, or that captures a kind
  outside the vocabulary; the bundled query stays in effect.
  codeless never fails to start over a query.
* `sym.rules language?` (`user-rules`) also reports the query in
  effect when the binary has the feature and a grammar for the
  language: `query` (its text) and `query_source` (`builtin` or the
  user file's path). Without the feature the two fields are absent.
  `docs/command-signatures.md` says so.
* `docs/configuration.md` gains a paragraph under the rule files: the
  path, that it needs a binary built with `tree-sitter`, that a
  query is for the grammar version the binary has (`sym.rules` prints
  it in `query_source`'s builtin case as `builtin (tree-sitter-rust
  0.24.2)`), and that the licence of a query a user installs is the
  user's business.
* Out of scope: user grammars (a rebuild, by design), `locals.scm`,
  merging a user query with the bundled one.

## Adjusted (2026-10-28, against the code)

* **What exists and is reused.**
  * The rule files are the pattern, piece by piece.
    `crates/codeless-core/src/config_files.rs::load_rules(dir, issues)`
    scans `<config>/rules/`, takes `<language>.toml` whose name is a
    language id (`is_plain_name`, `resolve_language(name)` equal to
    the name), reports an unknown language or a parse error as a
    `ConfigIssue` (file, line, message), and leaves the shipped file
    in effect on error (`RuleSet::replace` is unchanged on error).
    `ConfigLoad { options, issues, spec, user_file, rules }` carries
    the result; `load(spec)` builds it. The queries join it as
    `ConfigLoad::queries: Vec<UserQuery { language, path, text }>`,
    read by a `load_queries` beside `load_rules` from
    `<config>/queries/<language>/tags.scm`; the text is read in core
    and compiled in the index crate, which is the only crate with
    `cfg(feature = "tree-sitter")`.
  * Putting a set in effect and reloading:
    `crates/codeless-core/src/commands/config.rs::apply_rules`
    (start-up) and `renew_rules` (`config.reload`), which call
    `Highlights::set_rules` and `Indexing::set_rules`. `set_rules`
    compares the files in effect with the new ones; unchanged means
    nothing dropped and no job started; changed means the store and
    the running jobs are dropped and `config.reload` starts the
    highlighting job again for every open `source` document, which
    ends in `sym.upgraded` (user-rules, "As built"). With the chooser
    of tree-sitter-symbols the two become `set_sources(rules,
    queries)`, comparing both lists.
  * `sym.rules` (`commands/sym.rs::rule_file`, the `RuleFile` struct:
    `language`, `source`, `rules`) and its row in
    `docs/command-signatures.md`, which already names `query` and
    `query_source` "with the feature `tree-sitter` and a grammar for
    the language". `docs/configuration.md` has the section "Rule
    files" the new paragraph goes under.
  * Where failures show: `Session::config_issues` (the start-up
    message of `codeless run` and the viewer) and `config.reload`'s
    `failures` (`ReloadResult`). **`config.sources` lists options
    only** (user-rules, "As built"); the criterion that named it is
    corrected below.
* **What the story got wrong or left open.**
  * The index crate compiles: `Sources::with_queries(rules, queries)
    -> (Sources, Vec<QueryIssue>)`, where a `QueryIssue` is the
    language, the path and the reason (no grammar; does not compile,
    with `tree-sitter`'s message; a capture outside the vocabulary,
    naming it). Core turns each into a `ConfigIssue`. Nothing panics
    on a bad query; the bundled query stays.
  * `query_source` is question 3 of the milestone (default: plain
    `builtin` or the path, as `source` is, and a new field `grammar`
    such as `tree-sitter-rust 0.24.2`, added to the row by the
    orchestrator). Without the feature, or for a language without a
    grammar, none of the three fields is present.
  * Query files in a default build are question 4 (default: the
    directory is not read, nothing is reported, the documentation
    says so).
  * The reload criterion is the same path as a rule reload: the
    chooser is rebuilt when a query changed, the jobs restart, the
    outline arrives with `sym.upgraded`. `sym.search` is then
    `complete: false` until `sym.index` runs again, as after a rule
    change (the chooser's id has the query hashes in it).
  * A file for a name that is no language id (`rs/tags.scm`) is an
    unknown language, as `rs.toml` is for rules.
* **Files touched:** `crates/codeless-core/src/config_files.rs`
  (`load_queries`, `ConfigLoad::queries`, `UserQuery`),
  `commands/config.rs` (`apply_rules`/`renew_rules` with queries),
  `commands/sym.rs` (`RuleFile`'s three optional fields),
  `highlight.rs` and `index.rs` (`set_sources`),
  `crates/codeless-index/src/sources.rs` (`with_queries`, `QueryIssue`),
  `tree_sitter/registry.rs` (a user query over the shipped one),
  `crates/codeless-core/tests/query_overrides.rs` (new, feature-gated),
  `crates/codeless/tests/user_rules.rs` (a `codeless run` case),
  `docs/configuration.md` (the paragraph under "Rule files"),
  `docs/command-signatures.md` only by the orchestrator (question 3).
* **Split roles:** none.
* **Points:** 3, unchanged (user-rules was 3 for the same shape).
* **Model:** sonnet.

## Acceptance criteria

- [ ] With `queries/rust/tags.scm` in a temporary configuration
      directory that captures only `function_item` as
      `@definition.function`, `codeless run sym.outline
      path=fixture.rs` (feature on) lists the functions and no struct;
      without the file, all of them.
- [ ] A user query that does not compile, and one capturing
      `@definition.widget`, are each reported with the file's path and
      the reason in the start-up message of a headless session
      (`Session::config_issues`) and in `config.reload`'s `failures`;
      the bundled query stays in effect; the session starts.
- [ ] `codeless run sym.rules language=rust` (feature on) returns
      `query`, `query_source: "builtin"` and the grammar's name and
      version as question 3 decides; with the user file, `query_source`
      is its path; without the feature, or for `julia`, none of the
      fields.
- [ ] In a session, after the user query is written and
      `config.reload` called, the open Rust fixture's outline reflects
      it once its new highlighting job finishes (`sym.upgraded`); a
      reload with the query unchanged starts no job.
- [ ] A query file for `julia` (no grammar) and one at `rs/tags.scm`
      (no language id) are each reported as ignored, with the path and
      the reason, and change nothing; in a build without the feature
      the directory is handled as question 4 decides.

## Execution notes

* **Crates:** codeless-core (`config_files.rs`, `commands/config.rs`,
  `commands/sym.rs`), codeless-index (compiling a given query text;
  reporting errors as values, never panicking).
* **Commands:** sym.rules (gains `query`, `query_source` and, per
  question 3, `grammar` with the feature); config.reload.
* **Depends on:** tree-sitter-symbols.
* **Model:** sonnet.
