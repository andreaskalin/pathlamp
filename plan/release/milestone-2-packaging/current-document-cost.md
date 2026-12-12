# A turn on a document with links costs no copy of it

As a reader of a long markdown file with implicit links
I want each key to answer at once
so that a document with links is as quick to read as one without.

## Refinement

* **Found 2026-12-12** by the measuring for
  [implicit-links-relayout-cost](implicit-links-relayout-cost.md):
  `Session::current_document()` (`crates/codeless-core/src/session.rs`)
  clones the whole document and weaves its implicit links in at every
  call. On a 50 000-line (3.5 MiB) markdown file with one link, each
  call is 18-20 ms in a debug build and 7 ms in release, and each
  turn calls it several times (`help::fit`, `implicit::shown`,
  `reload::refresh`, `reload::unwatched`, `view::reweave` twice). So
  once the links are in, an idle turn or a one-line scroll costs 82-98
  ms debug, 35-65 ms release; without links 0.5 ms and 0.05 ms.
* **The fix:** callers that read only the document's id, path,
  revision or kind get it without a copy (a borrowing accessor on
  `Session`, e.g. `current_plain() -> Option<&Document>`, without the
  links woven in); `view::reweave` asks for the woven document once.
  Keeping the woven document per (path, revision) beside the document
  in `Open` is the other route, if a caller that needs the links is
  still hot. A new public `Session` method is not one of the named
  contracts; the orchestrator accepted it.
* **Points:** 2. **Model:** opus.

## Acceptance criteria

- [ ] A budget test (beside `crates/codeless-tui/tests/implicit_links_budget.rs`):
      after the links of a large document with one implicit link are
      collected, an idle turn and a one-line scroll stay within the
      build's budget (400 ms debug, 50 ms release); red in release
      before the fix.
- [ ] What each turn calls, and the numbers before and after (debug,
      release), in "As built".

## Execution notes

* **Files:** `crates/codeless-core/src/session.rs`;
  `crates/codeless-tui/src/help.rs`, `reload.rs`, `implicit.rs`,
  `view.rs` (`reweave`).
* **Depends on:** implicit-links-first-cost (merged).
