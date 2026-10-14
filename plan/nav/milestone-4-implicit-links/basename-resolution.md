# Bare file names

As a reviewer of agent-written code
I want a file mentioned by name alone, without its directory, to
still become a link
so that "see command-api.md" works even though the file actually
lives in `docs/`.

## Refinement

* A candidate with no directory component (`command-api.md`, not
  `docs/command-api.md`) resolves by suffix match against the
  project's walked file list, using the same `ignore`-aware walker
  the directory stories use — but with ignore rules **on** by
  default here, since this is closer to project search than to the
  directory view, matching the milestone 3 design note that ignore
  rules default on in project search.
* Suffix match: the candidate matches any walked file whose path ends
  with it as a path suffix (`command-api.md` matches
  `docs/command-api.md`).
* Exactly one match: resolves as an ordinary `implicit-path` link, the
  same as a verified candidate in `path-detection`.
* More than one match: produces a `results` document listing the
  candidates (`docs/architecture.md`'s document kinds already include
  `results`) instead of guessing one — "only verified implicit links
  ... no guessing" applies to ambiguity as much as to non-existence.
* Zero matches: no link, same as an unverified candidate.

## Adjusted 2026-10-14

Against the code as built (orchestrator):

* **What exists and is reused.** The walker is `codeless_fs::walk`
  (`crates/codeless-fs/src/walk.rs`, built by code 2's symbol-index):
  `WalkOptions::default()` is ignore rules on and dotfiles off, which
  is what the story asks for; it never enters `.git` and lists text
  files only, in path order. The project root is
  `commands/fs.rs::project_root`. `codeless_fs::resolve` already
  finds a bare name beside the document and under the root: the
  suffix match is the fallback for a candidate it does not find. The
  `results` document is `commands/search.rs::results_document` with
  its `Entry` (`text`, `target`), as `sym.definition` lists several
  candidates (P50; the decisions table of `docs/command-signatures.md`
  names this story as its model), and `Open::jump_derived` makes it
  current as a jump.
* **What the story got wrong.** "More than one match produces a
  `results` document instead of a link" mixes detection with
  following. Detection makes links; the name was verified (it exists
  in the project, more than once), so it **is** a link. The `results`
  document arises when the link is **followed**: `nav.follow` on an
  `implicit-path` link with several candidates opens the list, a
  jump, as `sym.definition` does with several definitions. The
  walker is not "the directory stories'" (`codeless_fs::list` lists
  one directory); it is the index's.
* **Where the work goes.**
  1. *In the job of path-detection* (`crates/codeless-core/src/links.rs`,
     a worker thread, or the calling thread with no loop): a
     candidate `codeless_fs::resolve` does not find is tried as a
     path suffix against `codeless_fs::walk(root, WalkOptions::default())`,
     the walk made once per job and only when some candidate needs
     it; a candidate matches a walked path that equals it or ends
     with `/` and it (`api.md` does not match `command-api.md`). The
     match applies to any relative candidate `fs.resolve` does not
     find, with a directory part or without (`commands/doc.rs`
     matches `crates/codeless-core/src/commands/doc.rs`; the same
     code path, and what an agent writes): a widening of the story,
     default yes, Andreas may narrow it. A found link records its
     candidates (paths relative to the root), which the store keeps.
     The walk of a large tree costs seconds on the worker and delays
     that document's links alone.
  2. *The target*: one match gives the matched path relative to the
     project root (`docs/command-api.md`), which `nav.follow` resolves
     under the root as any relative target, plus the suffix of
     line-suffixes; several matches keep the name as written
     (`command-api.md`), so the demo's `jq .target` reads as the
     prose does.
  3. *Following, `commands/nav.rs::follow`*: an `implicit-path` link
     whose store entry has several candidates makes the `results`
     document `results:nav.follow:<name>` current as a jump: one line
     per candidate, its path relative to the root, by path, each a
     link to the file's absolute path (`%` as `%25`) with the
     `:line[:col]` of the mention, so `enter` on an entry lands where
     the mention pointed; `nav.follow` returns `kind: location` and
     the location, which is the list's first line, and `doc.info`
     says `results`. No new `kind` value (decision for Andreas: a
     `kind: results` would say it plainly and is a contract
     addition; not proposed). `check=true` never marks such a link
     broken (path-detection).
* **Ignored files**: a match inside a `.gitignore`d directory is not
  walked, so it is not offered; with no other match the name is no
  link.
* **Not this story**: a name with no `.` and no `/` (`Makefile`); a
  cap on the list (a project's walk is the bound); sharing the walk
  with the index's cache.

## Acceptance criteria

- [x] On a throwaway project (`.git`, `docs/command-api.md`, a
      `notes.md` at the root mentioning `command-api.md`), `doc.links
      path=notes.md` lists an `implicit-path` link with target
      `docs/command-api.md`, and in a session `nav.follow` on it opens
      `docs/command-api.md`, `kind: location`.
- [x] `src/commands/doc.rs` mentioned where the file is
      `crates/core/src/commands/doc.rs` gives the target
      `crates/core/src/commands/doc.rs`; `api.md` mentioned where only
      `docs/command-api.md` exists gives no link.
- [x] With `README.md` in two directories and the mention `README.md`
      in `notes.md`: the link's target is `README.md`; `nav.follow`
      makes `results:nav.follow:README.md` current (`doc.info`: kind
      `results`), with one line per candidate, each a link;
      `nav.follow` on the second line opens that file; `nav.back`
      twice is back in `notes.md`. With `README.md:7` mentioned, the
      entries' targets carry `:7`.
- [x] A bare mention matching zero files in the project produces no
      link.
- [x] A file inside a `.gitignore`-excluded directory is not offered
      as a match: with `build/command-api.md` the only file of that
      name and `build/` ignored, the mention is no link.
- [x] `codeless run doc.links path=notes.md | jq -r '.links[] |
      select(.kind == "implicit-path") | .target'` includes the
      resolved bare file name, matching the milestone demo.

## As built

* **Tests.** Criteria 1 to 5 by `crates/codeless-core/tests/links_basename.rs`
  (no loop, in the calling thread; the job and the follow after it in a
  session with a loop); criterion 6 by
  `crates/codeless/tests/run.rs::a_bare_name_through_run_lists_the_file_it_resolves_to`.
  The pure parts (suffix match, position cut, target encoding) and their
  properties by `crates/codeless-nav/tests/basename.rs`.
* **Pure helpers in `codeless-nav`** (`implicit.rs`): `suffix_matches`
  (a name that is absolute, goes up with `..`, is empty or holds a
  control character names nothing; a leading `./` is dropped),
  `split_position` and `encode_path`. `Found` gained `candidates`
  (root-relative paths, empty unless several files match); nothing else
  in the crate table moved.
* **The job** (`links.rs`) walks `codeless_fs::walk_while` with the
  default options once, the first time a candidate that `fs.resolve`
  does not find needs it, and stops with the job's cancellation. The
  root is `project_root_of(document, fallback)`. One verdict is cached per
  distinct target, position included.
* **Targets.** One match: the matched path, `%` and control characters
  percent-encoded, plus the position written. Several: the name as written.
  The `results` entries' targets are the absolute path, encoded the same
  way, plus `:line[:col]`; a line is the path as walked, through `flat`.
  The document id is `results:nav.follow:<name>` with the name without its
  position.
* **Not done**, as the story said: a name with no `.` and no `/`; a cap on
  the list; sharing the index's walk.

## Execution notes

* **Crates:** codeless-core (`links.rs`: the walk and the match in
  the job; `commands/nav.rs`: the list on follow), codeless-fs
  (`walk`, as it is).
* **Commands:** doc.links (the targets), nav.follow (the `results`
  document for several matches).
* **Depends on:** path-detection, line-suffixes.
* **Model:** sonnet.
* **Points:** 3.
