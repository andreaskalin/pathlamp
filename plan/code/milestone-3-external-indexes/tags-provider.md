# Reading tags files

As a reader
I want codeless to use a `tags` file my project already has
so that projects that already keep ctags around get sharper
definitions for free, with no new tool required.

## Refinement

* A Tier 2 `Provider` in `codeless-index` that reads an existing
  extended-format `tags` file (tab-separated, sorted,
  binary-searchable) at the project root. No established Rust reader
  crate exists for this format
  (`docs/research/code-intelligence.md`, section 3); this story writes
  one — binary search over the sorted file, not a full scan.
* Detecting Universal Ctags is done by feature-probing (running
  `--fields` and `--output-format=json` on a throwaway fixture and
  checking the result), never by matching the program name — the
  `ctags` on Andreas's own machine is GNU Emacs's `etags-ctags`, which
  rejects both flags (`docs/research/code-intelligence.md`, section
  3).
* Optional generation: with no `tags` file present and Universal Ctags
  detected, the provider can generate one on request, by shelling out
  — never linking, per the track's GPL stance — cached the way the
  tree-sitter index is (XDG cache directory). Generation only runs
  when explicitly asked for (a config option), never automatically.
* A `tags` file only carries definitions, no references; this
  provider answers `sym.definition`/`sym.outline`/`sym.search` and
  contributes nothing to `sym.references`.
* Out of scope: Emacs `TAGS` format and u-ctags JSON lines output —
  only the tab-separated extended format is read.

## Adjusted (2026-10-28, against the code)

* **What exists and is reused.**
  * The `Provider` trait, `Hint` and the per-root `Providers` slot of
    provider-interface; `locate` and `checked` in core read the file
    of every candidate under the root (`read_under`,
    `crates/codeless-core/src/commands/sym.rs`), so a tag whose
    address is a pattern costs no read of its own: the pattern is
    matched against the file's lines while locating.
  * `codeless-index` already does file I/O (`cache.rs`) and is not one
    of the pure crates (`CLAUDE.md`), so the reader lives there
    (`src/tags.rs`): `TagsFile::open(path)` reads the header lines
    (`!_TAG_FILE_SORTED`, `!_TAG_PROGRAM_NAME` for "As built"),
    `lookup(name) -> Vec<Hint>` by binary search over the file when
    sorted (reading blocks, backing up to a line start, as every tags
    reader does; `libreadtags` is the public-domain reference of the
    algorithm, not code to copy), by one pass when `!_TAG_FILE_SORTED`
    is 0; `prefix(text, limit)` the same way for `sym.search`. A
    case-folded sort (2) is read as unsorted. The file's modification
    time is kept for staleness.
  * The kind table is question 7 of the milestone; the long
    `kind:name` field wins over the letter when both are there. A tag
    file name is relative to the tags file's directory; `..` and
    links are stopped by `read_under`, nothing here needs to be
    clever.
  * Where the file is looked for is question 9 (`tags` in the
    project root); the provider is made when the root is first asked
    about and is dropped when the file is gone or has changed
    (modification time and size, as `Stamp` compares), so a tags file
    rebuilt during a session is read anew on the next query.
* **What the story got wrong or left open.**
  * Generation and the Universal Ctags probe are question 6 (default:
    the backlog; "GPL tools are run, never linked" stays the stance
    for when they come). The second and third criteria are replaced.
  * "Without running any subprocess" is true of the whole story then.
  * The binary search is bounded: at most about forty reads of one
    block each for a file of any size, so it runs in the calling
    thread (question 8); `sym.search`'s prefix query reads the run of
    matching lines after the search, up to `limit`.
  * A tags file lists definitions only: the provider answers `None`
    to `References`, `Callers` and `Callees`, so the scope tier's
    references stay, and `source` for `sym.references` never says
    `tags`.
* **Files touched:** `crates/codeless-index/src/lib.rs`, `tags.rs`
  (new), `tests/tags.rs` (new, with the property test and fixtures
  for number and pattern addresses, sorted and unsorted files, a
  `kind:` field and a letter); `crates/codeless-core/src/commands/providers.rs`
  (the lookup for `tags` in the root, the provider's registration),
  `tests/sym_tags.rs` (new: a fixture project with a `tags` file,
  through `dispatch`); `crates/codeless/tests/sym_definition.rs` (a
  `codeless run` case with a tags file); `docs/configuration.md` (a
  section "Tags files": what is read, that nothing is generated,
  `source: "tags"`).
* **Split roles:** none.
* **Points 5 → 4** (question 6: generation and detection dropped;
  the pattern addresses and the prefix search added).
* **Model:** sonnet.

## Adjusted (2026-11-15)

Re-checked against the code. The 2026-10-28 section holds except:

* **Stale.**
  * The registration is a file of its own,
    `crates/codeless-core/src/commands/providers/tags.rs`, and one
    line in `providers/mod.rs` (provider-interface, 2026-11-15), so
    this story does not meet later-answers in a file.
  * The refinement's `sym.outline` is no provider's: an outline is
    of one file, from the symbol source. Untouched.
  * "By one pass when unsorted" runs in the calling thread, which in
    a session is the main loop: a large unsorted or case-folded
    `tags` would hold it for longer than a frame. A size limit for
    the one pass is question 16 of the milestone's notes. The binary
    search needs none.
  * A line of a tags file can be any length: the reader skips a line
    longer than one block (64 KiB) instead of growing a buffer.
  * `docs/configuration.md` has "Going to a definition" and "Finding
    references" now; "Tags files" goes after them.
* **Files touched now:** `crates/codeless-index/src/lib.rs`,
  `tags.rs` (new), `tests/tags.rs` (new);
  `crates/codeless-core/src/commands/providers/tags.rs` (new),
  `providers/mod.rs` (one line), `tests/sym_tags.rs` (new);
  `crates/codeless/tests/sym_definition.rs`;
  `docs/configuration.md`.
* **Criteria:** the third and the fifth are extended.
* **Split roles:** none. **Points:** 4. **Model:** sonnet.

## Acceptance criteria

- [x] A fixture project with a sorted `tags` file of ten entries
      answers `sym.definition name=<one of them>` with the entry's
      location, `source: "tags"`, without running any subprocess; an
      entry with a line-number address and one with a pattern address
      both locate; an entry whose pattern no longer matches any line
      of its file is not a candidate.
- [x] `sym.search name=<prefix> match=prefix` on the same project
      lists the entries that start with the prefix from the tags
      file, merged with the index's by the milestone's rule, `limit`
      kept.
- [x] An unsorted fixture (`!_TAG_FILE_SORTED 0`) gives the same
      answers by one pass; a file with no header is read as unsorted;
      an unsorted file over the limit of question 16 gives no answer
      and no error.
- [x] With no `tags` file in the root, `sym.definition` answers from
      tier 1 with no error, and `sym.references` never names `tags`
      in `source`, tags file or not.
- [x] Property test: binary-searching a generated sorted tags file of
      any size for any of its names finds every entry of that name,
      and for any name not in the file reports none, never a false
      positive; a tags file whose lines are arbitrary bytes, a line
      longer than a block among them, never panics the reader.

## Execution notes

* **Crates:** codeless-index (`tags.rs`), codeless-core
  (`commands/providers.rs`).
* **Commands:** none (registers as a provider behind existing `sym.*`
  commands; `source` may say `tags`).
* **Depends on:** provider-interface.
* **Model:** sonnet.

## As built (2026-12-07)

* `Providers::ask` takes the root (`ask(root, query, now)`), so a
  provider made per root is possible; the one call in `sym.rs`
  changed. Later stories meet this signature.
* Pattern addresses are resolved in the reader (`Hint` has no
  pattern): a literal match of the pattern's text (no regular
  expression) against a file under the tags file's directory
  (canonical, links followed) of at most 2 MiB; `locate` still checks
  every candidate.
* A case-folded file (`!_TAG_FILE_SORTED 2`) is read as unsorted; an
  unsorted file over 8 MiB gives no answer and no error.
* The `codeless run` case in `crates/codeless/tests/sym_definition.rs`
  was written after the implementation, so it has no red commit.
* Verified by the orchestrator: ci, clippy (both feature sets), deny,
  red 2 of 2.
