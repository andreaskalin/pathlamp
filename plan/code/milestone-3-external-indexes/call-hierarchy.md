# Callers and callees

As a reader
I want to see who calls a function and what it calls
so that I can judge the blast radius of a change, or understand a
function by seeing where it is actually used from.

## Refinement

* Two new commands in the `sym` namespace: `sym.callers` and
  `sym.callees`, both taking a `name` and returning a `results`
  document, the same shape `find-references` already uses, so the
  reader can open, navigate and mark a call list like any other
  document.
* `codegraph-provider`'s `codegraph callers --json`/`codegraph
  callees --json` output is the precise Tier 2 answer, when a
  `.codegraph/` index is present — this is the primary source for
  these two commands, since neither `tags-provider` nor a plain
  `tags` file carries call-graph edges at all.
* A Tier 1 approximation is still offered when no Tier 2 index is
  present: a reference to `name` (from `tags.scm`'s
  `@reference.call`) whose enclosing definition (from `locals.scm`'s
  scoping) is function `f` counts as "`f` calls `name`" for
  `sym.callers`, and the reverse for `sym.callees`. This is
  approximate — it is exactly as accurate as `find-references`, with
  the same name-matching ceiling — and is clearly a lower-tier answer
  under the provider interface's ranking, upgraded when Tier 2
  responds.
* Out of scope: transitive call hierarchy (callers of callers); both
  commands return one level only, matching what codegraph's own CLI
  subcommands return.

## Acceptance criteria

- [ ] With a `.codegraph/` fixture registering `dispatch`'s callers as
      two functions, `codeless ctl sym.callers name=dispatch --wait`
      returns a `results` document with those two entries.
- [ ] With no Tier 2 index, `sym.callers name=dispatch` on a
      tree-sitter-only fixture returns the functions whose bodies
      reference `dispatch`, derived from `locals.scm` scoping.
- [ ] `sym.callees name=dispatch` on the same fixtures returns the
      functions `dispatch` itself calls, not the functions that call
      it (the two commands are not accidentally symmetric on the same
      data).
- [ ] When both a Tier 1 approximation and a Tier 2 codegraph answer
      exist for the same query, the returned `results` document is the
      Tier 2 one.
- [ ] A name with no known callers or callees returns a `results`
      document with zero entries, not an error.

## Execution notes

* **Crates:** codeless-index, codeless-core.
* **Commands:** sym.callers, sym.callees (new).
* **Depends on:** provider-interface, codegraph-provider.
* **Model:** sonnet.
