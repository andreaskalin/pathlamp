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

- [x] A budget test (beside `crates/codeless-tui/tests/implicit_links_budget.rs`):
      after the links of a large document with one implicit link are
      collected, an idle turn and a one-line scroll stay within the
      build's budget (100 ms debug, 50 ms release); red in release
      before the fix.
- [x] What each turn calls, and the numbers before and after (debug,
      release), in "As built".

## Execution notes

* **Files:** `crates/codeless-core/src/session.rs`;
  `crates/codeless-tui/src/help.rs`, `reload.rs`, `implicit.rs`,
  `view.rs` (`reweave`).
* **Depends on:** implicit-links-first-cost (merged).

## As built

**What each turn called.** After every command or key the client
catches up (`catch_up` in `crates/codeless-tui/src/front_end.rs`), and
five of its steps asked the session for the current document, only to
read its id, path, revision or kind: `help::fit` (is it the help?),
`view::follow` (what is current, once the location moved),
`implicit::shown` (is it the markdown the area shows?),
`reload::refresh` and `reload::unwatched` (its path). With links found,
each of those calls copied the whole document and wove the links in.
`view::reweave`, run only on the turn that collects a detection job,
asked twice.

**What was changed.** `Session::current_plain()`
(`crates/codeless-core/src/session.rs`) borrows the current document
as `doc.open` holds it, without the links woven in. The five steps
above use it. `reweave` asks for the woven document once, compares it
with what the area shows, and takes it. Everything that needs the
links keeps the woven document: what `view::follow` lays out when the
document or its revision changes, `reweave`, the link count of
`indexing`, and the commands. No command, job or contract changed.

**Numbers**, the slowest and fastest of five turns, after the links are
collected, on the document of `implicit_links_budget.rs` with one
implicit link (`other.md`, which exists) in its first paragraph:

| Document | Turn | Debug before | Debug after | Release before | Release after |
|---|---|---|---|---|---|
| 50 000 lines | idle (`job.list`) | 79-93 ms | 0.47-0.49 ms | 34-43 ms | 0.05 ms |
| 50 000 lines | line scroll | 79-98 ms | 0.69-0.85 ms | 36-47 ms | 0.08-0.15 ms |
| 100 000 lines | idle (`job.list`) | 160-193 ms | 0.46-0.50 ms | 92-99 ms | 0.05 ms |
| 100 000 lines | line scroll | 160-196 ms | 0.72-1.03 ms | 74-77 ms | 0.10-0.19 ms |

**The test.** `crates/codeless-tui/tests/linked_document_budget.rs`
opens the document, turns the loop by `job.list` until the detection
job is collected, checks that `doc.links` gives the one link, and times
five idle turns and five one-line scrolls against the build's budget
(100 ms debug, 50 ms release). On 50 000 lines a release build's turns
were 34-47 ms before the fix, under the bound, so the test's document
has 100 000 lines (about 7 MiB): red in release before the fix (99 ms
and 77 ms). In debug it was 160-196 ms, under the usual 400 ms, so the
orchestrator set this test's debug bound to 100 ms (about 1 ms after
the fix), for `cargo xtask red`, which runs debug builds, to see it
red. Two tests in
`crates/codeless-core/tests/links_implicit.rs` cover
`current_plain`: the document shown without its woven links, and none
when nothing is open.
