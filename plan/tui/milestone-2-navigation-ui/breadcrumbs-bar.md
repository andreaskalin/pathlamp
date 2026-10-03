# Breadcrumbs bar

As a reader
I want a breadcrumbs bar showing how I reached the current document
so that I understand my place in a chain of link follows without
opening the full history view.

## Refinement

* Drawn from `nav.breadcrumbs` (already catalogued) — a read-only
  strip listing the chain of locations from some root to the current
  one, updated on every `nav.follow` and `nav.goto`.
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
  shows the current chain to the root, not the full navigation stack.

## Acceptance criteria

- [ ] `view.render` shows a one-line strip
      listing the chain from `nav.breadcrumbs`, above the document
      text.
- [ ] `view.info`'s `document` rows equal the screen rows minus the
      bar and the status line, and motions and the cursor margin use
      that count.
- [ ] Following three links in sequence updates the breadcrumbs strip
      to three entries in order, matching `nav.breadcrumbs`'s own
      list.

## Execution notes

* **Crates:** codeless-tui.
* **Commands:** none new (uses nav.breadcrumbs).
* **Depends on:** back-and-forward; nav/milestone-3
  (`nav.breadcrumbs`). The toggle and its key move to core 3.
* **Model:** sonnet.
