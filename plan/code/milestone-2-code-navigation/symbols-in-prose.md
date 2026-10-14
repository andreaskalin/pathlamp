# Symbols in prose

As a reader
I want an identifier written in backticks in markdown to be a working
link when it really is a symbol in the project
so that prose that mentions `dispatch` lets me jump straight to it,
the same way a path already does.

## Refinement

* **Rewritten 2026-10-12 (P50).** The first version also linked
  identifiers in code comments; that needs links on parts of a source
  line's one span and is deferred (backlog, with identifiers in code).
  This story is markdown only.
* **The mechanism is nav 4's.** `path-detection` (nav/milestone-4)
  turns candidate spans of a markdown document into `implicit-path`
  links after verification, through the link-provider seam
  `docs/architecture.md` describes ("Links come from providers"). This
  story registers a second provider behind the same seam: it takes the
  document's inline `code` spans whose text is one identifier (letters,
  digits, `_`, `::`, `.`, no whitespace), looks each up in the
  session's index, the cache or the open documents (`sym.search
  match=exact` on the last path segment), and makes a `Link` of kind
  `implicit-symbol`, target `sym:<name>`, on the span. An identifier
  with no definition stays plain text; nothing is linked
  speculatively. If `path-detection` has not landed when this story is
  dispatched, stop and report: the seam is its to build.
* **Following** an `implicit-symbol` link (`nav.follow link=`) is
  `sym.definition name=<name>` from the link's location: one
  definition is followed, several open the `results` list, and
  `nav.follow` returns `kind: "symbol"` with the location it moved to.
  `doc.links` lists the links with the other kinds; `check=true` never
  marks one broken (it was verified when made).
* `view.follow`, `tab` and the hints (`f`) work on these links as on
  any other: no new key.
* A document is re-examined when its index answer changes: the links
  are made when `doc.links` is asked or the view loads the document,
  from what the index knows then; after `sym.finished` the client
  loads the links again, as it loads the outline after `sym.upgraded`.
* Out of scope: identifiers in code and in comments (backlog), bare
  words without backticks, a name matching only a reference.

## Adjusted 2026-10-14

Against the code as built, after nav 4 (orchestrator):

* **What exists and is reused.** `codeless_model::LinkKind::ImplicitSymbol`
  is there, serialised `implicit-symbol`, and `docs/architecture.md`'s
  `Link.kind` lists it. nav 4 built the whole pipeline for
  `implicit-path`, and this story adds a second kind to it, not a
  second pipeline:
  * *the scan and the weave*, pure, `crates/codeless-nav/src/implicit.rs`:
    `candidates(&Document)` reads the leaf `text` and `code` spans
    (never inside a `link`, never a code block), `Candidate { start,
    end, path }`, `Found { start, end, target, candidates }`, and
    `weave(&mut Document, &[Found])` puts a link on a span of its own
    and numbers the new links after the written ones (`number_spans`
    numbers every empty id of kind `ImplicitPath`: it must number
    `ImplicitSymbol` too, and `link_code` must give a `code` span the
    found's kind);
  * *the job*, `crates/codeless-core/src/links.rs`: one
    `doc.implicit_links` job per document and revision (`Links::plan`,
    `Plan::spawn`, `Jobs::when_done`, `first_ask`, `started`, `job`,
    `close`), its store `Links::of`/`store` keyed by path and revision,
    `verify` on the worker with one verdict per distinct target and
    the bound `LINKS_AT_MOST` (10 000 candidates in document order;
    detection-budget), and `extract` for the calling thread;
  * *the composition*, `commands/doc.rs`: `with_implicit_links`,
    `current_with_implicit_links` (the store, else the job in a
    session with a loop, else `extract` kept in the store),
    `start_detection`, `stored_links`, `woven`, the option
    `nav.implicit_links` (`implicit_links_on`), and
    `Session::current_document()` (`session.rs`), which weaves what
    the store holds;
  * *following*, `commands/nav.rs`: `follow` finds the link by id in
    the woven document, `several` opens the `results` document
    `results:nav.follow:<name>` for an `implicit-path` link with
    several candidates and returns `kind: location` (P57 (2)), and
    `resolve_link` (the resolver `check=true` asks) answers `exists`
    for `Footnote | ImplicitPath` without looking;
  * *the symbols*, `commands/sym.rs`: `named` (name, `from`, canonical
    project root), `symbols_named(context, root, name, role,
    matching, limit)` (the open `source` documents' extracted symbols
    through `Highlights::symbols_where`, and the index when it is of
    the root: `Indexing::index(root, threshold, read_cache)`, where
    `read_cache` is `!Jobs::has_loop()`, so only `codeless run` reads
    the cache in the calling thread), `ensure_index`, `rank`, `checked`
    with `READ_AT_MOST`, `entries`, `flat`, `results_document`, and
    `definition`, which follows one candidate (also while the answer
    is not complete, P56 (3)) and opens the ranked list for several,
    as a jump. `Index::lookup(name, role, Match::Exact)` is a map
    lookup; `Arc<Index>` is what a job hands over, so it can be given
    to one.
* **What the story got wrong.** There is no link-provider seam to
  register behind: path-detection recorded that link-check built the
  resolver only, and put the detection in the one job. "`sym.search
  match=exact`" as the verification would dispatch a command from a
  worker: the job gets the index and the open documents' names
  directly. `nav.follow` does not return `kind: "symbol"`: P57 (2)
  ruled no new kind for the list of several files, and the same holds
  here: `kind: location` whatever was opened. "The cache" is read only
  under `codeless run` (symbol-index, "As built"): a served session
  reads it in the `sym.index` job, never on the main thread. The
  client's reload after `sym.finished` is the viewer's piece of
  detection-budget (being verified on its own branch) and is split off
  to `symbol-links-after-indexing` (below): this story is complete at
  the command level.
* **The identifier.** An inline `code` span whose whole `text` is one
  identifier: segments of letters, digits and `_` that do not start
  with a digit, joined by `::` or `.`; nothing else, no white space.
  `` `dispatch` ``, `` `Point::new` ``, `` `self.dispatch` `` are;
  `` `a b` ``, `` `fn()` ``, `` `Vec<T>` ``, `` `--set` ``, `` `42` ``,
  `` `3.14` `` are not. The name looked up is the last segment
  (`new`, `dispatch`): the tier has no scope resolution, and that is
  what `sym.definition` takes. A span that is also a path candidate
  (`` `run.dispatch` `` has an extension; `` `main.rs` ``) is tried
  as a path first; only one that no file matches is tried as a
  symbol. A `text` span is never scanned for identifiers (bare words
  are out of scope, as the story says).
* **Where the work goes**, so that no hard rule breaks:
  1. *Pure, `crates/codeless-nav/src/implicit.rs`*:
     `identifiers(&Document) -> Vec<Identifier { start, end, name }>`
     over the inline `code` spans a `markdown` document has, as
     `candidates` walks them (never inside a `link`), `name` the last
     segment; `Found` gains `kind: LinkKind` (`ImplicitPath` or
     `ImplicitSymbol`; `Candidate::found` gives the path kind);
     `weave` puts a link of the found's kind, and numbers both kinds
     after the written links, in document order among themselves. The
     target of a symbol link is `sym:` and the span's text as written
     (`sym:Point::new`), so `doc.links | jq .target` reads as the
     prose does; an identifier has no control, white-space or bidi
     character by its grammar, so the target needs no encoding. The
     crate doc of `codeless-model` on link numbering says "the links
     that detection adds (`implicit-path`, `implicit-symbol`)".
  2. *Verification, `crates/codeless-core/src/links.rs`*, in the same
     job: `Links::plan` and `extract` take, besides the root, what the
     session knows now, `Known { index: Option<Arc<Index>>, open:
     HashSet<String> }`: the session's index when it is of the
     document's canonical project root (`Indexing::index`, with
     `read_cache = !has_loop`, as `symbols_named` asks it, so
     `codeless run` reads the cache and a served session its installed
     index only), and the definition names of the open `source`
     documents whose symbols are extracted (one pass over
     `Highlights`' store on the main thread when the job is planned:
     a set of names, thousands at most; a worker reads no session
     state). A `pub(super) fn known(context, root) -> Known` in
     `commands/sym.rs` builds it, next to `symbols_named`. The worker,
     after the path pass: for each identifier whose span is not a
     found path, within the same `LINKS_AT_MOST`, `Found` of kind
     `ImplicitSymbol` when `index.lookup(name, Definition, Exact)` has
     an entry or `open` has the name; any kind of definition counts.
     Nothing is linked that nothing defines.
     **The index may not be there yet.** A store entry records what it
     was verified with: the identity of the index (`Arc::ptr_eq`), or
     none. `current_with_implicit_links` (`commands/doc.rs`), finding
     an entry for the revision whose index is not the session's index
     of the root now (none then, one now; or another after `sym.index
     rebuild=true`), starts the job once more for the revision
     (`first_ask` keyed by revision and index identity, so once per
     index; the running-job test as today) and answers the links
     stored, `complete: false`, exactly as the first ask does; the
     job is given the paths found before and verifies the identifiers
     only, touching no file; when collected, `doc.finished`
     (`command: doc.implicit_links`, the same `path`, `revision`,
     `links`) is published, as every time, and the store holds both
     kinds. So `doc.links` after `sym.finished` is the signal and the
     ask, as the story said, and `complete` keeps the meaning P57 (1)
     gave it: false while a job of the document runs or has not been
     collected. A session with no loop verifies in the calling thread
     with the cache. The names of a `source` document opened after the
     job ran are not looked at until the index changes or the revision
     does: a stated limit. `doc.links` starts no `sym.index`: the
     index is never started unasked (the milestone's design note); in
     a served session the symbol links come after `sym.index`, `g d`
     or `g r`, and under `codeless run` from the cache an earlier
     `sym.index --wait` left.
  3. *Following, `commands/nav.rs::follow`*, before `several`: an
     `implicit-symbol` link is `sym.definition` with `name` the last
     segment of the target's text after `sym:` and `path` the current
     document, so the ranking is from the markdown file's directory.
     `definition` is cut into `named` and a `pub(super)
     definition_of(context, Named) -> DefinitionResult` that `follow`
     calls. One candidate: the jump as `sym.definition` makes it,
     `kind: location` with the definition's location; several: the
     `results` document `results:sym.definition:<name>` current, a
     jump, `kind: location` with the list's first line, as `several`
     does for files; `nav.back` returns from either. A definition
     that is gone since the link was made is `sym.definition`'s 1001
     `sym.not_found`, returned as `nav.no_target` is for a deleted
     file. When the link came from an open document and the project
     is not indexed, `sym.definition` starts `sym.index` as the key
     does: the reader asked for a symbol. `resolve_link` answers
     `exists` for `ImplicitSymbol` as for `ImplicitPath`.
  4. *The option* `nav.implicit_links` off suppresses both kinds: no
     second option (Andreas may want `nav.implicit_symbols`; not
     proposed). *Hyperlink cells* (`codeless-tui/src/view.rs`): the
     filter that gives a markdown link its candidate URI names the
     kinds; `implicit-symbol` is not among them, and a `sym:` target
     names no file: nothing to do, say so in "As built".
* **Docs.** `docs/configuration.md` gets "Symbols in prose" after
  "Paths in prose" (what is linked, what is looked up, when the links
  come in a viewer and under `codeless run`, that `sym.index --wait`
  first is what a script wants); the descriptions of `doc.links` and
  `nav.follow` say the kind; the reference is generated.
  **Contract**: none. `docs/command-signatures.md`'s `doc.links` and
  `nav.follow` rows hold as they are, `complete` keeps its meaning,
  no new `kind` value, no new event, no new option, no change to the
  document model (`implicit-symbol` is listed) or to the crate table
  (`codeless-nav` stays off `codeless-index`: the lookup is in core).
* **Tests.** The scan, the grammar and the weave of both kinds in
  `crates/codeless-nav/tests/implicit.rs` (the properties below are
  mandatory); command tests in `crates/codeless-core/tests/links_symbols.rs`
  on the project of `tests/sym_support/mod.rs::project` (`dispatch`
  defined in `src/main.rs` and `tools/run.py`, `display` in
  `src/main.rs` alone, `build/gen.rs` ignored) with a `notes.md` at
  its root, in a session without a loop and in one given a loop with
  `set_job_waker`, waiting with `wait_job`; the black-box line in
  `crates/codeless/tests/run.rs` with a cache made as
  `crates/codeless/tests/sym_definition.rs` makes one (`codeless run
  sym.index --wait` in a sandbox). The existing counts of
  `links_implicit.rs` and `links_basename.rs` must not move, nor any
  written link's id.
* **Split roles**: no. Nothing in the main loop, in sanitising or in
  layout's source mapping; the viewer's piece is the next story.
* **Points**: 3, as estimated, with the viewer's reload split off at
  2 (`symbol-links-after-indexing`): the milestone's total 47 → 49.

## Acceptance criteria

- [x] On the fixture project, indexed (`sym.index` waited), with
      `notes.md` at its root holding `` `dispatch` ``, `` `display` ``,
      `` `nonesuch` ``, `` `a b` ``, `` `fn()` ``, `` `42` ``,
      `` `src/main.rs` `` and a written link: `doc.links path=notes.md`
      in a session without a loop lists `implicit-symbol` links with
      targets `sym:dispatch` and `sym:display`, each `source` exactly
      its code span, with ids after the written link's and the
      `implicit-path` link's (`src/main.rs`, reported as before), and
      `complete: true`; `nonesuch`, `a b`, `fn()` and `42` get no
      link; the written link keeps its id and target.
- [x] `` `Point::dispatch` `` gives the target `sym:Point::dispatch`
      and `` `run.dispatch` `` (an extension, no such file) the target
      `sym:run.dispatch`; `` `run.py` `` (the file exists under
      `tools/`) is an `implicit-path` link and no symbol link.
- [x] Property test (`codeless-nav`): for any identifier of the
      grammar in backticks between any prose, `identifiers` gives one
      candidate whose range is the code span and whose name is the
      last segment; for any code-span text holding white space or a
      character outside the grammar, or starting a segment with a
      digit, none. The weave property of path-detection holds with
      found links of both kinds mixed: text, block ids, written ids
      and targets kept, the woven ids after the written ones in
      document order.
- [x] In a session, `notes.md` open and indexed: `nav.follow` on the
      `display` link returns `kind: location` at `display`'s
      definition in `src/main.rs`, `doc.info` says `source`, `nav.back`
      is back in `notes.md`; `nav.follow` on the `dispatch` link makes
      `results:sym.definition:dispatch` current (`doc.info`: kind
      `results`) with two lines, `src/main.rs` before `tools/run.py`,
      and returns `kind: location` at its first line; `nav.follow` on
      the second line opens `tools/run.py` at the definition; `nav.back`
      twice is back in `notes.md`. `nav.follow` on the
      `Point::dispatch` link lists the same two.
- [x] `doc.links check=true` reports `broken: false` for every
      `implicit-symbol` link. With `config.set name=nav.implicit_links
      value=false`, none is listed and none is followed (`nav.no_link`).
- [x] In a session with a loop (`set_job_waker`), not indexed:
      `doc.open notes.md`, `doc.links`, `wait_job`: no `implicit-symbol`
      link, `complete: true`, the path link there; `sym.index` waited;
      `doc.links` answers the same links with `complete: false` and
      `job.list` shows a second `doc.implicit_links` job for
      `notes.md`; after `wait_job`, `doc.links` lists `sym:dispatch`
      and `sym:display`, `complete: true`, and a further `doc.links`
      starts no job. After `sym.index rebuild=true` waited, `doc.links`
      starts one job more, once.
- [x] With `src/main.rs` open and its symbols extracted
      (`sym.outline` complete), not indexed: `doc.open notes.md` then
      `doc.links` after `wait_job` lists `sym:dispatch` and
      `sym:display` from the open document; `nav.follow` on `dispatch`
      follows `src/main.rs`'s definition (one candidate the session
      knows, P56 (3)) and `job.list` then shows a `sym.index` job.
- [x] `codeless run doc.links path=notes.md | jq -r '.links[] |
      select(.kind == "implicit-symbol") | .target'` in the fixture
      with a cache left by `codeless run sym.index --wait` prints
      `sym:dispatch` and `sym:display`; without a cache it prints
      nothing and `complete` is true.

## Execution notes

* **Crates:** codeless-nav (`implicit.rs`: `identifiers`, `Found.kind`,
  the weave of both kinds), codeless-core (`links.rs`: `Known`, the
  symbol pass, the entry's index identity and the second job;
  `commands/doc.rs`: the ask again; `commands/sym.rs`: `known`,
  `definition_of`; `commands/nav.rs`: the follow and the resolver),
  codeless-model (the crate doc on ids), docs.
* **Commands:** doc.links (the `implicit-symbol` links), doc.blocks
  (without `path`, woven), nav.follow (follows them; `kind: location`).
* **Depends on:** goto-definition; nav/milestone-4 path-detection,
  line-suffixes and basename-resolution (on `main`). Not on
  detection-budget.
* **Model:** sonnet.

## As built

* All seven criteria are proven. Pure part: `identifiers`,
  `Identifier::found`, `Found.kind` and the weave of both kinds in
  `codeless-nav` (`tests/implicit.rs`, with the two mandatory
  properties: the grammar, and the weave with both kinds mixed).
  Commands: `crates/codeless-core/tests/links_symbols.rs`; the
  black-box line is in `crates/codeless/tests/sym_definition.rs`, not
  `run.rs`, because the sandbox that makes a cache is there.
* `links.rs`: `Known { index, open }`; the store entry records the
  index (`Arc`) its symbols were checked against; `first_ask` is keyed
  by revision and a `Weak` of the index, so once per index; a job given
  the paths found before (`paths`) looks at the identifiers only.
  `sym::known` builds it (tolerating a registry without the symbol
  commands, as the `doc` unit tests have); `sym::definition_of_name`
  is `definition` for a name from the current document, and
  `nav.follow` calls it before the file-following code.
* Ids follow document order among both kinds, so in the first
  criterion's fixture the `src/main.rs` link has an id after the
  symbol links if it is written after them; the test writes it first.
* Hyperlink cells (`codeless-tui`): nothing to do, as the story says.
* Not done here: the `LINKS_AT_MOST` bound on the symbol pass; it
  belongs to `detection-budget` and is applied when that branch is
  rebased (the pass in `links.rs::verify` is one loop over
  `identifiers`).

