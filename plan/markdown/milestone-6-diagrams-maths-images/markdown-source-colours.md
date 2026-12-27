# Markdown as written has its colours

As a reader of markdown as it is written
I want headings, emphasis, code and links to have colours
so that the source is as easy to read as other source code.

## Refinement

* Split from markdown-as-written on 2026-12-26.
* Andreas looks at the colours, in both themes, in a demo.

## Adjusted (2026-12-27, against `0efed90e`)

* **No highlighter for it.** The first plan was a job that colours the source
  view, with rows for `markup.*` in `pathlamp-highlight` and tokens kept apart
  for the two views. It is not needed: the parsed document, which the view holds
  beside the written one (`Other`), has the places in the file of all that has a
  colour; and the tokens held for the fences go by place in the file, which is
  the same in both views. So the colours are those of our own parser, and a
  switch, a reload or a job under way cannot mix them up.
* **Painted from the document** when a frame is drawn: a pure function of the
  document and a range of the file gives pieces with a theme class, the inner one
  first; the viewer paints them as it paints tokens, and the tokens of the fences
  over them. Only what is on the screen is looked at: no walk over the document.
* **The classes are those of the rendered view**, so that both look alike:

  | In the file | Class |
  |---|---|
  | a heading, its `#` or underline included | `heading.N` |
  | emphasis, strong, strike, inline code, with their marks | `emphasis`, `strong`, `strike`, `code.inline` |
  | a link, all that is written of it; an image; a footnote's reference | `link`, `image`, `footnote.ref` |
  | a fence line; its language; the code | `code.frame`, `code.lang`, `code.block`, tokens over it |
  | a rule | `rule` |
  | a block of HTML | `html.block` |
  | a tag within a line | `html.inline` |
  | front matter | `token.comment` |

  Combined where they stand in each other (strong in a heading, a link in
  emphasis), as the rendered view combines them. A list's mark, the `>` of a quote
  and the bars of a table are plain: their places are not in the document. So is
  the first line of an alert, `> [!NOTE]` and its title, for the same reason;
  rendered it has a class of its own. Of a fence's first line only the language
  is `code.lang`, the rest `code.frame`.
* **`doc.highlight` and the core's jobs are as they are.** The client asks for
  the tokens of the fences in the source view too, by the same job as rendered.

Traps:

* `shown` and `paint` in the viewer's `tokens.rs` return early for the source
  view; so nothing is painted there today, and no job started.
* The viewport given to the job is in lines of the file: right in both views.
* A drawn diagram's code is not painted when rendered, but is here.
* The jobs of a `source` document extract symbols and publish `sym.upgraded`:
  the job goes by the session's document, which is markdown, so not here; keep it so.
* A line can be cut in pieces and a character be wide: paint by the map.

## Acceptance criteria

- [x] Each row of the table above has its class in the source view, in both
      themes, seen in the painted cells; nested ones combined as when rendered.
- [x] Property: for any markdown text, a character that both views draw has the
      same foreground and modifiers in both, but for the first line of an alert,
      the cells of a table and a drawn diagram.
- [x] The fences have the colours of their tokens in both views, also after
      switches while the colouring job is under way, a reload and new implicit
      links; one job colours them, a switch starts no other.
- [x] No symbols are extracted for the source view, and no `sym.upgraded` is
      published for it.
- [x] A search match, the selection, the cursor's line and the link chosen look as
      in a source file, over these colours.
- [x] With no colours in the terminal nothing is asked for and nothing painted.
- [x] A budget test: painting a screen of the source view far down a file of 10 MB
      costs what it costs at its top.

## Execution notes

* **Crates:** pathlamp-core (`written.rs`), pathlamp-tui (`tokens.rs`).
* **Depends on:** markdown-as-written.
* **Split roles** (P100).
* **Model:** opus.

## As built

* `written_pieces` in the core gives the pieces of a range of the file with their classes,
  by the rule the layout uses when it renders (`span_class`); the viewer draws each run
  in them, and the tokens of the fences over them. No job, and no walk over the document.
* In emphasis, a link or a heading that runs over several quoted lines the `>` of the
  later lines has the look of the span.

**Verified** 2026-12-27 by the orchestrator: the diff read; `xtask red` 13 of 13; looked at
in the second review of mermaid-source: text and places are those of a viewer without
colours in 620 random walks, and a frame costs the same at the top and far down 9 MB; the
full `ci` at `8b0634ab`. Whether the colours are good, in both themes, is Andreas's to say.
