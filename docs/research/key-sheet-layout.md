# The key sheet's layout

Findings from 2026-10-13, when Andreas looked at the help's first
screen and asked why some group titles look like column headings and
others like sub-sections. Nothing was built. This note records what
was found, so that the question need not be researched again.

## What is wrong

The key sheet is a markdown table: `sheet.rs` writes markdown text,
and `help.open` parses it with the ordinary markdown parser. A
markdown table must have a header row with a rule under it. So the
first group of each sheet column (Move, Search, Select in the vi
profile) lands in the header row and reads as a column heading, and
every later group in that column (Links & history, Panes, View,
Session) is a body row with an empty key cell and reads as a
sub-section. The hierarchy is an accident of the format.

```
       │ Move             │       │ Search            │        │ Select
───────┼──────────────────┼───────┼───────────────────┼────────┼────────────
 j     │ line down        │ /     │ search forward    │ v      │ cursor mode
 u     │ half page up     │       │ Links & history   │ W      │ toggle wrap
```

Letting all titles flow alike would save the rule row (three cells at
three columns) and remove the confusion. Each key on the sheet is a
link to its line in the reference below; that must keep working by
`tab`, `enter`, hints and the mouse.

## Routes

### A. A table without a header row

A flag on the table block of the document model (`header: bool`,
default true).

* Markdown cannot say it, so the flag would be set on the parsed
  document after the parse, or the help document built by hand; the
  delimiter line stays in the text.
* Code that takes row 0 for the header is in the layout's `table.rs`
  only: the count of header lines, the divider, and the record
  layout's labels. The viewer's record view, row numbering and
  selection only document "the header is row 0"; they read row
  indices from the layout.
* About 25 to 40 lines of product code. The cost is elsewhere: it
  changes the document model (the grammar in the architecture, the
  JSON schema, `doc.blocks`), it touches the layout's source mapping
  (the divider's range disappears), it needs layout tests at every
  shrink stage without a header, and the record view needs labels when
  there is no header.
* It keeps the table's bars and its shrink and wrap behaviour in a
  narrow terminal.

### B. Hand-built `line` blocks

Lines with space-padded columns and link spans, as result lists are
built.

* A `line` block with ordinary spans is laid out like a paragraph,
  whatever the document's kind: wrapped, never scrolled sideways.
  Spans can be bold and can be links, and `tab`, hints and the mouse
  work on them.
* A blocker that was not seen at first: following a link, listing
  links (which the hints use) and the breadcrumbs parse the document's
  text as markdown again, except for directories and result lists.
  Hand-built lines would not be found. It would need the help document
  assembled by hand with consistent offsets and an exception for the
  help kind: 40 to 60 lines, and the rule that the help is "ordinary
  markdown blocks" revised.

### C. A markdown paragraph with hard breaks

Stay in markdown: one paragraph, a hard break at each line end,
space-padded columns, titles in bold, keys as links as now.

* Checked with `codeless render`: spaces inside a line survive, each
  hard break starts a new line, leading spaces are stripped, a leading
  no-break space is kept. A row whose first cell is empty needs a
  no-break space in front.
* No change to the model, the layout or the link plumbing. The change
  is in the sheet's generator, the description of `help.open`, and the
  test helpers that take the sheet from a table block.
* The bars go; the result looks like the help of `less`. A blank row
  above each title is cheap here.
* Padding is computed in core from the display width of the content;
  the client still chooses the number of columns, so the rule that the
  core assumes no rows and columns holds. A user's key with a
  character of ambiguous width would misalign its own row by a cell.
* The risk: no shrink stage. The client picks the column count by a
  fixed width per column; a padded row wider than the area wraps at a
  space and misaligns. The vi sheet fits; long emacs chords (`ctrl-x
  ctrl-c`) may not. And a no-break space in generated text is found by
  a search.

### Ruled out

An empty header row (adds a row and keeps the rule), several small
tables side by side (the layout stacks blocks), lists (no side by
side), a layout hint set by the client for one block (the wrong layer).

## Opinions

* The orchestrator first leaned to A, then to B on seeing how far the
  header assumption was thought to spread; both leanings rested on
  claims the second opinion corrected (A is smaller than estimated, B
  has the link blocker).
* The second opinion (Fable) recommends C for the sheet: smallest,
  local, no contract change. Its strongest argument against itself:
  C gives up the table's shrink and wrap, which the layout does right
  today, for padding done in core. If the bars and the shrinking are
  wanted, do A with the flag set after the parse.
* On form, whichever route: put a title in the key column, where the
  row starts, not in the label column beside an empty cell; keep it
  bold.

## Tables without a header for delimited files

CSV and TSV files without a header line exist; today their first
record is taken for the header, which mislabels the record view.
The flag of route A is the right shape for them, but they need more:
a way to say that a file has no header (nothing detects it reliably:
an option, or an argument on the command line), column numbers as the
record view's labels, and the record view's row numbering. That is
work of its own, and route A paying for half of it is no reason to
choose A for the sheet.

## Not verified

Whether the emacs sheet stays aligned under route C at the widths the
client picks; the estimate for A was made by reading, not by trying.
