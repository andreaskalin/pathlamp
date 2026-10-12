# Large files

As a reader
I want a very large file to show its first screen immediately,
without codeless reading the whole file first
so that opening a gigabyte log or document does not make me wait.

## Refinement

* Lazy line index: instead of reading and parsing the whole file up
  front, scan it in bounded chunks to build an index of line-start
  byte offsets incrementally, so the first screen needs only the
  chunks covering the visible range.
* Paged loading: the text store loads file content in bounded-size
  pages, keyed by byte-offset range, on demand — not the whole file
  into memory at once.
* Bounded memory: memory used to hold an open large file's pages
  stays bounded regardless of file size; pages outside the current
  working set are evicted and re-read on demand.
* Full markdown block parsing (comrak) works on a whole document at
  once, so it cannot itself be made lazy. The resolution: the first
  screen is served straight from the lazy line index as raw,
  unparsed, unhighlighted lines — the same progressive-enhancement
  pattern already used for code-intelligence tiers — while full
  block-level parsing runs as a background job and upgrades the
  document once it completes.
* This lazy path activates only above a documented size threshold
  (choose and record a concrete value when implementing); files
  below it parse fully and immediately, exactly as before this
  story, with no paging behaviour observable.

## Acceptance criteria

- [ ] Opening a generated 1 GB fixture produces a first-screen render
      without the process having read the entire file: bytes read at
      first render stay a small, bounded fraction of the file size.
- [ ] The lazy line index allows jumping to an arbitrary line near
      the end of a large file without scanning every line before it:
      bytes scanned to reach line N stay bounded near N's own offset.
- [ ] Memory used to hold an open large file's pages stays bounded
      below a documented cap as file size grows, verified by opening
      files of increasing size and checking memory does not scale
      with them.
- [ ] Full block-level parsing of a large file, once its background
      job completes, converges to the same blocks as parsing the
      whole file directly, for a fixture small enough to compare both
      paths.
- [ ] Opening a character device (`codeless /dev/zero`, `codeless
      /dev/urandom`) is refused with `1003 doc.unreadable` instead of
      reading without end; a FIFO and `-` (standard input) still open.
      (External review, 2026-10-06.)
- [ ] A file below the size threshold parses fully and immediately,
      with no paging behaviour observable (a regression test that
      small-file behaviour from earlier milestones is unchanged).

## Execution notes

* **Crates:** codeless-text, codeless-markdown, codeless-fs,
  codeless-core.
* **Commands:** none new; existing `doc.parse`/`view.render` serve
  the progressive result.
* **Depends on:** markdown/milestone-2.
* **Model:** opus.

## Measured 2026-10-12 (orchestrator, during code 1 long-lines)

Release build, `codeless render --width 100`, the whole document laid
out at once: a 5.8 MB source file of 70 000 ordinary lines takes 2.4 s
and 0.7 GB; a 5.2 MB file of one line takes 1.8 s and 1.4 GB. The
viewer's first paint costs the same. Highlighting is not the cost (it
is a job, and a guarded line is skipped). Skim this story against
these numbers before it is dispatched: laying out only what is near
the view is what it has to bring, for source files too.

