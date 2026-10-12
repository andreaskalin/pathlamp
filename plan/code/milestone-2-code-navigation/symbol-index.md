# Project symbol index

As a reader
I want every definition across the whole project findable by name, not
just within the file I have open
so that jumping to `dispatch` works no matter which file it is
actually defined in.

## Refinement

* **Rewritten 2026-10-12 (P50).** The first version indexed with
  tree-sitter and followed the file watcher. Now it indexes with the
  scope tier through a source interface tree-sitter plugs into later
  (milestone 5), and following the watcher is deferred (backlog).
* **Walking.** `codeless_fs::walk(root, options) -> Vec<PathBuf>`
  (or an iterator): the files under `root` that `fs.classify` calls
  text, through the `ignore` crate's walker that `list.rs` already
  uses, honouring `.gitignore`, `.ignore` and hidden files by default
  (`WalkOptions { ignore, hidden }`). Search 2's `tree-search` wants
  the same walk; whichever story lands first adds it and the other
  uses it. Nothing else of search 2 is needed.
* **The crate `codeless-index`** (new; `docs/architecture.md`, crate
  table: model, text, fs, highlight):
  * `SymbolSource`: `fn id(&self) -> String` (for cache keys: the
    source and its version, the rules' hash) and `fn symbols(&self,
    language, text) -> Option<Vec<Symbol-with-ranges>>`, `None` for a
    language it does not cover. `ScopeSource` implements it over a
    `SyntectHighlighter` with rules. Milestone 5 adds the tree-sitter
    source and a chooser; here there is one source.
  * `Index`: by name (exact and prefix lookups, definitions and
    references apart), by file (its mtime, size and symbols), insert
    and remove a file, `lookup(name, match, limit)`.
  * The cache: one JSON file per root under `<cache>/codeless/index/`
    (`serde_json`; bincode is out, P34), named by a hash of the root's
    canonical path, holding the source id and, per file, mtime, size
    and symbols. A file whose mtime and size match is taken from the
    cache without reading it; a cache with another source id is
    ignored wholly. The cache is safe to delete at any time.
    `codeless-platform`'s `dirs` gains the cache directory
    (`$XDG_CACHE_HOME/codeless`, `~/.cache/codeless`; the platform
    equivalents on macOS and Windows), handed to the index by core:
    the index crate reads no environment.
* **`sym.index path? rebuild=false`** is a job (`docs/command-api.md`,
  Jobs): `path` a directory, default the project root of the current
  document (`commands/fs.rs`, `project_root`), else of the working
  directory. The worker walks, and per file with a detected language
  the source covers: reads it (`TextStore::from_bytes`), parses with
  `codeless_source::parse` so guarded lines are skipped as in the
  viewer, extracts, inserts; every 50 files it publishes
  `sym.progressed` (`files`, `symbols` so far); cancellation is
  checked between files. The result: `root`, `files`, `symbols`,
  `cached`. The cache is written when the job finishes, never on
  cancel. The index becomes the session's (one root per session; a
  second `sym.index` of another root replaces it). The worker returns
  the index; the main loop installs it when it collects the job, as
  `source-outline` installs a document's symbols.
* **`sym.search name match=exact|prefix limit=100`**: definitions by
  name from the session's index, plus the symbols of open documents
  (the store of `source-outline`), so a file just opened is found
  before any index exists; `complete` false while a `sym.index` job
  runs or none has run for the root. In `codeless run`, with no job in
  the process, `sym.search` reads the cache of the working directory's
  project root if there is one, so `codeless run sym.index --wait`
  then `codeless run sym.search name=x` works across two processes.
  Nothing matching is `symbols: []`, not an error.
* The cost is recorded in "As built": `sym.index` on this repository
  cold and from the cache, release build. The research measured 20 to
  230 ms per file for the scope extraction, so a cold index of a
  thousand files takes tens of seconds on a worker, which is why the
  cache exists and why the index is never started unasked.
* Out of scope: ranking by proximity (`goto-definition`), following
  the file watcher (backlog), several roots per session, the
  tree-sitter source (milestone 5).

## Acceptance criteria

- [ ] `codeless run sym.index path=<fixture project> --wait` on a
      fixture project of five files in three languages (two of them
      defining `dispatch`, one file ignored by `.gitignore`, one `.txt`)
      returns `files: 4`, the right `symbols` count, `cached: 0`; a
      second run returns `cached: 4`, and a test reading the cache
      file finds four entries with mtime and size.
- [ ] `codeless run sym.search name=dispatch` after that returns both
      definitions with their paths, `complete: true`; `match=prefix
      name=dis` returns them and any other `dis…` definition;
      `name=zzz` returns `symbols: []`.
- [ ] In a headless session, `sym.index` returns a job handle at once;
      `job.status` shows it running; at least one `sym.progressed`
      arrives before `sym.finished`; `job.cancel` stops it and writes
      no cache; `sym.search` while it runs says `complete: false`.
- [ ] After one fixture file is modified (content and mtime), the next
      `sym.index` reads only that file (an instrumented count of files
      extracted is 1), and `sym.search` reflects its new definitions
      while the other files' entries are unchanged.
- [ ] A cache written with another source id (a hand-edited header) is
      ignored and rebuilt; `rebuild=true` ignores a valid cache.
- [ ] With no `sym.index` run and a fixture open in the session,
      `sym.search` finds the open file's definitions and says
      `complete: false`.
- [ ] Property test: for any set of generated source files and any
      sequence of edits (add, remove, modify) between `sym.index`
      runs, the index after each run equals a fresh index built with
      `rebuild=true` of the same tree.

## Execution notes

* **Crates:** codeless-fs (`walk`), codeless-platform (`dirs`, the
  cache directory), codeless-index (new), codeless-core
  (`commands/sym.rs`, the job), the workspace manifest and
  `THIRD-PARTY.md` (no new dependency is expected; `serde_json` and
  `ignore` are in the tree).
* **Commands:** sym.index (new, a job; events `sym.progressed`,
  `sym.finished`), sym.search (new).
* **Depends on:** source-outline.
* **Model:** opus.
