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

## Acceptance criteria

- [ ] A fixture `tags` file older than a fixture source file it
      indexes produces a `sym.definition` result with `stale: true`
      for a candidate from that file.
- [ ] The same fixture with the source file's modification time set
      earlier than the `tags` file produces `stale: false`.
- [ ] A `.codegraph/` fixture with a stub `codegraph status --json`
      reporting an index time, compared against a source file modified
      after it, produces `stale: true` on `sym.callers` results drawn
      from that provider.
- [ ] A stale Tier 2 result still ranks above a fresh Tier 1 result
      for the same name, confirmed against `provider-interface`'s
      ranking rule.
- [ ] `sym.references` results mix files with different staleness (one
      index entry stale, one fresh) correctly per entry, not as one
      flag for the whole result set.

## Execution notes

* **Crates:** codeless-index.
* **Commands:** sym.definition, sym.references, sym.callers,
  sym.callees (existing from this track, extended with staleness
  metadata).
* **Depends on:** tags-provider, codegraph-provider, provider-interface.
* **Model:** sonnet.
