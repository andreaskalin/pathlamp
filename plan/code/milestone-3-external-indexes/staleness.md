# Stale indexes

As a reviewer of agent-written code
I want to know when an external index is older than the files it
describes
so that I do not trust a `.codegraph/` answer from before a fast agent
loop's latest edit.

## Refinement

* Each Tier 2 provider (`tags-provider`, `codegraph-provider`) reports
  a timestamp for its index: the `tags` file's own modification time,
  and, for codegraph, a timestamp from `status --json` if exposed,
  else `.codegraph/codegraph.db`'s modification time.
* Staleness is computed per answer, not once per index: a result's
  file modification time is compared against the provider's index
  timestamp, and the result carries a `stale: bool` rather than the
  whole provider being marked stale or fresh as one unit, since a
  large project's index can be current for most files and behind for
  the one the reader just edited.
* Staleness never hides or drops an answer — a stale Tier 2 result
  still outranks a fresh Tier 1 one under the provider interface's
  ranking, it is only flagged, on the `sym.definition`,
  `sym.references`, `sym.callers` and `sym.callees` results this
  milestone's other stories already return.
* No automatic refresh is triggered by staleness: this project reads
  external indexes, it does not regenerate them (the "external indexes
  are read, never required" stance) — telling the reader is the whole
  feature.
* Out of scope: staleness for the Tier 1 tree-sitter index, which is
  this project's own and already kept current by the file watcher
  (`symbol-index`), so there is nothing external to be stale relative
  to.

## Adjusted (2026-10-28, against the code)

* **What exists and is reused.**
  * `Hint` (provider-interface) carries what its index knew; this
    story adds `indexed_at: Option<SystemTime>` to it: the tags
    file's modification time (`TagsFile::open` keeps it,
    tags-provider), and codegraph's per-node `updatedAt`
    (milliseconds since the epoch, on every node `query --json`
    returns; codegraph-provider keeps it). `locate` in core reads the
    file anyway (`read_under`, `fs::metadata` for `Stamp::of`), so
    the comparison with the file's modification time costs nothing
    more: `stale = file mtime > indexed_at`.
  * `Symbol` (`crates/codeless-model/src/lib.rs`) has `extent?` and
    `level`; `stale?` joins them with `skip_serializing_if`
    (question 4 of the milestone: the orchestrator edits the Symbols
    section of `docs/architecture.md` and the rows). The cache's
    `StoredSymbol` does not store it: tier 1 has none.
  * `entries` (`commands/sym.rs`) writes every results line; a stale
    candidate's line ends in ` (stale)`.
  * `checked` already drops a candidate whose line no longer holds
    the name, so a stale entry that is wrong is gone before it is
    flagged; `stale` marks the ones that still match but may have
    moved meaning.
* **What the story got wrong or left open.**
  * "A timestamp from `status --json` if exposed": `status --json`
    has no index time (checked on 0.7.4: `initialized`, `projectPath`,
    counts, `dbSizeBytes`, `backend`, `nodesByKind`, `languages`,
    `pendingChanges`), and its `pendingChanges` said nothing was
    pending while the index was behind the file by 34 lines.
    `updatedAt` per node is the time; the database file's
    modification time is the fallback for a node without it.
  * "Staleness is computed per answer": per candidate, in `locate`,
    which is the one place the file is read; the tests of the fifth
    criterion are what make that true.
  * "A stale tier 2 result still outranks a fresh tier 1 one": the
    merge (provider-interface) does not look at `stale`; the
    criterion is a regression test that it still does not.
  * The scope tier and the tree-sitter source are never stale in
    this sense (the index is rebuilt per file by mtime and size;
    the backlog's "the index follows the file watcher" is the next
    step), as the story says.
* **Files touched:** `crates/codeless-model/src/lib.rs` (`stale?`),
  `crates/codeless-index/src/provider.rs` (`Hint.indexed_at`),
  `tags.rs`, `codegraph.rs` (filling it), `tests/tags.rs`,
  `tests/codegraph.rs`; `crates/codeless-core/src/commands/providers.rs`
  (`locate` compares), `commands/sym.rs` (`entries`: the suffix),
  `tests/sym_stale.rs` (new: fixtures with modification times set by
  `filetime`-free means, `File::set_modified` of std 1.75+);
  `crates/codeless/tests/sym_definition.rs` (a `codeless run` case);
  `docs/configuration.md` (a paragraph under the tags and codegraph
  sections); `docs/architecture.md` and `docs/command-signatures.md`
  only by the orchestrator (question 4).
* **Split roles:** none.
* **Points:** 3, unchanged.
* **Model:** sonnet.

## Adjusted (2026-11-15)

Re-checked against the code, and against codegraph 1.6.2. The
2026-10-28 section holds except:

* **Stale.**
  * "`status --json` has no index time": 1.6.2's has `lastIndexed`
    (`"2026-11-15T08:06:18.012Z"`, UTC), beside `pendingChanges` and
    `index.state`, `index.pendingRefs`, `index.reindexRecommended`.
    So the refinement's first choice is back for a hint with no time
    of its own, which is every `callers` and `callees` entry (they
    carry no `updatedAt`): `codegraph status --json <root>` (the path
    is positional there, there is no `--path`) runs in the same job
    after such an answer, and `lastIndexed` is its hints'
    `indexed_at`. It is read by a small pure function in
    `codegraph.rs`; the workspace has no date crate and gets none.
  * "The database file's modification time is the fallback": dropped.
    The database is in write-ahead mode and codegraph's daemon
    touches the files between scans (today the database file was 86 s
    newer than `lastIndexed`). When `status` gives no time the hint
    has no `indexed_at` and the candidate no `stale` field: unknown is
    not said to be stale.
  * A node's `updatedAt` is when the scan wrote it, not when its file
    changed; used as it is.
  * `locate` is in `commands/providers/mod.rs`.
* **Files touched now:** `crates/codeless-model/src/lib.rs`;
  `crates/codeless-index/src/provider.rs`, `tags.rs`, `codegraph.rs`
  (`indexed_at`; `parse_status` and the date), `tests/tags.rs`,
  `tests/codegraph.rs`; `crates/codeless-core/src/commands/sym.rs`
  (`entries`), `commands/providers/mod.rs` (`locate`),
  `providers/codegraph.rs` (the `status` run), `tests/sym_stale.rs`
  (new); `crates/codeless/tests/sym_definition.rs`;
  `docs/configuration.md`. `docs/architecture.md` and the rows are
  the orchestrator's (question 4).
* **Criteria:** the third is corrected.
* **Split roles:** none. **Points:** 3. **Model:** sonnet.

## Acceptance criteria

- [x] A fixture `tags` file older than a fixture source file it
      indexes produces a `sym.definition` result whose candidate from
      that file has `stale: true`, and whose results line ends in
      ` (stale)`.
- [x] The same fixture with the source file's modification time set
      earlier than the `tags` file produces `stale: false`; a tier 1
      candidate has no `stale` field at all.
- [x] A `.codegraph/` fixture with a stub whose `query --json` nodes
      carry an `updatedAt` earlier than the source file's modification
      time produces `stale: true` on the `sym.definition` candidates
      drawn from that provider; a `sym.callers` entry, which has no
      `updatedAt`, is stale by the stub's `status --json`
      `lastIndexed`, and has no `stale` field when the stub's
      `status` fails.
- [x] A stale tier 2 result still replaces a fresh tier 1 result for
      the same name: the merge ignores `stale` (a regression test on
      provider-interface's rule).
- [x] `sym.references` or `sym.definition` candidates from two files
      of one index, one modified after the index and one before,
      carry `stale` per candidate, not one flag for the result.

## Execution notes

* **Crates:** codeless-model (`stale?`), codeless-index (`Hint`,
  `tags.rs`, `codegraph.rs`), codeless-core (`commands/providers.rs`,
  `commands/sym.rs`).
* **Commands:** sym.definition, sym.references, sym.search,
  sym.callers, sym.callees (existing from this track, extended with
  `stale` on tier 2 candidates).
* **Depends on:** tags-provider, codegraph-provider, provider-interface.
* **Model:** sonnet.
