# Showing a commit

As a reviewer of agent-written code
I want to open the commit behind a blame line, and then its parent
so that I can follow a change back through history without leaving
codeless.

## Refinement

* Adds the `git.show` command: params `{ id }`, where `id` is any
  commit-ish git accepts (a full or short sha, `HEAD`, a blame
  boundary id). Runs `git show <id>` as a subprocess.
* The result is a document of kind `text`: the commit message and the
  unified diff, exactly as git prints them, sanitised before it
  reaches any client like any other viewed content. It is
  deliberately not parsed into hunks or highlighted in this
  milestone — that richer rendering is the `diff` document kind,
  which arrives with milestone 2's diff-document story. `git.show`'s
  name and parameters stay the same when that lands; only the shape
  of the returned document gets richer.
* The commit's parent id is exposed in the document (or the command
  result) so that "blame the parent" in the demo is
  `git.show id=<parent-id>` with no extra lookup command. A commit
  with no parent (the boundary commit) reports an empty parent list,
  not an error.
* An unknown or malformed `id` returns error code 1001 (not found),
  not a generic failure.
* This command is synchronous: `git show` on a single commit does not
  approach the one-frame budget the way streaming blame can, so it
  does not need the job machinery.
* Out of scope: any TUI key binding that opens a commit from the
  blame gutter — that is a later, tui-track story; this story only
  has to make the command reachable.

## Acceptance criteria

- [ ] `codeless run git.show id=<fixture-commit> --wait` returns a
      `text` document whose content includes that commit's message
      and its diff, byte-for-byte what `git show` prints (modulo
      sanitising).
- [ ] The result exposes the commit's parent id(s); for the fixture
      repository's root commit, the parent list is empty.
- [ ] `git.show id=<some-non-commit-string>` returns error code 1001.
- [ ] Given a blame result's commit id for a line, `git.show` on that
      id and then on the id it reports as parent both succeed,
      exercising the "open, then open the parent" chain from the
      command line.
- [ ] File content embedded in the diff cannot inject a terminal
      escape sequence: a fixture commit whose diff contains a raw ESC
      byte renders it sanitised, not passed through.

## Execution notes

* **Crates:** codeless-git, codeless-core.
* **Commands:** `git.show` (new).
* **Depends on:** none (parallel to blame-parser and blame-view; does
  not consume the blame parser's output).
* **Model:** sonnet.
