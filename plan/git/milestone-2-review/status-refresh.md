# Status again, in the right repository

(Found 2026-12-07 by the tests of changed-files, the story before
this one.)

As a reviewer of agent-written code
I want `git.status` run again from the list it made to ask the
repository the list is about
so that refreshing the change list after the agent wrote more never
asks the wrong repository, or counts commits nobody shows.

## Refinement

* **The bug, exactly.** `directory(context)` in
  `crates/codeless-core/src/commands/git.rs` gives the directory a
  git call runs in. It looks in `GitDirs` (document id to the
  directory the call that made it ran in) only when the current
  document's path starts with `git:`. `git.status` opens
  `results:git.status`, which starts with `results:`, so while that
  list is current the lookup is skipped, the document is neither a
  directory nor a file (`has_file` is false for it), and `directory`
  falls back to the process's working directory. `git.status` run
  again then asks the repository codeless was started in, not the
  one the list shows. With two repositories (the list made for
  `/a`, codeless started in `/b`) the refreshed list is `/b`'s
  changes under the name `results:git.status`, silently. `open` in
  the same file already keeps `GitDirs` right for any document it
  opens (it inserts by the document's path and drops entries of
  closed documents), so the data is there; only the gate in
  `directory` is too narrow.
* **The fix.** `directory` looks up the current document's path in
  `GitDirs` whatever the path starts with: any document a git command
  opened gets the directory its call ran in. The `git:` prefix test
  goes; `GitDirs` holds only what `open` put there. Re-running
  `git.status` replaces `results:git.status` (same id) and its entry
  with the new directory. No new state, no new command.
* **`--no-ahead-behind`.** The status call asks for `--branch` only
  to know whether `HEAD` is unborn (changed-files); `git.status`
  shows no ahead or behind. Without the option git counts the
  commits between the branch and its upstream on every call, which
  walks history and is slow in a large repository. Checked with git
  2.43: `git help status` says "Display or do not display detailed
  ahead/behind counts for the branch relative to its upstream branch.
  Defaults to true." and it applies to `--porcelain=v1 --branch`: a
  branch two commits ahead printed `## master...origin/master [ahead
  1]` and with the option `## master...origin/master [different]`.
  The header's shape therefore changes (`[different]` instead of
  `[ahead n]`, `[behind n]` or `[ahead n, behind m]`; unchanged when
  the branch is level or has no upstream). The call gains the option;
  the parser must take a header with `[different]` as it takes the
  others, and read only whether `HEAD` is unborn from it.
* **Not here: the diff document's own lookup.** diff-document
  (`diff-document.md`, question 9 of the notes' re-check) refreshes a
  diff with `git.diff` and no `path` from the diff document's id
  `git:diff:<absolute path>`; the path is in the id, so it needs no
  `GitDirs` lookup beyond the `git:` one that works today. It does
  not plan the lookup for `results:git.status`, so this is a story
  of its own (option a), not a criterion there. It comes before
  diff-document because both edit `commands/git.rs` and
  diff-document is the widest story, run alone: a two-line fix first
  leaves it nothing to rebase on, and diff-document's second-call
  work then starts from the corrected `directory`. The same
  `--no-ahead-behind` goes into the `status_call` diff-document
  reuses, so it inherits it.
* Out of scope: other `results:` documents (`sym.references`, search
  results) are made by no git call and are not in `GitDirs`; they
  keep falling back to the working directory. A bug story if it
  matters.

## Acceptance criteria

- [x] Two fixture repositories `a` and `b` (the helper `Repo` in
      `crates/codeless-core/tests/git_support/mod.rs`), the process
      working directory in `b`, a file changed in `a` only: `git.status
      path`-less, run with a file of `a` current, lists `a`'s change;
      run again with `results:git.status` current it lists `a`'s
      change again (not `b`'s, and not "no changes"); after `a`'s file
      changes once more the second run shows both changes.
- [x] The same from the binary: `codeless run git.status --wait`
      twice in one session (with `a`'s file open first) gives the
      same list both times
      (`crates/codeless/tests/git_status.rs`).
- [x] With `results:git.status` made for `a` and then `git.status`
      run from a file of `b`, the list is `b`'s, and run again from
      that list it is `b`'s again (the entry follows the latest
      document).
- [x] A `git:blame:` or `git:show:` document still runs the next git
      command where its own call ran (the existing tests stay green).
- [x] The status call carries `--no-ahead-behind`: a test asserts the
      `GitCall`'s arguments; and a fixture repository whose branch is
      ahead of its upstream (a local clone with one more commit)
      gives a header with `[different]`, which the parser reads as a
      branch with a commit, `unborn` false, and the entries after it
      intact.
- [x] Property test (extends changed-files's): for any generated list
      of entries, formatted as `git status --porcelain=v1 -z
      --branch` formats them with any of the header shapes (`## main`,
      `## main...origin/main`, `[ahead 1]`, `[behind 2]`, `[ahead 1,
      behind 2]`, `[different]`, `## No commits yet on main`), the
      parser returns the same entries and the right `unborn`.

## Execution notes

* **Crates:** codeless-core (`commands/git.rs`: `directory`),
  codeless-git (`call.rs`: `status_call`; `status.rs`: the header).
* **Commands:** none new; `git.status` behaves as above.
* **Files:** `crates/codeless-core/src/commands/git.rs`,
  `crates/codeless-git/src/call.rs`, `status.rs`; tests
  `crates/codeless-core/tests/git_status.rs`,
  `crates/codeless/tests/git_status.rs`,
  `crates/codeless-git/tests/status.rs` (or where changed-files put
  the parser's tests). No doc change; `docs/configuration.md` already
  says `git.status` runs where its document ran, if changed-files
  wrote that, else one sentence in the Git section.
* **Depends on:** changed-files (the command and its parser). Before
  diff-document.
* **Split roles: no.** Nothing new is drawn from git's output: the
  header is not shown, and the list's lines are changed-files's,
  already through the sanitising tests.
* **Points:** 2. **Model:** sonnet.
