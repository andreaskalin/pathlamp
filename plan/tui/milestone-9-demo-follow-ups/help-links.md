# From a key on the sheet to its entry in the reference

As a reader of the help
I want to get from a key on the key sheet to what the reference says
about it, and to find an entry in the reference by what the sheet
calls it
so that the sheet is a way into the reference and not a separate
page.

## Refinement

* Found on the tui 9 demo (2026-10-11). Andreas looked for the table
  of contents keys in the reference: a search for the sheet's label
  found nothing (the reference line holds the command's general
  description, "Opens the pane `name`…", not the label), `t` and `T`
  stand far apart (the order is case-sensitive), and nothing leads
  from the sheet to an entry. Decided by Andreas the same day, after
  an independent opinion by Fable; the five points below.
* **A link in a generated document can be followed (bug).**
  `nav.follow` says "a target in the current document moves within it
  without reloading", but for a document that is not a file (`help`,
  and the same for a results or a directory document) the target is
  refused as not existing, because existence is asked of the disk
  before the open document is looked at (`follow` and `resolve_link`
  in `crates/codeless-core/src/commands/nav.rs`). A target in the
  current document (`#slug`, `#L<n>`) is resolved against the current
  document whatever its kind. `doc.links check=true` then does not
  report such a link as broken. This is the command doing what its
  description says: no contract changes.
* **Each key on the sheet is a link to its entry in the reference**:
  `#L<n>`, the line of the entry, which the generator knows (build the
  reference first, then the sheet). The link's text is the key as
  today, a code span, so the sheet is not one cell wider: the vi sheet
  still fits 80x24. The primary way to follow one is a click, the
  second `f` (hints); `tab` walks about fifty links, accepted.
  Following is a jump: `q` returns to the sheet, a second `q` leaves
  the help (accepted by Andreas).
* **The reference line leads with the label** the sheet shows, when
  the command string has one: keys, label, command string, summary,
  origin. A search for what the sheet says then lands in the
  reference. The description stays the command's own; substituting
  the bound parameter values into it is not done (large, and the
  label says it).
* **The reference is ordered without regard to case**: by the key
  notation lower-cased, then by the notation itself, so `t`, `T` and
  `tab` stand together. Sorted in the help generator
  (`help::sections`), not in `keys.effective`, whose order scripts
  may read. The sheet's order (groups, then as written in
  `labels.toml`) does not change.
* **A section whose context falls through says so**: after the
  entries of a context other than the one everything falls through
  to, one line: the keys of [document](#document) work here too,
  unless bound above. `t` works in the toc pane because `toc` falls
  through to `document`; the entries stay under the context that
  binds them.
* Dropped: links from the sheet's group titles to sections (a section
  is a context, not a group; every group of the document sheet would
  point at the same place).
* Out of scope: generating the help once per `f1` instead of twice;
  a "reference only" flag in `labels.toml`.

* **As built:**
  * The target test is "the resolved path is the current document's
    path" (`in_document` in `commands/nav.rs`), not "the target starts
    with `#`": `[x](main.md#L3)` written in `main.md` also counts, as
    it did for a file. A directory document whose link names its own
    path no longer reloads the directory but moves within it.
  * No shipped generated document other than the help links to itself
    (a directory or results document links to files), so the
    "one other generated kind" criterion is covered by a unit test in
    `commands/nav.rs` on hand-built directory and results documents,
    not through the dispatcher.
  * The help is assembled by one pure function, `help::document`; the
    reference reports the line of each entry (`help::Reference`), the
    sheet takes a function from a row (its context and command string)
    to a line (`sheet::table`). The links do not change the height of
    the table, so the lines before the reference are counted with the
    table unlinked.
  * The fall-through line is derived from `Context::fallback`, so it
    follows the keymap if that changes.
  * Existing tests that pinned the old reference changed: the order
    and the label in `reference` and `sections` unit tests, the
    tui help tests that search for or match an entry's text, and the
    test that the help holds no link span (it now holds only links
    within itself).

## Acceptance criteria

- [x] `nav.follow` of a `#L<n>` link and of a `#slug` link in a help
      document moves within it (the location's path stays
      `help:keys`, the line is the target's), and `nav.back` returns
      to where the link was followed from. The same holds in one
      other generated kind (a directory or a results document) with
      a target in the current document.
- [x] `doc.links check=true` on the help reports no broken link.
- [x] For every row of the sheet, in the vi, emacs and less profile
      and from the `document` and the `toc` context, following the
      key's link puts the cursor on the reference line that holds
      that key and the row's label.
- [x] `view.render` of the vi sheet at 80x24 is, character for
      character, what it was before the keys were links.
- [x] Every reference entry of a labelled command string holds its
      label; a search for a label of the sheet has a match in the
      reference.
- [x] In every section of the reference the entries are in
      case-insensitive order of their first key; `keys.effective`
      returns what it returned before (order included).
- [x] The `toc`, `dir`, `results`, `select` and `help` sections end
      with the line about the keys of `document`, whose link can be
      followed; the `document` section has no such line, and neither
      have the contexts that fall through nowhere (`prompt`, `hints`,
      `ask`).
- [x] Property test: for any set of bindings and labels, every link
      of the generated help resolves to a line inside it, and the
      line a sheet key points at holds that key.

## Execution notes

* **Crates:** codeless-core (`commands/nav.rs`, `help.rs`,
  `help/sheet.rs`, `commands/help.rs`); codeless-keymap only to read
  a context's fallback.
* **Commands:** nav.follow, doc.links (fixed to their descriptions);
  help.open (its description gains the links and the label; the
  generated command reference is regenerated).
* **Depends on:** key-sheet, help-readable.
* **Model:** sonnet.
