# `view.format`, and on its own for a minified file



## Refinement

As a reader
I want to turn formatting on and off, and have a minified file
formatted when it opens
so that I read structure by default and the original when I want it.

## Acceptance criteria

* Command `view.format` (toggle; `on`/`off` parameter as other view
  toggles have) per view; `view.info` reports `formatted`. Contract rows
  first (orchestrator).
* Automatic when a JSON/XML file is minified: a line longer than an
  option's threshold (`format.auto_min_line`, default to be measured;
  say why) or the whole file on one line; option `format.auto =
  minified|always|never`, default `minified` (Andreas, 2026-12-13).
* The status line says when a view is formatted.

## Execution notes

* **Depends on:** - [ ] `view.format` toggles, tested through the dispatcher and `pathlamp
      ctl`; `view.info` reports it.
- [ ] A minified JSON file opens formatted, an indented one as it is;
      `format.auto` changes that.
* **Points:** 3.
* **Split roles:** no.
* **Model:** sonnet.
