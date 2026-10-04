# Broken links

As a reviewer of agent-written code
I want to list the links in a file that point nowhere
so that I can catch a stale reference before it misleads someone.

## Refinement

* Per `docs/decisions.md`, P15: this story creates the link-resolver
  extension point of `docs/architecture.md` ("Links come from
  providers"), and navigation registers the resolver. Today
  `doc.links` is a concrete handler that rejects `check`; this story
  edits it once, to ask the registered resolver.
* The extension point is a registry state slot in `codeless-core`
  holding at most one link resolver: a function from a link and its
  document to `Resolution { exists: bool }` (a trait object or a
  function pointer; a design detail of this story). Without a
  registered resolver `check=true` is error 1004. Link providers are
  not built here; markdown's own links stay what `doc.links` lists.
* `doc.links { path?, check: bool = false }`: when `check` is true,
  every link in the result carries `broken: bool`. When `check` is
  false or omitted, `broken` is absent and no filesystem resolution
  happens. (`path?` defaults to the current document once core 2
  lands; today it is required.)
* The resolver is a function in `codeless-core` composed from
  `fs.resolve` (codeless-fs) and `codeless_markdown::outline` for
  slugs, registered by the nav module. `codeless-nav` itself does not
  depend on `codeless-markdown` (crate table).
* A path-like link (explicit, reference, implicit-path) is broken
  when `fs.resolve` reports `exists = false`.
* An anchor-only link (`#slug`) is broken when the slug is absent
  from the target document's headings; for an anchor within the
  same document, the same document's headings. A `path#slug` link
  checks the target document's headings (only markdown targets are
  parsed; a `#slug` on another kind is not broken).
* External URL links are never checked: no network access, so
  `broken` is always `false` for them regardless of `check`.
* This is a read-only, stateless check: repeated calls simply
  re-resolve, with no caching in this story (`detection-budget` in
  milestone 4 adds caching for the implicit-link case).

## Acceptance criteria

- [x] `doc.links check=true` on a document with a link to an existing
      file and a link to a nonexistent file reports `broken: false`
      and `broken: true` respectively.
- [x] `doc.links` without `check` (or `check=false`) omits `broken`
      from every link and performs no filesystem resolution.
- [x] An anchor-only link to a heading absent from its target document
      is reported `broken: true` under `check=true`.
- [x] An external URL link is reported `broken: false` under
      `check=true` even when it cannot be reached.
- [x] In a session with no resolver registered, `doc.links check=true`
      returns error 1004.
- [x] `codeless run doc.links path=README.md check=true | jq '.links[]
      | select(.broken)'` lists only the broken links, matching the
      milestone demo.

## Execution notes

* **Crates:** codeless-core (the extension point, `doc.links`),
  codeless-nav (registration), codeless-fs.
* **Commands:** doc.links (the `check` parameter, through the link
  resolver).
* **Depends on:** resolve.
* **Model:** sonnet. Re-estimated 2 → 3 and haiku → sonnet: it
  creates the extension point and changes a handler owned by
  another track.
