# Broken links

As a reviewer of agent-written code
I want to list the links in a file that point nowhere
so that I can catch a stale reference before it misleads someone.

## Refinement

* `doc.links { check: bool = false }`: when `check` is true, every
  link in the result carries `broken: bool`, computed with
  `fs.resolve` from the `resolve` story. When `check` is false or
  omitted, `broken` is absent and no filesystem resolution happens
  beyond ordinary parsing.
* A path-like link (explicit, reference, implicit-path) is broken
  when `fs.resolve` reports `exists = false`.
* An anchor-only link (`#slug`) is broken when the slug is absent
  from the target document's known headings; for an anchor within the
  same document, the same document's headings.
* External URL links are never checked: no network access, so
  `broken` is always `false` for them regardless of `check`.
* This is a read-only, stateless check: repeated calls simply
  re-resolve, with no caching in this story (`detection-budget` in
  milestone 4 adds caching for the implicit-link case).
* `doc.links` belongs to the core track. It has two extension points
  (`docs/architecture.md`, "Links come from providers"): link
  providers and a link resolver. This story registers the resolver,
  a function in `codeless-nav` built on `fs.resolve`. It does not edit
  the `doc.links` handler.

## Acceptance criteria

- [ ] `doc.links check=true` on a document with a link to an existing
      file and a link to a nonexistent file reports `broken: false`
      and `broken: true` respectively.
- [ ] `doc.links` without `check` (or `check=false`) omits `broken`
      from every link and performs no filesystem resolution.
- [ ] An anchor-only link to a heading absent from its target document
      is reported `broken: true` under `check=true`.
- [ ] An external URL link is reported `broken: false` under
      `check=true` even when it cannot be reached.
- [ ] `codeless run doc.links path=README.md check=true | jq '.links[]
      | select(.broken)'` lists only the broken links, matching the
      milestone demo.

## Execution notes

* **Crates:** codeless-nav (the link resolver), codeless-core
  (registration).
* **Commands:** doc.links (the `check` parameter, through the link
  resolver).
* **Depends on:** resolve.
* **Model:** haiku.
