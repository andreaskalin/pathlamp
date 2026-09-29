# Project symbol index

As a reader
I want every definition across the whole project findable by name, not
just within the file I have open
so that jumping to `dispatch` works no matter which file it is
actually defined in.

## Refinement

* Project-wide index in `codeless-index`: a name → list of
  `{ location, kind, file }` map, built with the same `tags.scm`
  extraction `code-outline` uses per file, across every text file the
  project's ignore rules (`codeless-fs`) allow.
* Building the index is a background job: it returns a job handle at
  once, progresses via job events, and the reader can use Tier 0
  (search, highlighting) while it runs — never a blocking scan.
* The index is kept current by `codeless-fs`'s existing file watcher:
  a changed file re-indexes just that file, not the whole project,
  keeping updates cheap after the first build.
* Cached in the XDG cache directory (`$XDG_CACHE_HOME/codeless/…`, or
  the platform equivalent), keyed by project root, so reopening a
  project reads the cache instead of rebuilding; invalidated per file
  by comparing the file's modification time against its indexed time.
* This story exposes `sym.search`, the fourth `sym`-namespace command
  reserved by the contracts: given a name (exact or prefix), it
  returns matching definitions from the index, unranked by file
  proximity — ranking by current-file context is `goto-definition`'s
  job, since this command does not require an open document.
* Out of scope: incremental re-ranking as the reader moves between
  files (each `sym.definition`/`sym.references` call re-ranks fresh),
  and any persistence guarantee for the cache — safe to delete and
  rebuild at any time.

## Acceptance criteria

- [ ] `codeless ctl sym.search name=dispatch --wait` on a fixture
      project with `dispatch` defined in two files returns both
      locations.
- [ ] Opening a fresh project (no cache) returns a job handle at once
      from the indexing trigger; `job.status` shows it running, and
      `job.wait` returns once it completes.
- [ ] Reopening the same project after the cache was built answers
      `sym.search` correctly without re-running the full scan (an
      instrumented per-file index-call counter shows zero re-indexing
      of unchanged files).
- [ ] Modifying one file, after the watcher's debounce, updates that
      file's entries without touching other, unmodified files' entries.
- [ ] A name that matches nothing returns an empty list, not an error.
- [ ] Property test: for any sequence of file edits (add, remove,
      modify) applied to a fixture project, the index after
      re-settling contains exactly the definitions a full rebuild from
      scratch would produce.

## Execution notes

* **Crates:** codeless-index, codeless-fs, codeless-core.
* **Commands:** sym.search (new).
* **Depends on:** grammar-set, code-outline.
* **Model:** opus.
