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

## Acceptance criteria

- [ ] `codeless run doc.links path=notes.md` on a markdown fixture
      with `` `dispatch` `` (a definition in the indexed fixture
      project's cache) lists an `implicit-symbol` link with target
      `sym:dispatch` on that span's range, alongside the fixture's
      explicit and `implicit-path` links, which are reported exactly
      as before.
- [ ] `` `nonesuch` `` in the same fixture gets no link; `` `a b` ``
      (not one identifier) gets none.
- [ ] `nav.follow` on the `dispatch` link with one definition jumps to
      it and returns `kind: "symbol"`; with two definitions, the
      `results` list of `sym.definition` becomes current, as
      `sym.definition name=dispatch` itself does.
- [ ] `doc.links check=true` reports `broken: false` for the symbol
      link; `view.render` with hints shown (`hints.show`) labels it
      like any link.
- [ ] After `sym.index` of a project adds a definition of a name the
      open markdown document mentions in backticks, `doc.links` of the
      document lists the new link once `sym.finished` has been
      published.

## Execution notes

* **Crates:** codeless-core (`commands/sym.rs`: the provider and the
  follow), codeless-tui (reloading links after `sym.finished`).
* **Commands:** doc.links (existing; a provider behind it), nav.follow
  (existing; `kind: symbol`).
* **Depends on:** goto-definition; nav/milestone-4 path-detection
  (the link-provider seam).
* **Model:** sonnet.
