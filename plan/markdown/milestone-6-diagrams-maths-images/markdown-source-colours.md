# Markdown as written has its colours

As a reader of markdown as it is written
I want headings, emphasis, code and links to have colours
so that the source is as easy to read as other source code.

## Refinement

* Split from markdown-as-written on 2026-12-26.
* The highlighter colours only the fences of a markdown document today, and
  most markdown scopes (`markup.*`) have no class in
  `pathlamp-highlight`'s `syntect.rs`: they need rows there.
* Tokens are kept by path and revision, the same for both views: a switch
  must not paint one view's colours on the other.
* Andreas looks at the colours, in both themes, in a demo.

## Acceptance criteria

- [ ] Headings, emphasis, inline code, link targets and fences have theme
      classes in the source view, in both themes.
- [ ] The rendered view's fences have their own colours after a switch
      there and back, also when a colouring job was under way.
- [ ] No symbols are extracted for the source view, and no
      `sym.upgraded` is published for it.

## Execution notes

* **Crates:** pathlamp-highlight, pathlamp-core, pathlamp-tui.
* **Depends on:** markdown-as-written.
* **Split roles** (P100).
* **Model:** sonnet.
