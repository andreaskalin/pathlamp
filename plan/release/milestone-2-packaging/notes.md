# Release milestone 2 — notes

Working notes: review findings and adjustment reports, beside the
story files.

## Refactoring review (Antigravity, 2026-12-05)

An external review of the workspace, 21 suggestions, read and checked
against the code by the orchestrator. Andreas asked for stories for
those to do in the near term.

**Taken, as release 2 stories:** the after-steps a key skips
(key-turn-settle: `feed_key` and `key_timeout` do not run `follow_up`
and `grow`, confirmed); table borders measured without the builder's
width options (table-ambiguous-width, confirmed); the quadratic scan
for a paste's end (paste-scan-linear, confirmed); seven hand-written
unsafe-character lists (sanitise-line, confirmed; the toc and history
lists are tui 12's pane-rows); the two `PATH` lookups (platform-which,
both safe today, in separate code); small duplicates in rpc, command,
term and xtask (small-duplicates-2; `scripts::binary` lacks `.exe` on
Windows).

**Not taken:**

* Remove the frozen oracle of the window tests (suggestion 1). The
  oracle is frozen on purpose: it is an independent whole-document
  implementation the windowed view must agree with. Testing the live
  view in whole-document mode would test it against itself. It stays
  until windowing has been stable for a long time.
* The large decompositions (`view.rs`, `commands/doc.rs`, `Open`,
  `prompt.rs`, `selection.rs`, `sym.rs`) and the key-context
  reconciliation: real, but large and without a bug behind them; done
  piecewise when a story next works in those files (backlog,
  Internals).
* One language and extension table for source, highlight and fs:
  confirmed drift (`mts`, `hxx`, `ksh`, `mk` known to source only;
  `vue`, `nix`, `proto`, `tf` to fs only), with little effect on
  reading; backlog, before the next language is added.
* Performance items without a measurement (`nav.follow` parsing
  twice, `link_code`'s linear search, layout's `assemble`, the keymap
  lint, re-parsing the built-in themes): backlog, measured first.
* The error-mapping helper is already a backlog entry ("One
  file-access error helper").

