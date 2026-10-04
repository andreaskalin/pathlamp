# Kinds of target

As a reader
I want following a link to do the right thing whatever it points at
so that a link to a folder, a binary file or an image behaves
sensibly instead of erroring or showing garbage.

## Refinement

* `nav.follow`'s result is `{ kind, location?, url? }` (P14). This
  story adds the kinds `directory` (with `location`) and `image`
  (with `location`-less `path`, `width?`, `height?` beside `kind`; an
  extension of P14's shape to flag if the contract text must change).
* A link resolving to a directory opens as a document of kind
  `directory`, using the open path `directory-document` builds, sets
  the current location and pushes history. A directory-listing link
  to a subdirectory (the `directory-document` entries) is the same
  case. This story's own scope is wiring `nav.follow` to call it.
* A link resolving to a binary file is refused: `nav.follow` returns
  error 1003 (`docs/command-api.md`'s "not permitted" code), with
  `data.kind = "fs.binary_file"` and the file's classification (from
  the `classify` story) in `data`.
* A link resolving to an image reports the resolved path and, when
  cheaply obtainable, pixel width and height, read from the file's
  header only (PNG `IHDR`, JPEG `SOF` marker, GIF header) — no image
  crate is added, since none is in `docs/architecture.md`'s Stack
  table; dimensions are simply omitted, not an error, when the header
  cannot be parsed this way.
* Actually decoding or rendering an image is out of scope for this
  track; this story only classifies and reports.
* Out of scope: external URLs — `external-urls`.

## Acceptance criteria

- [x] Following a link that targets a directory results in a
      document of kind `directory` at that path.
- [x] Following a link that targets a binary file returns error 1003
      with `data.kind = "fs.binary_file"` and the classification in
      `data`.
- [x] Following a link that targets a PNG file returns a result
      reporting its path and pixel width and height, read from the
      file header only, without decoding the image.
- [x] Following a link that targets a JPEG file whose header this
      code cannot parse returns a result with the path and no
      dimensions, not an error.
- [x] `codeless ctl nav.follow link=…` on a directory-target link
      exercises the full behaviour through the command line.

## Execution notes

* **Crates:** codeless-nav, codeless-fs, codeless-core.
* **Commands:** nav.follow (extended).
* **Depends on:** classify, directory-document, nav/milestone-2
  (resolve, follow).
* **Model:** sonnet.
