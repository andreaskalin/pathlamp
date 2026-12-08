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

## Adjusted (2026-10-28, against the code)

* **What exists and is reused.**
  * `sym.references` (`crates/codeless-core/src/commands/sym.rs::references`)
    is the shape of both commands: `named` (the name, the file, the
    root), `symbols_named` with `SymbolRole::Reference`, `rank`,
    `checked`, `entries`, `results_document("results:sym.references:<name>")`,
    `jump_derived` when a document is open, a notice line when there
    is nothing, `complete`. `sym.callers` is `sym.references` with
    one more step; `sym.callees` is a lookup of the definitions of
    the name and the references inside their extents.
  * Extents: `Symbol.extent` is set by the tree-sitter source (code
    5) and absent at the scope tier; `Index::files()` gives every
    file's symbols in source order, so "the innermost definition
    whose extent contains this offset" is a scan of one file's
    definitions. The open documents' symbols come from
    `Highlights::symbols_where`.
  * The provider trait's `Callers(name)` and `Callees(name)` queries
    and `merge` (provider-interface); the `Later` path (later-answers)
    for codegraph; the kind table and the argv builder in
    `codegraph.rs` (codegraph-provider), to which this story adds the
    `callers`/`callees` subcommands' parsing **if question 1 gives
    them** (the installed codegraph has none).
  * The keys: none in this milestone (`g d` and `g r` are code 2's;
    a key for callers is a keys-track question later). The commands
    are reachable from `codeless run`, `codeless ctl` and the prompt.
* **What the story got wrong or left open.**
  * "Derived from `locals.scm` scoping": there is no `locals.scm`
    (out of scope in code 5). The tier 1 approximation is: for
    `sym.callers name=f`, every reference symbol named `f` (role
    `reference`, as `sym.references` finds them) whose file has a
    definition with an extent containing the reference's offset; the
    innermost such definition is the caller, one entry per call site
    (`path:line: text` of the call, as `sym.references` lists it,
    with the caller's name in front: `path:line: in bump: f(x)`).
    For a file read by the scope tier there are no extents and so
    no callers from it, and `complete` says what it says for
    references.
  * `sym.callees name=f` at tier 1: the definitions of `f` (as
    `sym.definition` finds them), and for each with an extent the
    reference symbols inside it, one entry per call site (question
    10); a definition without an extent contributes nothing. From
    codegraph: one entry per callee node, located.
  * "Callers and callees are stored by codegraph-provider for this
    story to expose": nothing is stored; the provider answers the
    `Callers`/`Callees` queries when it can.
  * The tier 1 part needs the index to be there, as references do:
    the first call starts `sym.index` (`ensure_index`) and answers
    `complete: false` from the open documents.
  * The result's fields (`name`, `complete`, `source`, `document`, and
    `job`/`state` when a tier 2 job runs) are the orchestrator's row
    edit; the story writes the `CommandSpec` descriptions as
    `sym.references`' is written.
* **Files touched:** `crates/codeless-index/src/calls.rs` (new: the
  pure part: enclosing definition by extent, callers and callees
  over an `Index` and the open documents' symbols given as slices),
  `tests/calls.rs` (new); `crates/codeless-core/src/commands/sym.rs`
  (the two commands), `commands/providers.rs` (the two queries),
  `tests/sym_calls.rs` (new: a Python fixture with two classes and a
  module function calling a method, feature `tree-sitter` on; a
  codegraph stub for the tier 2 case); `crates/codeless/tests/sym_calls.rs`
  (new: `codeless run` and `codeless ctl --wait`); `docs/configuration.md`
  (a section "Callers and callees"); the command reference
  (generated).
* **Split roles:** none.
* **Points 3 → 4**: the tier 1 approximation from extents is a pure
  module with its own tests, not a by-product of the providers.
* **Model:** sonnet.

## Adjusted (2026-11-15)

Re-checked against the code after code 5, and against codegraph
1.6.2. The 2026-10-28 section holds except:

* **Stale.**
  * Every "if question 1 gives the subcommand" is settled: it does.
    `codegraph callers <symbol> --json --path <root> --limit 200`
    (and `callees`; the default limit is 20). The shape is in the
    milestone's notes (2026-10-31); seen today as well: the top
    level has `callers`, the union over all definitions of the
    name, cut at the limit, with `total` and `truncated`. A caller
    has `name`, `kind`, `filePath`, `startLine` and no `updatedAt`.
    `startLine` is the line of `fn`, not of an attribute above it,
    so `locate` finds the name there. An edge's `line` is where the
    call's expression starts, which need not hold the name
    (`session` on one line, `.dispatch(` on the next): entries are
    the caller's definition, as question 10 decided. A symbol not
    found prints text and exits 0.
  * This story owns that parsing: `parse_calls` and the argv in
    `crates/codeless-index/src/codegraph.rs`, and the provider's
    answers to `Callers` and `Callees`
    (`commands/providers/codegraph.rs`). codegraph-provider leaves
    them `None`.
  * A cut-off answer says so: the last line of the results document
    counts the rest from `total`, as `not listed: N more` does.
  * Extents are there: the tree-sitter source sets `Symbol.extent`,
    and its `@reference.call` is a `reference` of kind `function`.
    The feature is on by default in the binary (P81) and off in
    `codeless-core` alone, so the Python case is under
    `#[cfg(feature = "tree-sitter")]`, as in
    `crates/codeless-core/tests/sym_outline.rs`, and the scope tier's
    case uses a `.jl` fixture in every build (Julia has no grammar),
    not "feature off".
  * The caller's name in a line (`in bump:`) goes through `flat`.
* **Files touched now:** `crates/codeless-index/src/lib.rs`,
  `calls.rs` (new), `codegraph.rs`, `tests/calls.rs` (new),
  `tests/codegraph.rs`; `crates/codeless-core/src/commands/sym.rs`,
  `commands/providers/mod.rs`, `providers/codegraph.rs`,
  `tests/sym_calls.rs` (new); `crates/codeless/tests/sym_calls.rs`
  (new); `docs/configuration.md`. The rows are the orchestrator's.
* **Criteria:** the first two are corrected.
* **Split roles:** none.
* **Points 4 → 5:** the codegraph parsing is here. **Model:** sonnet.

## Acceptance criteria

- [x] With a `.codegraph/` fixture and a stub whose `callers --json`
      names two functions, `codeless ctl sym.callers name=dispatch
      --wait` prints a result whose `results` document has those two
      entries, located, `source: "codegraph"`; a stub answer with
      `truncated` and a `total` of five adds the line `not listed: 3
      more`; the stub's "not found" text is no answer.
- [x] With no tier 2 index and the feature `tree-sitter`,
      `sym.callers name=bump` on a Python fixture (a method `bump`
      called from a module function and from another method) returns
      the two call sites, each naming its enclosing definition, from
      extents; a `.jl` fixture of the same shape, read by the scope
      tier in every build, returns zero entries and `source` says so.
- [x] `sym.callees name=run` on the same fixture returns the call
      sites inside `run`'s extent, not the functions that call `run`
      (the two commands are not symmetric on the same data).
- [x] When both a tier 1 approximation and a codegraph answer exist
      for the same query, the `results` document is the codegraph one
      (the milestone's merge rule), and a codegraph answer with no
      entries leaves the tier 1 list.
- [x] A name with no known callers or callees returns a `results`
      document with one notice line and no link, as `sym.references`
      does, not an error; a name that is no identifier is 1002
      `sym.no_identifier` only when read from a position, as the
      other commands have it.

## Execution notes

* **Crates:** codeless-index (`calls.rs`), codeless-core
  (`commands/sym.rs`, `commands/providers.rs`).
* **Commands:** sym.callers, sym.callees (new).
* **Depends on:** provider-interface, later-answers,
  codegraph-provider; code/milestone-5 for the extents.
* **Model:** sonnet.

## As built (2026-12-07)

* `crates/codeless-index/src/calls.rs` (pure: callers and callees
  from extents), `codegraph.rs`'s `Direction`, `calls_args`,
  `parse_calls`; `commands/sym/calls.rs` holds both commands; the
  codegraph provider answers `Callers` and `Callees` as later jobs.
* `Provider::later_counted` (defaulted) in `provider.rs` carries the
  "not listed: N more" count; `later` is unchanged. staleness builds
  on it.
* `start_later` and `upgraded` take the query, so `sym.upgraded` names
  `sym.callers` or `sym.callees`. Helpers were extracted from
  `symbols_named`.
* A call is a reference of kind `function`; its caller is the
  innermost function or method with an extent.
* codegraph's output shape is checked against a stub only.
* Verified by the orchestrator: ci, clippy (both feature sets), deny,
  red 4 of 4, stress 10 of 10; after merging changed-files' `main`,
  the docs check and the command and git tests again.
