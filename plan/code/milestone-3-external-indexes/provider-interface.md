# Symbol providers

As an implementer of a later story
I want one interface every symbol source implements, ranked by tier
so that `tags-provider`, `codegraph-provider` and, later, the LSP tier
plug into the same `sym.*` commands without those commands knowing
which source actually answered.

## Refinement

* A `Provider` trait in `codeless-index`: given a query (a name lookup
  for `sym.definition`/`sym.references`/`sym.search`, or a call-graph
  lookup for the next milestone's `sym.callers`/`sym.callees`), a
  provider returns its own candidates or "no answer", tagged with its
  tier. Tier 1 from milestone 2 (the index over the `SymbolSource`:
  scopes, or tree-sitter per language with milestone 5's feature)
  becomes the first implementation, refactored to fit rather than
  kept as a special case. The choice between scopes and tree-sitter
  stays below this interface: one tier-1 provider.
* Tiers rank per `docs/architecture.md` (Code intelligence tiers): 0
  (none) < 1 (the files: scopes, tree-sitter) < 2 (external index) <
  3 (language server,
  milestone 4). A `sym.*` command asks every registered provider and
  merges by rank: a higher tier's candidates for the same name replace
  a lower tier's, since a higher tier is assumed more precise, not
  merely additional.
* Multiple Tier 2 providers can be registered at once (a project can
  have both a `tags` file and `.codegraph/`); they merge as peers by
  union, with duplicates on identical location collapsed.
* Upgrade in place: when a provider that started asynchronously (every
  Tier 2 provider shells out) returns after a lower tier already
  answered, the result upgrades in place rather than the caller
  re-querying — exercised first by the Tier 2 providers in this
  milestone, and reused unchanged by the Tier 3 LSP provider in
  milestone 4.
* This story adds no command itself; it is the seam `sym.*` commands
  already call into, now made an explicit trait with more than one
  implementation.

## Acceptance criteria

- [ ] A test double provider tagged Tier 2, with candidates differing
      from the tree-sitter tier's, causes `sym.definition` to return
      the Tier 2 candidates for the same name.
- [ ] Two Tier 2 test doubles with overlapping candidates (same
      location from both) produce one merged entry, not a duplicate.
- [ ] Registering no Tier 2 or Tier 3 provider leaves
      `sym.definition`/`sym.references`/`sym.search` behaving exactly
      as milestone 2 left them (regression test).
- [ ] A provider answering after the command already replied with a
      lower tier's result triggers a follow-up upgrade, observed as
      an event, with no polling or re-querying by the caller.
- [ ] Property test: for any registered providers and any query, the
      merged result's tier is the highest tier with a non-empty
      answer.

## Execution notes

* **Crates:** codeless-index.
* **Commands:** none (the seam `sym.outline`, `sym.definition`,
  `sym.references`, `sym.search` already call, refactored to use it).
* **Depends on:** none.
* **Model:** opus.
