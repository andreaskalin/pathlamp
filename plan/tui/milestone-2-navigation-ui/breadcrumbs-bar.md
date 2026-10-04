# Breadcrumbs bar

As a reader
I want a breadcrumbs bar showing how I reached the current document
so that I understand my place in a chain of link follows without
opening the full history view.

## Refinement

* Drawn from `nav.breadcrumbs` — a read-only strip: the path segments
  from the project root to the current document, then its heading
  trail at the cursor (`docs/decisions.md`, P30), updated whenever the
  session's generation changes or the cursor moves under another
  heading.
* In phase 2 the bar is always shown (decisions P12): the option
  `tui.breadcrumbs`, its `config.toggle` key and the hidden state need
  `config` (core 3, phase 3) and arrive with it. Until then there is
  no toggle and no binding.
* The bar takes one row at the top of the client's screen; the
  document area is the rows between it and the status line
  (`ViewState::doc_rows` and the motion and cursor maths subtract it).
  `view.info` reports the document area as `document` rows and columns
  (decisions P18). Long chains truncate with an ellipsis rather than pushing the
  document off-screen.
* Out of scope: this is not the history view (its own story) — it
  shows the path from the project root and the heading trail, not the
  navigation history (P30).

## Acceptance criteria

- [x] `view.render` shows a one-line strip
      listing the chain from `nav.breadcrumbs`, above the document
      text.
- [x] `view.info`'s `document` rows equal the screen rows minus the
      bar and the status line, and motions and the cursor margin use
      that count.
- [x] After each of three link follows in sequence, the strip shows
      exactly the segments and heading trail `nav.breadcrumbs` returns
      for the then current document.

## Execution notes

* **Crates:** codeless-tui.
* **Commands:** none new (uses nav.breadcrumbs).
* **Depends on:** back-and-forward; nav/milestone-3
  (`nav.breadcrumbs`). The toggle and its key move to core 3.
* **Model:** sonnet.
