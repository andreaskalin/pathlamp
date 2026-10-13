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

## As built (2026-10-13)

* Built: `codeless_fs::walk` and `WalkOptions` (`walk.rs`);
  `dirs::cache_dir` in `codeless-platform`; the crate
  `codeless-index` (`SymbolSource`, `ScopeSource`, `located`, `Index`
  with `Stamp`, `FileEntry` and `Match`, the module `cache`);
  `crates/codeless-core/src/index.rs` (the `Indexing` slot, the
  worker) and `sym.index`, `sym.search` in `commands/sym.rs`. No new
  third-party dependency. `codeless-core` now depends on
  `codeless-platform`, for the cache directory: the crate table allows
  it ("all of the above") and nothing used it before.
  `codeless-index` does not depend on `codeless-fs`, though the table
  allows it: the walk is the worker's, in core.
* **The loop is in core, not in the index crate**: the worker parses
  with `codeless_source::parse`, which `codeless-index` may not depend
  on. The crate holds the index, the cache and the sources; it reads
  no environment and walks nothing.
* **`SymbolSource::symbols(language, text)` returns name ranges**
  (`codeless_highlight::SymbolSpan`, re-exported), and `located`
  makes `Symbol`s of them with the file's `TextStore`. A guarded line
  reaches the source as blanks of the same length, so every offset
  stays where it was; the viewer gives the highlighter an empty line
  there. `ScopeSource` puts each line to the highlighter without its
  ending, as the viewer does, so a CRLF file has the symbols of the
  same file with LF. Its id is `scopes/<crate version>/<FNV-1a of the
  rule files>`; it loads the syntax set when it first reads a text.
* **The index**: files by path (`BTreeMap`), and per role the files
  that have each name, so a lookup scans only the files that have the
  name. `lookup(name, role, match, limit)`: the role is a parameter,
  which is how definitions and references are apart; `sym.search`
  asks for definitions, the tests for both.
* **The cache**: `<cache>/codeless/index/<FNV-1a of the canonical root,
  16 hex digits>.json`, compact JSON: `version` (1), `source`, `root`
  (checked on load, against a collision of names), `files` by path
  with `mtime` (nanoseconds since the epoch), `size` and `symbols`
  (a `Symbol` without its path). Written beside itself and renamed.
  Missing, damaged, of another version, source or root: no cache, no
  error. A cache that cannot be written is not an error either, and
  nothing says so: the index is in the session all the same.
* **Every walked file has an entry**, also one with no language or
  one the source does not cover (`notes.txt`, a markdown file), with
  no symbols: that is `files: 4` for the fixture, and such a file is
  not read again until it changes. `symbols` counts definitions and
  references, as the highlighting job's does.
* **What a job starts from**: the session's own index when it is of
  the same root and source, else the cache, else nothing. Files that
  left the tree leave the index, since each job builds it anew from
  the walk. `sym.progressed` counts cached files too. A second
  `sym.index` cancels the one running. The cache is written by the
  worker after the walk, unless it would be what was just loaded; a
  job cancelled during the last write can still leave a cache, and
  only then.
* **`sym.search`**: an open `source` document answers for itself once
  its highlighting job has extracted its symbols, and the index's
  entries for that path are then left out, so a changed file is found
  once and as the reader sees it; until then the index answers for
  it. Order: name, path, position. `complete` is true when the
  session has an index and no `sym.index` job is running.
* **Reading the cache in `sym.search` is for a session with no main
  loop** (a ruling of the implementer, for the hard rule on blocking
  the loop): loading this repository's cache takes about 40 ms, more
  than a frame. `codeless run sym.search` reads it, as the story asks;
  a served session (`Jobs::has_loop`: a waker is set) answers
  `complete: false` until `sym.index` has run in it, whose worker
  reads the cache. `goto-definition` starts that job, as planned.
* Errors: `path` missing is 1001 `sym.root_not_found` (not
  `sym.not_found`, which `sym.definition` has for a name), no
  directory 1003 `sym.not_a_directory`, unreadable 1003
  `sym.unreadable`.
* Test seams on `Session`, hidden from the docs: `set_cache_dir` and
  `set_symbol_source` (a counting, holdable source in
  `tests/sym_support`). An in-process test must set the cache
  directory, or it writes the user's.
* **Limits.** Files are decoded as UTF-8 (`TextStore::from_bytes`),
  not by their `.editorconfig`: in a Latin-1 file, lines and columns
  are right and byte offsets after a non-ASCII byte are not those of
  the open document. Hidden files are not indexed. A path that is not
  UTF-8 is indexed under its lossy name. An index in memory repeats
  the path in every symbol's location, which is most of what an index
  of 70 000 symbols weighs (not measured apart from the process).
* **Measured** (release, this repository, 1 004 walked files, 544 with
  symbols, 69 514 symbols, 32 cores of which the job uses one):
  `codeless run sym.index rebuild=true --wait` 7.4 to 7.6 s, 255 MB
  peak (the syntax set's compiled regexes, as in the viewer); from the
  cache 0.07 to 0.08 s, 74 MB; the cache file 7.8 MB; `codeless run
  sym.search name=dispatch` 0.04 s, nearly all of it loading the
  cache. In a headless session: `ctl sym.index --wait` 7.1 s cold and
  0.05 s after.
