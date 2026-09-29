# Parsing on command

As a script author
I want to parse any file into a document from the command line, with
markdown detected by extension and content
so that I can inspect a document's structure without starting a
session.

## Refinement

* `doc.parse` (layer 1) returns the full document — kind, blocks and
  metadata — as JSON; `doc.blocks` returns just its block list. Both
  are transient-core commands, so `codeless run doc.parse …` starts
  and tears down a core for one call.
* Kind detection for markdown: known extensions (`.md`, `.markdown`,
  and any others already agreed for the project) map straight to
  `kind: "markdown"`. Content sniffing (for an extensionless file)
  is this story's fallback branch on top of whatever generic
  kind-detection skeleton core/milestone-1 already provides; it does
  not invent a new detection framework.
* Parsing must not block the main loop for longer than a frame for
  an ordinarily sized file — comrak parses in one pass, so no job
  wrapping is needed here (large files are the `large-files` story,
  in milestone 5).
* Property test: `doc.parse` never panics for arbitrary byte input,
  including invalid UTF-8, handled lossily per `codeless-text`.
* An empty file parses to a document with zero blocks, not an error.

## Acceptance criteria

- [ ] `codeless run doc.parse path=FILE` for a markdown file returns
      a document with `kind: "markdown"` and a non-empty `blocks`
      list.
- [ ] `codeless run doc.blocks path=FILE` returns the same blocks as
      `doc.parse`'s `blocks` field for the same file.
- [ ] A `.md` file and a `.markdown` file are both detected as kind
      `markdown`.
- [ ] Property test: `doc.parse` never panics for arbitrary byte
      input treated as markdown, including invalid UTF-8, across a
      fuzz corpus of at least 1,000 generated inputs.
- [ ] Parsing an empty file returns a document with an empty
      `blocks` list and no error.

## Execution notes

* **Crates:** codeless-markdown, codeless-model, codeless-core,
  codeless-command.
* **Commands:** doc.parse, doc.blocks (new, for markdown).
* **Depends on:** blocks, inlines, links, gfm-extras, outline.
* **Model:** sonnet.
