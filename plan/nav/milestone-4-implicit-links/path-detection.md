# Paths in prose

As a reviewer of agent-written code
I want a file name mentioned in prose to become a link automatically
so that I can jump to it the way I would in an agent's own output.

## Refinement

* Candidates are scanned from the document model's `text` and `code`
  spans (inline code), not from the raw source string, so detection
  reuses the parse already done by the markdown or source track
  (`docs/research/code-intelligence.md`, section 6).
* Surrounding punctuation, brackets and backticks are stripped before
  matching: `(docs/architecture.md),` and `` `README.md` `` both
  strip to their bare path.
* A candidate is a path-like token: it contains a `/`, or ends in a
  recognised extension. Whether it also carries a line or column
  suffix is handled in full by the `line-suffixes` story; this story
  only needs to recognise that a suffix *may* follow and pass the
  whole token through.
* A candidate becomes a link, of kind `implicit-path`
  (`docs/architecture.md`'s `Link.kind` already lists this variant),
  only once it resolves with `exists = true` via `fs.resolve` from
  milestone 2 — "only verified implicit links", no guessing.
* Verification can be switched off, via config, for slow filesystems.
  Since the design stance is "only verified" links, turning
  verification off does not relax that rule: it suppresses
  `implicit-path` detection entirely rather than producing unverified
  links.
* Out of scope: `implicit-symbol` links (identifying code symbols in
  prose or comments) — that is a code-intelligence track concern, not
  this one.

## Adjusted 2026-10-14

Against the code as built (orchestrator; the story is of 2026-09-27,
before nav 2, core 2 and code 2 existed):

* **What exists and is reused.** `codeless_model::LinkKind::ImplicitPath`
  is there. A `Link { id, target, title, kind }` has no position: a
  line goes into `target`, in the grammar `fs.resolve` reads
  (line-suffixes). A link sits on a span (`Span::with_link`), and a
  leaf span (`text`, `code`) carries `text` and its `source` range.
  `codeless_fs::resolve` (`crates/codeless-fs/src/lib.rs`) is the
  verification: `exists`, `pos`, the document's directory first and
  then the project root; `commands/fs.rs::resolve_target` supplies the
  fallback root. `doc.links` (`crates/codeless-core/src/commands/doc.rs`:
  `LinksParams`, `LinkEntry`, `collect_blocks`, `markdown_of`) lists
  the parse's links, and link-check built the **resolver** seam
  (`Open::link_resolver`, `commands/nav.rs::resolve_link`). The
  pattern for work off the main thread is the highlighting job:
  `crates/codeless-core/src/highlight.rs` (`Highlights::plan`,
  `Plan::spawn`, `Jobs::when_done`, `first_ask`, `stop`, `close`) with
  its `Arc<Mutex<Symbols>>` store (`symbols.rs`), and
  `Jobs::has_loop` for the calling-thread case (`commands/sym.rs`:
  "only a session with no loop does it here", P50 (3)). Options are
  registered in `codeless_config::Options::builtin` and read through
  `ConfigLoad` (`long_line_threshold` is the model). `codeless-nav`
  depends on model, fs and text and is pure in practice
  (`directory.rs` builds a document from entries already read): the
  scan and the weave go there; nothing in it touches the filesystem.
* **What the story got wrong.** There is no link **provider** seam:
  link-check built only the resolver, so "the handler is not edited"
  cannot hold. This story edits `doc.links` once, as link-check did,
  to add the implicit links to the parse's. "Resolves via
  `fs.resolve`" means the function `codeless_fs::resolve`, not a
  dispatch of the command. "A recognised extension" needs no list:
  verification is the filter, so a token with a `/`, or with a final
  `.` followed by one to eight letters or digits, is a candidate and
  the filesystem decides (`e.g` costs one failed lookup; `Makefile`
  and `Dockerfile` are not candidates: stated ceiling, backlog if
  wanted). Links are not re-detected on every call: the found links
  are kept per document and revision, as symbols are.
* **Where the work goes.** Three places, so that no hard rule breaks:
  1. *Pure, `crates/codeless-nav/src/implicit.rs`*:
     `candidates(&Document) -> Vec<Candidate>` scans the leaf `text`
     and `code` spans of a `markdown` document (paragraphs, headings,
     items, quotes, table cells; never inside a `link` or `image`
     span, never a code block, which has no spans), splits text on
     whitespace, strips leading `([{<"'` and trailing `)]}>"'.,;:!?`
     and gives each candidate its byte range in the document text,
     its path text, and the suffix it carries (line-suffixes fills
     the forms). A `text` span is scanned only where its `text` is
     byte for byte its `source` slice (an escape or entity in the
     run makes the two differ; such a span is skipped whole). A
     `code` span is a candidate when its whole `text` is one; it is
     never cut. `weave(&mut Document, &[Found])` puts a `Link` of
     kind `implicit-path` on a span of its own: a `text` span is cut
     in up to three (`source` and `text` split at the candidate's
     bytes), a `code` span keeps its class `code.inline` and gets the
     link. Ids: `l<N+1>, l<N+2>, …` after the `N` written links, in
     document order among themselves, so a written link keeps its id
     whether detection has run or not (`codeless-model`'s crate doc
     on link numbering gets that clause; `assign_ids` is not run
     again). What a URL is (`codeless_nav::is_external_url`) is not
     a candidate.
  2. *Verification, `crates/codeless-core/src/links.rs`* (new, beside
     `highlight.rs`): a `Links` slot holding, as `Symbols` does, the
     found links of one revision per open document, the job running
     per document, and `first_ask`. `plan(document, root)` makes the
     job: its command, as `job.status` reports it, is
     `doc.implicit_links`, so it finishes with `doc.finished` (as
     `doc.highlight` does), with `path`, `revision` and the number of
     `links` in its result; the worker runs `candidates`, then
     `codeless_fs::resolve` per candidate (`from` the document's
     path, the fallback root as `resolve_target` gives it, read on
     the main thread when the job is planned: a worker reads no
     environment), and hands the found links to the `when_done`
     hook, which stores them. `extract(document)` does the same in
     the calling thread: for `doc.links path=` on a file that is not
     open, and for a session with no loop (`codeless run`), where
     the process would end before a job did. A job runs once per
     document and revision (`first_ask`); `doc.close` stops it and
     forgets the entry, as `cancel_highlighting` does.
  3. *Composition, `commands/doc.rs`*: one function
     `linked(open, links, path: Option<&str>) -> Document`, next to
     `markdown_of`: the document as `markdown_of` gives it, with the
     store's links woven in. `doc.links`, `doc.blocks` without a
     path, and `nav.follow` (`commands/nav.rs::follow`, which finds
     the link by id in `markdown_of`'s document today) read through
     it. `Session::current_document()` returns the woven document
     (owned; `view::follow` clones it anyway), so the viewer lays the
     links out from its next layout; the relayout when the job ends
     is detection-budget's. `doc.parse` and `doc.blocks path=` stay
     the parse, and `codeless render` is unchanged.
* **The result of `doc.links`** gains `complete`: false while the
  document's job runs or has not been collected, as `doc.outline`
  says it for a source document (P50). `doc.links` in a session with
  a loop lists the written links at once and starts the job when
  nothing is stored for the revision and none runs; a script's signal
  is `doc.finished` (`command: doc.implicit_links`, `result.path`),
  as `sym.finished` is for the index. With `path` naming a file that
  is not open, and under `codeless run`, it is complete at once.
  **Contract**: the `doc.links` row of `docs/command-signatures.md`
  gets `complete` in its result, and nav 4 in its owner column. No
  new event, no new command, no change to the document model.
* **Targets and following.** A target is the candidate as written
  with the punctuation stripped, so `nav.follow` resolves it as it
  resolves an explicit one (`resolve_target`), and a `:line[:col]`
  it carries lands as `path:12:5` does in a `results` document.
  `resolve_link` (the resolver `check=true` asks) answers `exists`
  for every `implicit-path` link: it was verified when made, as
  symbols-in-prose says for `implicit-symbol`; a file deleted after
  detection is stale until the next revision, which markdown 5's
  reload brings.
* **The option** is `nav.implicit_links` (boolean, default true),
  registered as the `nav.*` options are: false lists none, weaves
  none and starts no job, `complete` is true; what the store holds is
  kept for when it is true again. It is read when asked, so
  `config.set` applies at once. `docs/configuration.md` gets a
  section after "External links".
* **Tests.** Unit and property tests in `codeless-nav` (the property
  test below is mandatory); command tests in
  `crates/codeless-core/tests/links_implicit.rs` on a throwaway
  project as `tests/links.rs` makes one, in a session without a loop
  and in one given a loop with `set_job_waker` (as
  `tests/source_outline.rs::woken`), waiting with `wait_job`; the
  black-box line through `codeless run` in `crates/codeless/tests`.
  Existing tests that count the links of a fixture
  (`crates/codeless/tests/run.rs`,
  `links_of_a_markdown_file_lists_id_kind_and_target`) may gain
  implicit entries; the written links' ids must not move.
* **Not this story**: the viewer's relayout when the job ends and the
  cache rules (detection-budget); the line forms beyond
  `:line[:col]` (line-suffixes); bare names that `fs.resolve` does not
  find (basename-resolution); `source` documents, comments and
  identifiers (backlog, "Identifiers in code and in comments as
  links"); `render`.

## Acceptance criteria

- [x] On a throwaway project (`.git`, `docs/architecture.md`,
      `notes.md` with a paragraph mentioning `docs/architecture.md`),
      `doc.links path=notes.md` in a session without a loop lists a
      link of kind `implicit-path`, target `docs/architecture.md`,
      whose `source` covers exactly the mention, with an id after the
      written links' ids, and `complete: true`.
- [x] A paragraph mentioning `docs/nonexistent.md` (no such file)
      produces no link for that mention; a URL is never a candidate.
- [x] A mention wrapped in parentheses with a trailing comma,
      `(docs/architecture.md),`, is detected with the punctuation
      stripped from the target and left out of the link's `source`;
      the text before and after it stays in `text` spans of their own.
- [x] A mention inside inline code, `` `docs/architecture.md` ``, is
      detected as the whole code span: the span keeps its class
      `code.inline` and gets the link.
- [x] Property test (`codeless-nav`): for any markdown document and
      any set of found links inside its leaf spans, `weave` keeps the
      text, the block ids, the written links' ids and targets, every
      span's `source` inside its block's, and gives the woven links
      ids after the written ones in document order.
- [x] In a session with a loop (`set_job_waker`): `doc.open notes.md`,
      then `doc.links` lists the written links with `complete: false`
      and `job.list` shows one running `doc.implicit_links` job; after
      `wait_job`, `doc.links` lists the implicit link with
      `complete: true`, `nav.follow link=<its id>` opens
      `docs/architecture.md` with `kind: location`, `nav.back`
      returns, and `doc.links check=true` reports the implicit link
      `broken: false`.
- [x] With `config.set name=nav.implicit_links value=false`,
      `doc.links` on the same document lists no `implicit-path` link,
      says `complete: true`, and starts no job.
- [x] `codeless run doc.links path=notes.md | jq -r '.links[] |
      select(.kind == "implicit-path") | .target'` lists the detected
      targets, matching the milestone demo.

## As built

* **Tests.** Criteria 1, 2, 3, 4 and 7 by
  `crates/codeless-core/tests/links_implicit.rs` and
  `crates/codeless/tests/run.rs::implicit_paths_through_run_list_the_detected_targets`;
  5 and 6 by the same file (a session with `set_job_waker` and a gate,
  `Session::hold_implicit_links`, a hidden hook as
  `hold_highlighting` is); the scan, the weave and the mandatory
  property by `crates/codeless-nav/tests/implicit.rs`. The existing
  tests that had to change: `commands.rs::links_parse_any_file_as_markdown`
  gains `complete: true` (P57); the link count of
  `fixtures/markdown/links.md` is still 14 (the fixture's prose names
  no existing file).
* **`codeless-nav` has `codeless-markdown` as a dev-dependency**, for
  the property test; no dependency of the crate table changes.
* **A token at the edge of its span.** A token that touches the edge of
  its `text` span counts only when the document text beyond the edge
  could end a word (white space, punctuation, an emphasis mark or `|`).
  Without that, `docs/a\_b.md`, which the parser cuts at the escape,
  gave the candidate `docs/a`. A `text` span with a class (inline HTML)
  is not scanned.
* **`path` on `doc.links`** is always read from the disk and its links
  found in the calling thread (`complete: true`), also when the
  document is open and the session has a loop; the job and the store
  serve the current document. A script that asks for an open file by
  path pays one `fs.resolve` per distinct name on the main loop;
  detection-budget bounds that.
* **A session with no loop** finds the current document's links in the
  calling thread at the first `doc.links` and keeps them, so that
  `nav.follow` and `doc.blocks` see them afterwards.
* **Who starts the job.** Only `doc.links` of the current document
  does. The viewer does not call it yet, so a document opened in the
  viewer has no implicit links until a script asks or detection-budget
  starts the job and relayouts.
* **`Session::current_document()`** returns `Cow<Document>`: borrowed
  unless implicit links are stored for the revision, so the callers
  that ask on every frame do not clone.
* **Candidates and duplicates.** A name is resolved once per job however
  often it is written. A `code` span is a candidate only when its text is
  one token, and is not stripped of punctuation. `outside_root` is not
  looked at: a verified name outside the root is a link.
* **Id order.** In document order the implicit ids are not ascending
  where a written link follows a mention (`l2`, `l1`): the ids of
  written links must not move.

## Execution notes

* **Crates:** codeless-nav (`implicit.rs`: scan and weave),
  codeless-core (`links.rs`: the store and the job; `commands/doc.rs`:
  `doc.links`, `linked`; `commands/nav.rs`: follow and the resolver;
  `session.rs`: `current_document`), codeless-config (the option),
  codeless-model (the crate doc on ids), docs.
* **Commands:** doc.links (the implicit links and `complete`),
  doc.blocks (without `path`), nav.follow (follows them).
* **Depends on:** nav/milestone-2 (resolve, link-check).
* **Model:** sonnet.
* **Points:** 5.
