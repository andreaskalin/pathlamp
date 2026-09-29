# Progress and upgraded answers

As a reader
I want to see that a language server is still indexing, and to see my
last navigation answer improve once it finishes
so that I understand why an answer changed under me instead of being
confused by it, and I know when to expect a better one.

## Refinement

* `$/progress` notifications (registered via
  `window/workDoneProgress/create`, acknowledged in `lsp-lifecycle`)
  are tracked per server session: begin (with a title, e.g.
  "Indexing"), report (percentage or message updates), and end — the
  mechanism the milestone's demo depends on for showing indexing is
  still happening after the first answer arrives.
* New command `lsp.status`: lists every server session attached to
  the current session's open documents, each with its state
  (`starting`, `indexing`, `ready`, `error`) and, while indexing, the
  latest progress message — the query side of "is it done yet".
* The upgrade mechanism — a Tier 3 answer arriving after a command
  already replied with a lower tier's result — was built generically
  in `provider-interface`
  (`plan/code/milestone-3-external-indexes/provider-interface.md`)
  and exercised by Tier 2 providers in milestone 3; this story is its
  first exercise by an asynchronous, potentially slow Tier 3 provider,
  where any gap under real latency gets found and fixed.
* The upgrade is delivered as an event, following the project's
  `namespace.past_tense` convention (`docs/command-api.md`, Events:
  `nav.moved`, `search.finished`): this story adds `sym.upgraded`,
  carrying the command, its query, and the new result, so a client
  that got a Tier 1 answer can react when a better one arrives.
* Out of scope: rendering a progress bar or status line (the `tui`
  track's concern, consuming `lsp.status` and `sym.upgraded`); this
  story only makes the data and event available.

## Acceptance criteria

- [ ] Against a fixture server sending a `$/progress` begin, two
      report updates, then an end, `codeless ctl lsp.status --wait`
      reflects `indexing` with the latest message mid-sequence, and
      `ready` after the end notification.
- [ ] `sym.definition name=dispatch --wait` against a fixture server
      answering Tier 1 first (tree-sitter already active) and, after a
      simulated indexing delay, sending its own
      `textDocument/definition` response, receives a `sym.upgraded`
      event carrying the improved location.
- [ ] The `sym.upgraded` event's `seq` increases monotonically
      alongside other events in the session, per the existing
      event-sequencing contract.
- [ ] A server that never sends `$/progress` still reaches `ready` in
      `lsp.status` once `initialize` completes, not stuck `starting`.
- [ ] A server that errors during indexing (process exits, or
      `initialize` itself fails) shows `error` in `lsp.status`, and no
      `sym.upgraded` event fires for queries it would have answered.

## Execution notes

* **Crates:** codeless-lsp, codeless-index, codeless-core.
* **Commands:** lsp.status (new); sym.definition, sym.references,
  sym.outline, sym.search (existing, now observed upgrading via the
  new `sym.upgraded` event).
* **Depends on:** lsp-navigation, lsp-symbols, lsp-lifecycle.
* **Model:** sonnet.
