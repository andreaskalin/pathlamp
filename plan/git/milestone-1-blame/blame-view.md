# Blame view

As a reviewer of agent-written code
I want to see who last changed each line of a file and when
so that I can tell my own edits from an agent's without leaving the
viewer.

## Refinement

* Adds `git.blame`: params `{ path }`, running `git blame
  --incremental` as a subprocess and feeding stdout through the
  blame-parser story's parser as it arrives.
* This is a job, not a synchronous command: blame on a large file can
  outlast a frame, and the incremental format is a stream by design.
  `git.blame` returns `{"job": "...", "state": "running"}` at once;
  progress and the finished document arrive as events, and `ctl
  --wait` waits for the job and prints the final document, matching
  the demo.
* The result is a document of kind `blame`: one block per source line,
  carrying the owning commit's short id, author, and absolute
  committer timestamp. It fills in commit by commit as the job
  progresses — rendering mid-job shows lines resolved so far and
  blanks for the rest, not an error.
* Gutter text (short id, author, relative age such as "3 days ago") is
  computed from the absolute timestamp at render time, not stored in
  the document; tests pass an explicit "now" so gutter text is
  deterministic.
* Before running blame, look for `.git-blame-ignore-revs` at the
  repository root and, if present, pass
  `--ignore-revs-file=.git-blame-ignore-revs`, the convention
  `docs/research/code-intelligence.md` (section 8) credits to upstream
  git. If absent, do not pass the flag; git's own
  `blame.ignoreRevsFile` configuration, if set, still applies.
* If `git` is missing or the path is outside a working tree, the job
  finishes with error code 1004, `data.kind` `git.unavailable`.
* Out of scope: opening the commit from a blame line (`commit-show`)
  and any TUI key binding — this story is the document and command.

## Acceptance criteria

- [ ] `codeless run git.blame path=<fixture-file> --wait` returns a
      document of kind `blame` whose block count equals the fixture
      file's line count.
- [ ] Each block's author and short commit id match the fixture
      repository's known history for that line; with a fixed "now"
      one day after a fixture commit, its rendered age reads
      "1 day ago".
- [ ] A `.git-blame-ignore-revs` file present at the repository root
      causes `--ignore-revs-file` to be passed to the subprocess;
      absent, it is not passed.
- [ ] `git.blame` on a file outside any git repository returns error
      code 1004 with `data.kind` `git.unavailable`, and `job.status` on
      a returned job id transitions `running` to `finished`.

## Execution notes

* **Crates:** codeless-git, codeless-core.
* **Commands:** `git.blame` (new).
* **Depends on:** blame-parser.
* **Model:** sonnet.
