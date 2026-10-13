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

- [x] `codeless run sym.index path=<fixture project> --wait` on a
      fixture project of five files in three languages (two of them
      defining `dispatch`, one file ignored by `.gitignore`, one `.txt`)
      returns `files: 4`, the right `symbols` count, `cached: 0`; a
      second run returns `cached: 4`, and a test reading the cache
      file finds four entries with mtime and size.
- [x] `codeless run sym.search name=dispatch` after that returns both
      definitions with their paths, `complete: true`; `match=prefix
      name=dis` returns them and any other `dis…` definition;
      `name=zzz` returns `symbols: []`.
- [x] In a headless session, `sym.index` returns a job handle at once;
      `job.status` shows it running; at least one `sym.progressed`
      arrives before `sym.finished`; `job.cancel` stops it and writes
      no cache; `sym.search` while it runs says `complete: false`.
- [x] After one fixture file is modified (content and mtime), the next
      `sym.index` reads only that file (an instrumented count of files
      extracted is 1), and `sym.search` reflects its new definitions
      while the other files' entries are unchanged.
- [x] A cache written with another source id (a hand-edited header) is
      ignored and rebuilt; `rebuild=true` ignores a valid cache.
- [x] With no `sym.index` run and a fixture open in the session,
      `sym.search` finds the open file's definitions and says
      `complete: false`.
- [x] Property test: for any set of generated source files and any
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

* Built: `codeless_fs::walk`, `walk_while` and `WalkOptions`
  (`walk.rs`);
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
* **The index**: files by path (`BTreeMap`), and per role and name
  the files that have such a symbol with its places in each file's
  list, so a lookup reads no symbol it does not return.
  `lookup(name, role, match)` is an iterator, by name, path, position;
  the caller takes as many as it wants, so there is no `limit`
  parameter (review, 2026-10-13: the first version collected every
  match and scanned a file once per matching name). The role is a
  parameter, which is how definitions and references are apart;
  `sym.search` asks for definitions, the tests for both.
* **The cache**: `<cache>/codeless/index/<FNV-1a of the canonical root,
  16 hex digits>.json`, compact JSON: `version` (1), `source`, `root`
  (checked on load, against a collision of names), `files` by path
  with `mtime` (nanoseconds since the epoch), `size` and `symbols`
  (a `Symbol` without its path). Written beside itself, under a name
  of the write's own (`<hash>.<pid>.<n>.tmp`, so two jobs of one
  process cannot write through one another), and renamed.
  Missing, damaged, of another version, source or root: no cache, no
  error. A cache that cannot be written is not an error either, and
  nothing says so: the index is in the session all the same.
* **Every walked file that can be read has an entry**, also one with
  no language or one the source does not cover (`notes.txt`, a
  markdown file), with no symbols: that is `files: 4` for the
  fixture, and such a file is not read again until it changes. A file
  that cannot be read, or is gone when its turn comes, has no entry in
  the index or the cache, so the next job tries it; it counts in
  `files`, which is the number walked, and never in `cached`.
  `symbols` counts definitions and references, as the highlighting
  job's does.
* **What an index is valid for** is the source's id and the
  long-line threshold in effect (`source.long_line_threshold`), as
  `<source id>/long-line-<bytes>`: that is the `source` of the cache's
  header and what the session's index is compared by, so a changed
  threshold reads every file again.
* **The walk is read as it goes** (`walk_while`): each directory's
  entries in name order, a file handed to the worker as it is found,
  and the walk ends at the next entry once the job is cancelled, so a
  cancelled index of a home directory does not walk to its end.
  `walk` is the same walk collected and sorted, for search 2.
* **What a job starts from**: the session's own index when it is of
  the same root and valid for the same, else the cache, else nothing. Files that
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
  it. Order: name, path, position. **The project asked about** is
  that of the current document, else of the working directory (the
  root `sym.index` would take without a `path`): the session's index
  is searched only when it is of that root, and `complete` is true
  only then and with no `sym.index` job running. With an index of
  another root the answer is the open documents' definitions and
  `complete: false` (the orchestrator's ruling). The root is found
  once per call: `.git` looked for in the ancestors of the current
  document and one `canonicalize`, inside the 0.3 to 0.4 ms below.
  An empty `name` with `match=prefix` is accepted and means every
  definition.
* **Reading the cache in `sym.search` is for a session with no main
  loop** (a ruling of the implementer, for the hard rule on blocking
  the loop): loading this repository's cache takes about 40 ms, more
  than a frame. `codeless run sym.search` reads it, as the story asks;
  a served session (`Jobs::has_loop`: a waker is set) answers
  `complete: false` until `sym.index` has run in it, whose worker
  reads the cache. `goto-definition` starts that job, as planned.
* Errors of `sym.index`: `path` missing is 1001 `sym.root_not_found`
  (not `sym.not_found`, which `sym.definition` has for a name); `path`
  no directory 1003 `sym.not_a_directory`; `path` that cannot be
  looked up for another reason (no permission on the way, a NUL in
  it) 1003 `sym.unreadable`. `sym.search` has none of its own.
* Test seams on `Session`, hidden from the docs: `set_cache_dir` and
  `set_symbol_source` (a counting, holdable source in
  `tests/sym_support`, which can also run a hook while the first file
  is read). An in-process test must set the cache directory, or it
  writes the user's; and it must have a document of the project
  current, or `sym.search` asks about the working directory's project
  (the helper opens the project's directory).
* **Tests without a red commit**: the writers test of the cache
  (`writers_of_one_process_on_one_root_each_leave_a_whole_cache`)
  failed three times of three against the one temporary name, but by
  a race, so it was committed with its fix. The unreadable-file tests
  were changed after their red commit when the walk became lazy: they
  spoil a file of a directory the walk has already listed, which
  relies on the directory listing giving each entry's type.
* **Limits.** A file edited to the same size within one granule of
  the filesystem's modification times (a second on some) is not seen
  as changed; `rebuild=true` is the remedy. **Names, paths and
  positions read from a cache file are not validated on load**: the
  cache is data the user can write, so `goto-definition` and the
  `results` documents must sanitise names and check positions against
  the file they open. `limit` has no upper bound: a served session
  asked for every definition of this repository (10 289, 2.1 MB of
  JSON) spends tens of milliseconds on the main thread building and
  sending the answer. Files are decoded as UTF-8 (`TextStore::from_bytes`),
  not by their `.editorconfig`: in a Latin-1 file, lines and columns
  are right and byte offsets after a non-ASCII byte are not those of
  the open document. Hidden files are not indexed. A path that is not
  UTF-8 is indexed under its lossy name. An index in memory repeats
  the path in every symbol's location, which is most of what an index
  of 70 000 symbols weighs (not measured apart from the process).
* **Measured** (release, this repository after the review fixes,
  1 004 walked files, 69 835 symbols, 32 cores of which the job uses
  one): `codeless run sym.index rebuild=true --wait` 7.0 to 7.4 s,
  259 MB peak (not traced; the syntax set's compiled regexes are the
  likely part); from the cache 0.08 to 0.09 s, 84 MB; the cache file
  7.8 MB; `codeless run sym.search` 0.04 to 0.05 s whatever is asked,
  nearly all of it loading the cache. In a headless session, per
  `ctl` call over 200 calls, against 0.98 ms for `rpc.ping`:
  `sym.search name=a match=prefix limit=100` 1.41 ms, `name=
  match=prefix` (limit 100) 1.31 ms, `name=dispatch` 1.22 ms, so 0.2
  to 0.4 ms in the command; `name= match=prefix limit=100000` 44.7 ms.
  `ctl sym.index --wait` 7.1 s cold and 0.05 s after.
* **Verified by the orchestrator** (2026-10-13): red check 8 of 8,
  `cargo xtask ci`, `cargo deny check`, stress 10 of 10, a walk
  through with the built binary, and a review by a second agent whose
  six findings are the fixes above. Mutants on the diff: 132, of which
  10 time out (a mutated job leaves tests waiting) and 4 were missed.
  Two got a test (the cache's name for a root, a stamp before 1970).
  The other two, `dirs::cache_dir` giving nothing or an empty path,
  are caught only by the black-box tests of `crates/codeless`, which a
  mutants run of the platform crate alone does not execute.
* **For Andreas**: a served session does not read the cache in
  `sym.search` (40 ms on the main thread); `limit` has no upper bound;
  the three error kinds of `sym.index` were added to
  `docs/command-signatures.md` by the orchestrator.
