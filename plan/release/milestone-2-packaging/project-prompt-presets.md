# A key that opens the project search with its scope set

As a reader who searches one part of a project often (a gitignored
`untracked/`, only `*.sql`)
I want to bind a key that opens the project prompt with the search's
options already set
so that I type only the pattern, and the common search stays as it is.

## Refinement

* **From Andreas, 2026-11-15** (chat about grep's `--include` and
  `--exclude-dir`). `prompt.open kind=project` takes no options, a key
  binding cannot ask for a pattern, and a `[commands.<name>]` entry runs
  an external program, so today an ignored folder is searched only by
  typing `:search.tree pattern=foo path=untracked ignore=false` in full.
* **Fix.** `prompt.open kind=project` accepts the optional `search.tree`
  options `path`, `ignore`, `scope`, `types` (and `mode`, `case`,
  `word`), keeps them while the prompt is open, and passes them to
  `search.tree` on accept, the line as `pattern`. Without them nothing
  changes. They are refused for any other `kind` (1002, naming them).
  The prompt line shows that a preset is in force (for example
  `project (untracked, ignore off): `) so the reader sees why results
  differ.
* **Docs.** A short recipe in `docs/configuration.md` ("How much a
  project search finds" or the key bindings section):
  `"g u" = "prompt.open kind=project path=untracked ignore=false"` and
  `"g s" = "prompt.open kind=project scope=types types=sql"`; and the
  tip: a `.ignore` file kept out of git with `.git/info/exclude`.
* **Split roles:** none. **Points:** 3. **Model:** sonnet.

## Acceptance criteria

- [ ] `prompt.open kind=project path=untracked ignore=false`, then a
      typed pattern and `prompt.accept`, starts `search.tree` with those
      options (command test on the virtual client); without options, the
      search is as today.
- [ ] Options on another `kind` are refused with 1002.
- [ ] A key bound to it in `[keys.document]` works (one binding test).

## Execution notes

* **Crates:** codeless-tui (`prompt.rs`, `prompt/search.rs`), docs.
* **Contract:** the `prompt.open` row, by the orchestrator.
* **Depends on:** tree-search-file-size and search-reading-place
  (same search command).

## As built

* `prompt.open` takes `path`, `ignore`, `scope`, `types`, `mode`,
  `case`, `word` (`crates/codeless-tui/src/prompt.rs`). They are kept
  in the prompt state while it is open and merged with `pattern` into
  the `search.tree` call on accept (`prompt/search.rs`). A new open
  replaces them, so none outlive their prompt.
* With any other `kind`: error 1002 (`prompt.preset_kind`) naming the
  options given. An unknown `scope`, `mode` or `case` value is -32602 (invalid params) at
  open, so the reader learns at the key, not on accept.
* The line's lead is `project (untracked, ignore off): ` (the values in
  the order path, ignore, scope, types, mode, case, word; `ignore off`
  or `ignore on`; `word`); without presets it stays `*`.
* A relative preset `path` is taken from the project root of the
  current document: on accept the prompt asks the new command `fs.root`
  (`crates/codeless-core/src/commands/fs.rs`, reusing `default_root`
  and `project_root`) and joins it; an absolute path is passed as it
  is. `search.tree` called directly still resolves from the working
  directory. Points grew from 2 to 3 with `fs.root`.
* Tests: `crates/codeless-tui/tests/project_prompt_presets.rs`,
  `crates/codeless-core/tests/fs_root.rs` and
  `crates/codeless/tests/fs_root.rs` (`codeless run fs.root`). Docs:
  section "A key that searches one part of a project" in
  `docs/configuration.md`; `docs/commands.md` regenerated.
