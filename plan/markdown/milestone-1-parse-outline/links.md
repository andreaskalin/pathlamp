# Links

As a script author
I want every link, image and footnote reference in a document
listed with a stable id, kind and target
so that I can inspect and follow a document's links without opening
a terminal UI.

## Refinement

* Build `Link` records for explicit links (`[text](url "title")`),
  reference links (`[text][id]`, `[text][]`), autolinks
  (`<https://…>` and bare GFM autolinks), footnote references
  (`[^id]`), and inline images (`![alt](src)`).
* `Link.kind` covers `explicit`, `reference`, `autolink` and
  `footnote` in this story; `anchor`, `implicit-path` and
  `implicit-symbol` belong to the nav and source tracks.
* Link ids are stable, index-path-style strings (`l17`), matching
  the shape shown in `docs/architecture.md`'s document model.
* A reference link with no matching definition parses as plain text,
  not a link — this is comrak's own CommonMark-conformant behaviour,
  not an error case this story needs to special-case.
* An inline image produces an `image` span carrying a `Link` of kind
  `explicit`, whose target is the image source and whose title is
  the image's alt text; standalone block-level images are out of
  scope (v1 has no image rendering; see the track's design stances).
* Footnote references produce a `footnote`-kind link pointing at the
  footnote's id; the footnote *definition* itself is the
  `gfm-extras` story's job.
* `doc.links` (layer 1 primitive) returns every link in a parsed
  document as `{links: [{id, kind, target, …}]}`.

## Acceptance criteria

- [x] `codeless run doc.links path=FILE` returns every explicit,
      reference, autolink and footnote-reference link in the file
      with the correct `id`, `kind` and `target`.
- [x] A reference link with no matching definition produces no entry
      in `doc.links`'s result.
- [x] An inline image produces a link whose target is the image
      source and whose title is the alt text.
- [x] An angle-bracket autolink and a bare GFM autolink both resolve
      to `kind: "autolink"`.
- [x] Link ids are unique within a single parse.

## Execution notes

* **Crates:** codeless-markdown, codeless-model, codeless-core.
* **Commands:** doc.links (new).
* **Depends on:** blocks, inlines.
* **Model:** sonnet.
