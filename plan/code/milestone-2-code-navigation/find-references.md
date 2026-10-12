# Find references

As a reader
I want every place a name is used, not just where it is defined
so that I can see how a function is actually called before I read its
body.

## Refinement

* **Rewritten 2026-10-12 (P50)**: references come from the scope
  tier's `reference` symbols (`variable.function` and the like, by the
  rule files), which the index and the open documents' stores already
  hold (`symbol-index`, `source-outline`).
* **`sym.references`**, layer 2: `name`, or a position, or nothing,
  resolved to a name exactly as `sym.definition` does (one function,
  shared). It is name matching on use sites with no scope or type
  checking, so a common name returns uses of unrelated definitions
  that share it: the documented ceiling of this tier, not a bug.
* The answer is a `results` document, always, made as `goto-definition`
  makes its: id `results:sym.references:<name>`, one `line` block per
  reference reading `path:line:col: ` and the line's text, with a link
  to the location, grouped by path (same file as the position first,
  then same directory, then the rest; within a file by position);
  it becomes the current document, a jump. Two references on one line
  (`f(g(), g())`) are two entries with distinct columns. Zero
  references give a document with one notice line (`no references to
  <name>`) and no links, not an error, so `enter` on nothing does
  nothing and `nav.back` leaves.
* Definitions are not references: the definition line of `dispatch`
  is not in the list unless it also calls `dispatch`.
* **No index yet**: as `sym.definition`, it starts `sym.index` when
  none exists and answers from the open documents; the document's
  notice line then says `(indexing)`, and the result says `complete:
  false`.
* **Keys** (proposed, P50): vi `g r`; emacs `R`, alias `alt-,`; less
  `T`, less's "previous tag" key, the pair of `t`. `labels.toml`:
  `"sym.references" = ["links", "references"]`.
* Out of scope: read against write references, references in files
  without a rule file (silently absent), cross-language references.

## Acceptance criteria

- [ ] On the indexed fixture project with three call sites of
      `dispatch` in two files, `codeless ctl sym.references
      name=dispatch` makes a `results` document current whose
      `doc.blocks` has three lines in the stated order, each with a
      link; `view.follow` on the second opens that file at the call's
      line and column; `nav.back` returns to the list.
- [ ] A line with `f(g(), g())` yields two entries for `g` with
      distinct columns; the definition line of `dispatch` is not among
      `dispatch`'s references.
- [ ] A name used nowhere gives a document with the notice line and no
      links; `doc.info` on it reports kind `results`; it is the
      current document.
- [ ] With the cursor on a call in the open fixture, `sym.references`
      with no parameters names it; on whitespace it is 1002
      `sym.no_identifier`.
- [ ] `codeless run sym.references name=dispatch` in a project with a
      cache returns the document's info and its lines (the result of
      a layer-2 jump in `run`, as `search.filter_lines` returns its).
- [ ] `keys.feed keys="g r"` in vi (and the emacs and less keys)
      dispatches `sym.references`; `keys.lint` passes.

## Execution notes

* **Crates:** codeless-core (`commands/sym.rs`), codeless-index
  (reference lookup), codeless-keymap (profiles, labels).
* **Commands:** sym.references (new).
* **Depends on:** goto-definition.
* **Model:** sonnet.
