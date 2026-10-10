# Terminal hyperlinks

As a reader
I want file and web links in a rendered document to be clickable in
my terminal
so that I can open a linked file or URL directly, when my terminal
supports it, without leaving codeless's keyboard navigation as the
only option.

## Refinement

* Emits OSC 8 (`ESC ] 8 ; params ; URI ESC \ text ESC ] 8 ; ; ESC \`)
  around any span carrying a `Link`, gated by `caps.osc8`: on a
  terminal without OSC 8 support the link text renders plainly, with
  no escape sequence at all.
* `file://` links to local paths include the host name (per RFC
  8089-style `file://host/path` construction already implied by the
  research's portability notes) and are percent-encoded, so paths
  with spaces or non-ASCII characters survive round-tripping through
  the terminal and back into a file manager or editor.
* A `file://` link built on a remote host names the remote host, not
  `localhost`; opening it locally will not resolve, which is expected
  and out of this story's control — it is a terminal/OS limitation,
  not a bug to work around here.
* This story only emits the escape sequence around already-laid-out
  link spans; it does not add a way to *activate* a hyperlink by
  keyboard or mouse click inside codeless — that is a `tui`/`keys`
  track concern per the inside-out rule (key bindings and widgets
  belong to those tracks).
* File content sanitisation still applies: only `Link` spans produced
  by `codeless-markdown`/`codeless-source` from the document's own
  structure ever become an OSC 8 sequence; raw link-like text inside
  a code block or plain text is never turned into a live hyperlink by
  this code path.

* **Decided while building (2026-10-10; split roles: the test
  author chose, the orchestrator accepted, Andreas may revisit):**
  no `id=` parameter; only `http`, `https`, `file` and `mailto`
  become hyperlinks, and only links of a markdown document
  (explicit, reference, autolink; not footnotes, not directory
  listings, search results or the help); a target that reads as
  another scheme, such as `file.md:12` or `C:\path`, stays plain; a
  URI over 2000 bytes stays plain, never truncated; on the wire a URI
  is printable ASCII, the rest percent-encoded; `codeless render`
  writes hyperlinks only together with colour. One function in
  `codeless-term` (`hyperlink::enclose`) writes every OSC 8, opener,
  text and closer in one write, so none can stay open.
* Left: Windows paths are not mapped to `file:` URIs properly; a
  relative target is resolved beside the document, not through the
  project-root fallback of `fs.resolve`.

## Acceptance criteria

- [x] Rendering a markdown link with `caps.osc8` true wraps its text
      in a correctly formed OSC 8 sequence, verified byte-for-byte by
      the harness.
- [x] Rendering the same document with `caps.osc8` false emits the
      link text with no OSC 8 sequence at all.
- [x] A `file://` link to a path containing a space and a non-ASCII
      character is percent-encoded correctly and includes the local
      host name.
- [x] `TERM=vt100 codeless render README.md` (tier C, no OSC 8) never
      emits an OSC 8 sequence, verified by the harness asserting on
      the bytes sent.
- [x] A link's underlying `Link.target` is unchanged by this story;
      only the rendered escape sequence around it is added
      (regression test against existing link parsing).

## Execution notes

* **Crates:** codeless-term, codeless-tui (turns laid-out `Link` spans
  into OSC 8 at render time).
* **Commands:** none.
* **Depends on:** term/milestone-2.
* **Model:** sonnet.
