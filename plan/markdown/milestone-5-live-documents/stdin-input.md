# Documents from a pipe

As a script author
I want to open a document from standard input using `-` as the path
so that I can pipe another command's output straight into codeless
the way I would into `less`.

## Refinement

* `-` as the path argument, and reading standard input implicitly
  when no path is given and stdin is not a tty, opens a document
  from piped bytes instead of a file.
* Kind detection from content only, since there is no filename or
  extension: reuse the content-sniffing fallback already built in
  the `parse-command` story for extensionless files, falling back to
  a generic `text` kind when nothing markdown-like is recognised.
* Reading from a pipe means interactive keys must still come from
  the terminal, not standard input — opening `/dev/tty` for input
  while stdin holds the piped document is the term track's job; this
  story only makes the document layer accept piped bytes as its
  source and does not itself try to read keys from stdin.
* Piped input has no filesystem path to re-read on reload:
  `doc.reload` on a stdin-sourced document is not permitted, since
  there is nothing left to re-read once the pipe has been consumed.
  Document this limitation rather than pretending reload works.
* Large piped input must not require buffering the whole stream
  before the first frame, the same requirement the `large-files`
  story states for files with a known size.

## Acceptance criteria

- [ ] `codeless run doc.parse path=-` with markdown piped on stdin
      returns a document with `kind: "markdown"`.
- [ ] Piping content with no markdown markers (plain prose) opens as
      `kind: "text"`.
- [ ] Running with no path argument, with stdin redirected from a
      file, behaves identically to passing `-` explicitly.
- [ ] Calling `doc.reload` on a stdin-sourced document returns error
      code 1003 (not permitted) rather than panicking or silently
      doing nothing.
- [ ] Opening a large piped stream shows its first screen, via
      `view.render`, before the entire stream has been read, verified
      with a slow/streaming test fixture.

## Execution notes

* **Crates:** codeless-markdown, codeless-fs, codeless-core.
* **Commands:** none new; extends `doc.parse`/`doc.open`'s existing
  path handling to accept `-`.
* **Depends on:** markdown/milestone-1.
* **Model:** sonnet.
