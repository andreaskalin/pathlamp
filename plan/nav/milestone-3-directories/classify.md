# File classification

As an implementer of a later story
I want to know whether a file is text or binary, and which document
kind it would open as, without opening it
so that directory listings, link targets and implicit-link candidates
can all decide what to do with a file the same way.

## Refinement

* `fs.classify { path }` returns `{ text: bool, document_kind:
  markdown | source | text | binary }`: the document kinds a file can
  open as (`DocumentKind` in `codeless-model`), plus `binary`, which
  is not a document kind but a refusal.
* It must agree with `doc.parse`. Today `doc.parse` makes a document
  `markdown` by extension (or content when there is no extension) and
  `text` otherwise; `source` arrives with code 1. Until then
  `fs.classify` reports `source` for recognised source extensions and
  `doc.parse` still opens them as `text`. This is deliberate and
  noted in the command's description; the extension table lives in
  `codeless-fs` and code 1 consumes it, so there is one table.
* Decision order, per the milestone's design note: extension first —
  a short built-in table of known text extensions (`.md`, `.rs`,
  `.toml`, …) and known binary extensions (`.png`, `.o`, `.so`, …).
  When the extension is unrecognised, content is sniffed: a NUL byte
  in the first block of the file marks it
  binary; its absence marks it text.
* `document_kind` for a text file is `markdown` for `.md`, `source`
  for a recognised source extension, `text` otherwise. This story
  buckets by extension only; it does not attempt language
  identification — `codeless-fs` has no allowed dependency on
  `codeless-source` (`docs/architecture.md`'s crate table), so finer
  language detection stays in `codeless-source`, run when a document
  is actually opened.
* An empty file with an unrecognised extension is `text` (no NUL byte
  to find), not `binary`.
* Reading only "the first block" (not the whole file) is required for
  large binaries; the exact block size is an implementation detail,
  not a contract value, since no research source states one for this
  project.

## Acceptance criteria

- [x] `fs.classify path=README.md` returns `document_kind =
      "markdown"`.
- [x] `fs.classify path=main.rs` returns `document_kind = "source"`
      and `text = true`.
- [x] `fs.classify` on a file with a NUL byte within the first block
      and an unrecognised extension returns `document_kind = "binary"`
      and `text = false`.
- [x] `fs.classify path=icon.png` returns `binary` from the extension
      alone, without the file being read.
- [x] `fs.classify` on an empty file with an unrecognised extension
      returns `text = true`.

## Execution notes

* **Crates:** codeless-fs.
* **Commands:** fs.classify.
* **Depends on:** listing.
* **Model:** sonnet.
