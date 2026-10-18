# Search history

As a reader
I want my recent project-search queries remembered per project
so that I can repeat a search without retyping it.

## Refinement

* Every `search.tree` call that actually starts a job appends an
  entry to a per-project history list: pattern, scope and its
  scope-specific parameters, `mode`/`case`/`word`/`ignore`, and a
  timestamp.
* Stored in the XDG state directory, keyed by project root (the
  nearest ancestor containing `.git`, else the start directory — the
  same definition the navigation track uses), for example
  `$XDG_STATE_HOME/codeless/<project-hash>/search-history.json`.
* Consecutive identical queries (same pattern and options) collapse to
  one entry with an updated timestamp, mirroring the de-duplication in
  navigation history.
* A capped size, default 200 entries, oldest evicted first; the cap is
  a `config` option, not hard-coded.
* `search.history` returns the stored list, newest first. It starts
  no job.
* `search.recall index=N` starts a new `search.tree` job using history
  entry N's full stored parameters, as if they had been typed again,
  and returns the same job handle `search.tree` would.
* Out of scope: filtering or searching the history list itself.

## Adjusted (2026-10-15, against the code)

* **What exists and is reused.**
  * There is no XDG state directory yet: `codeless_platform::dirs`
    has `runtime_dir` (sockets) and `cache_dir` (the symbol index,
    `$XDG_CACHE_HOME/codeless`, with a macOS and a Windows fallback),
    each with an `_in(var)` twin that reads the environment through a
    closure, so tests point it at a temporary directory. nav 5's
    bookmarks and visited stories need the same state directory;
    whichever lands first adds `dirs::state_dir` and `state_dir_in`
    (`$XDG_STATE_HOME/codeless`, else `~/.local/state/codeless`; on
    macOS `~/Library/Application Support/codeless`; on Windows
    `%LOCALAPPDATA%\codeless\state`; `None` when the environment names
    no place, and then nothing is persisted and nothing fails)
    (question 6).
  * The project root is `commands/fs.rs::project_root` (the nearest
    ancestor with `.git`, else `CODELESS_ROOT`, else the working
    directory), taken from the current document, else the working
    directory, as `sym.rs::default_root` does, canonical. The cache of
    `codeless-index` names its file by an FNV-1a hash of the root's
    bytes (`codeless_index::hash`, private, ten lines, stable across
    builds, which `DefaultHasher` is not): copy it, with its comment.
  * The prompt's history ring (`crates/codeless-tui/src/prompt.rs`,
    tui 4) is the client's, per prompt kind, in memory for the
    session, and holds typed lines. `search.history` is the core's,
    per project, on disk, and holds structured queries. They are
    different things; tui 7's project-search prompt may recall from
    `search.history`, not this story.
  * Options are declared in `crates/codeless-config/src/lib.rs`
    (`options.register(name, default, help)`, as
    `source.long_line_threshold`) and read in a handler through the
    `ConfigLoad` slot (`commands/doc.rs::long_line_threshold`).
* **What changes.**
  * `crates/codeless-search/src/history.rs`: the pure part (an entry,
    `push` with the collapse of a consecutive identical query and the
    cap, newest first) with unit and property tests, and the file
    (`<state>/search-history/<hash>.json`, written whole to a
    temporary name and renamed; an unreadable or malformed file is an
    empty history, not an error). The directory is an argument: the
    crate reads no environment, as `codeless-index` does not.
  * An entry: `pattern`, `mode`, `case`, `word`, `scope`, `path?`
    (relative to the root, so the file moves with the project),
    `types?`, `ignore`, `at` (Unix seconds, `SystemTime`; no crate).
    Two queries are identical when everything but `at` is equal.
  * The `search.tree` handler records a query when it starts a job
    (after its parameters are checked), not when it is refused;
    `search.recall` records as well, which collapses into the entry it
    repeated when that is the newest (question 8). The option is
    `search.history_size`, default 200, at least 1 (question 7).
  * `search.history` returns `{entries: [...]}` newest first, each
    with its `index`. `search.recall index=N` out of range is 1001
    `search.no_history_entry`; it runs `search.tree`'s own start path
    with the stored parameters (the stored relative `path` resolved
    against the current root), so it answers the same handle and makes
    the same document current.
  * The two commands and the recording live in a new
    `crates/codeless-core/src/commands/search_history.rs`; the
    `search.tree` handler gets one call into it.
  * The cross-process criterion runs two `codeless run` processes
    with `XDG_STATE_HOME` set to a temporary directory
    (`crates/codeless/tests/`, as the `sym_index` tests set
    `XDG_CACHE_HOME`), or one process with two `Session`s; both are
    cheap.
* **Files touched:** `crates/codeless-platform/src/dirs.rs` (state
  directory, unless nav 5 landed it first), `crates/codeless-search/src/history.rs`
  (new) and `lib.rs`, `crates/codeless-config/src/lib.rs`
  (`search.history_size`), `crates/codeless-core/src/commands/search_history.rs`
  (new), `commands/mod.rs`, `commands/search_tree.rs` (one call),
  tests under `crates/codeless-core/tests/` and `crates/codeless/tests/`,
  `docs/configuration.md` (the option), the generated reference.
* **Split roles:** none.
* **Points 3 → 4**: the state directory on three platforms, the atomic
  write and the cross-process test are new to the story.
* **Model:** sonnet.

## Acceptance criteria

- [ ] After two `search.tree` calls with different patterns,
      `search.history` returns both, newest first, each with its
      `index` and the parameters as given, `path` relative to the root.
- [ ] Two consecutive identical `search.tree` calls collapse to one
      history entry with the later `at`; the same query with another
      `case` is a second entry.
- [ ] History persists across a fresh session on the same project root
      (a second process with the same `XDG_STATE_HOME` and root sees
      the earlier entries); a different root sees none; with no state
      directory in the environment nothing is written and nothing
      fails.
- [ ] `search.recall index=0` starts a job whose scope and options
      match the most recent history entry exactly, returns a job
      handle, and makes `results:search.tree` current.
- [ ] `search.recall` with an index beyond the list is 1001
      `search.no_history_entry`; a refused `search.tree` (invalid
      pattern, unknown type) records nothing.
- [ ] With `search.history_size` set to 3, a fourth distinct query
      evicts the oldest; the option refuses 0.
- [ ] Property test: for any sequence of queries, the history holds no
      two consecutive identical ones, is at most the cap long, and is
      ordered by `at` descending.

## Execution notes

* **Crates:** codeless-platform (state directory), codeless-search
  (history, its file), codeless-config (the option), codeless-core
  (the commands)
* **Commands:** `search.history`, `search.recall`; `search.tree`
  (records each query)
* **Depends on:** tree-search, scopes
* **Model:** sonnet

## As built

* `codeless_platform::dirs::state_dir` / `state_dir_in` as nav 5's
  spec has them (nav 5 reuses them, adds nothing).
* `codeless_fs::project_key(root)` (16 hex digits of FNV-1a of the
  root's bytes), the one project key nav 5 proposed (question 2); the
  hash is a copy of `codeless_index::hash`, not shared, as the crates
  do not depend on each other.
* `codeless_search::history`: `Entry` (strings for `mode`, `case`,
  `scope`, so the crate does not depend on core's parameter enums),
  `push` (collapse of a repeat of the newest, cap of at least one),
  `file`/`load`/`save` (`<state>/search-history/<key>.json`, written
  beside itself and renamed; unreadable or malformed is empty).
* `search.history_size` in codeless-config (`HistorySize`, refuses 0),
  `ConfigLoad::history_size`.
* Core: `state.rs` holds the `StateDir` slot (inserted in
  `register_all`, set by `Session::set_state_dir`, `None` in
  `Session::new()`, question 1); `commands/search_history.rs` holds the
  two commands, the in-memory lists (a session without a state
  directory keeps its history for the session) and `record`, which
  `search.tree` calls once after its parameters are checked. The
  binary sets the state directory in `term_commands::session()`.
* The project of a history is scopes' rule, one rule for both:
  `search_tree::current_project` is the project root of the current
  document, else of the working directory, and while a `results`
  document is current the project the last search searched
  (`Running.root`). A search is recorded under the project it
  searches (the `base` of `files_of`), so the history read from its
  results is the one it went into.
* `path` is stored relative to that root, absolute when outside it, and
  omitted when it is the root itself (so a recall, which always passes
  the root explicitly, collapses into the entry it repeats).
* `search.recall` dispatches `search.tree` with the stored parameters;
  recording is therefore `search.tree`'s own, and the collapse
  (question 8) falls out of it.
* `search.tree` records its real `scope`, `types` (with
  `scope=types`) and `ignore`; `search.recall` sends them back, and
  sends no `path` for `scope=visited`.
* Tests: `crates/codeless-core/tests/search_history.rs`,
  `crates/codeless/tests/search_history.rs` (processes),
  unit and property tests in `history.rs`, `project_key.rs`, `dirs.rs`.
