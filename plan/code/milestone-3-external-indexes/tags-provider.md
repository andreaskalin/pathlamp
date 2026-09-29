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

## Acceptance criteria

- [ ] A fixture `tags` file with ten entries answers
      `sym.definition name=<one of them>` with the entry's location,
      without running any subprocess.
- [ ] Detection against a fixture GNU Emacs `etags-ctags` binary (or a
      script standing in for one, rejecting `--fields`) reports
      "not Universal Ctags"; detection against a script that accepts
      the flags and emits the expected format reports "Universal
      Ctags available".
- [ ] With no `tags` file present and generation requested via config,
      and a detected Universal Ctags available, a generated `tags`
      file is produced and then read successfully.
- [ ] With no `tags` file present and generation not requested,
      `sym.definition` falls back to Tier 1 (tree-sitter) results with
      no error and no subprocess spawned.
- [ ] Property test: binary-searching the fixture `tags` file for a
      randomly chosen entry among its ten always finds it, and finding
      a name absent from the file always reports no match, never a
      false positive.

## Execution notes

* **Crates:** codeless-index.
* **Commands:** none (registers as a provider behind existing `sym.*`
  commands).
* **Depends on:** provider-interface.
* **Model:** sonnet.
