# Show only matching lines

As a reader
I want to see only the lines that match my search
so that I can scan a long file for every occurrence at once, as `&` does in less.

## Refinement

* `search.filter_lines path=... pattern=... mode= case= word=` (same
  option set as `text.search`) produces a derived view: a document of
  kind `results` holding only the matching lines, in source order,
  each linked to its location in the original document.
* `codeless-search` returns the matched-line data (text, `Range`,
  source location) as plain values; the `codeless-core` command
  handler assembles the actual `results` `Document` with its `Block`s
  and `Link`s, since `codeless-search` cannot depend on
  `codeless-model` (crate dependency table).
* The filtered view never writes to the underlying file — a read-only
  derived view, per the project's read-only rule.
* Following a link in the filtered view opens the original document at
  the matched line, through `nav.follow`, and pushes history like any
  other link.
* When `mode`/`case`/`word` are omitted and a search session is
  active on the document, its options are reused; otherwise the
  defaults are `mode=plain`, `case=smart`, `word=false`.
* A pattern matching no line returns an empty `results` document, not
  an error.

## Acceptance criteria

- [x] `search.filter_lines path=fixtures/... pattern=TODO` on a
      fixture with N matching lines returns a `results` document with
      exactly N entries.
- [x] Each entry carries the matching line's text and a link; doc.info
      on the returned document reports `kind: "results"`.
- [x] Following an entry's link (`nav.follow`) opens the original
      document at the correct line and pushes a history entry.
- [x] A pattern matching zero lines returns a `results` document with
      zero entries, not an error.
- [x] `codeless ctl search.filter_lines path=... pattern=...`
      (dispatcher / CLI level) returns the filtered document.

## Execution notes

* **Crates:** codeless-search (matched-line data), codeless-model
  (results document assembly, in codeless-core), codeless-nav (links)
* **Commands:** `search.filter_lines` (new)
* **Depends on:** matcher
* **Model:** sonnet
