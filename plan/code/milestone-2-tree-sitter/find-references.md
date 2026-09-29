# Find references

As a reader
I want every place a name is used, not just where it is defined
so that I can see how a function is actually called before I read its
body.

## Refinement

* New command `sym.references`, in the `sym` namespace, layer 1
  (a pure query: given a `name` and a project root, it does not need
  session state the way `sym.definition`'s ranking does — there is no
  "current file" concept for "everywhere this name is used").
* Matches come from each indexed file's `@reference.*` captures in
  `tags.scm` (`docs/research/code-intelligence.md`, section 2): this
  is name matching on call and use sites, with no scope or type
  checking, so a common name legitimately returns references to
  unrelated definitions that happen to share it — this is the
  documented accuracy ceiling of Tier 1, not a bug to fix here.
* Results are returned as a `results`-kind document
  (`docs/architecture.md`, Document model: "a search result list are
  documents, so history, marks, search and selection work in them
  without special cases"), one entry per reference location, so the
  reader can open, navigate and mark the reference list the same way
  as any other document, and `nav.back` from following one returns to
  the list.
* Each entry in the `results` document carries the reference's
  location and the enclosing line's text (for a caller to show
  context without a second file read).
* Out of scope: distinguishing a read reference from a write
  reference, and cross-language references — both need more than
  `tags.scm` gives at this tier.

## Acceptance criteria

- [ ] `codeless ctl sym.references name=dispatch --wait` on a fixture
      with three call sites of `dispatch` returns a `results` document
      with three entries, each with a correct location and the calling
      line's text.
- [ ] A name used only in its own definition (never called or
      referenced) returns a `results` document with zero entries, not
      an error.
- [ ] The `results` document returned is itself a valid document:
      `doc.info` on it (existing command) reports kind `results`, and
      it can be opened like any other document.
- [ ] References in a file outside the confirmed grammar set (from
      `grammar-set`) are silently absent from the result, not an error
      for the whole query.
- [ ] Two references to the same name on the same line (e.g. `f(g(),
      g())`) are both reported, as distinct entries with distinct
      columns.

## Execution notes

* **Crates:** codeless-index, codeless-core.
* **Commands:** sym.references (new).
* **Depends on:** symbol-index, grammar-set.
* **Model:** sonnet.
