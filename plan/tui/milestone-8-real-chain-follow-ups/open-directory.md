# Opening a directory

As a reader
I want `codeless plan/` to open the directory
so that I can start from a listing instead of having to name a file.

## Refinement

* Found 2026-10-05: `codeless plan/`, `codeless render plan/` and
  `codeless run doc.open path=plan` all fail with error 1003
  `doc.unreadable` ("Is a directory"). `dir.open` (nav 3) already
  builds the `directory` document; nothing on the way in uses it.
* **`doc.open` on a directory opens it as a directory document**, the
  same document `dir.open` returns, so scripts and the viewer need no
  check of their own first. A directory is a document (architecture,
  "Directories and result lists are documents"). This is the behaviour
  of `doc.open` for directories; the signatures row gains a note.
* **`codeless DIR`** opens the viewer with the directory as the first
  document, in the document area, cursor on the first entry. `enter`
  opens the entry under the cursor (P33); `dir.up`, the dir pane and
  `nav.back` behave as for a directory reached by a link. The
  breadcrumbs show the directory's path.
* **`codeless render DIR`** prints the listing as plain text, the same
  lines the document area shows, so `codeless plan/ | cat` works like
  `codeless FILE | cat`.
* A trailing slash and `.` both work: `codeless plan/`, `codeless .`.
* Out of scope: `codeless` with no argument (stays as today); a
  directory given together with files.

## Acceptance criteria

- [x] `codeless run doc.open path=plan` opens a document of kind
      `directory` with the same entries `dir.open path=plan` lists.
- [x] `codeless run doc.open path=plan/` and `path=.` work the same
      way.
- [x] `codeless render plan/` prints one line per entry, matching the
      document area's listing; exit code 0.
- [x] In the viewer (virtual client or PTY), starting with
      `codeless plan/` shows the listing with the cursor on the first
      entry; `j` then `enter` opens that entry; `nav.back` returns to
      the listing on that entry.
- [x] `codeless missing-dir/` still fails with the existing not-found
      error and exit code.

## Execution notes

* **Crates:** codeless-core (`doc.open` on a directory delegates to
  the directory document), codeless (viewer argument, `render`),
  codeless-tui only if the first document needs it.
* **Commands:** doc.open (extended).
* **Depends on:** nav/milestone-3 (directory-document, up-and-enter),
  tui/milestone-8 (directory-enter).
* **Model:** sonnet.
