# CSV and TSV as tables

As a reader
I want a CSV or TSV file opened as a document containing one table
so that I can browse delimited data with the same tools I use for
markdown tables.

## Refinement

* A delimited file is a document of kind `table`
  (`docs/architecture.md`, document kinds) whose only content is one
  `table` block, the same block type markdown tables use. Layout, the
  wide-table cascade and the record view therefore apply unchanged.
* Built by `codeless-source`, the crate for files that are not
  markdown. It does not pass through the markdown parser.
* Parsing uses the `csv` crate (Unlicense OR MIT; the crate markless
  uses, `research/markless.md` section 2). The dependency is recorded
  in `THIRD-PARTY.md`.
* Delimiter chosen by extension: `.csv` selects comma, `.tsv` selects
  tab. The first row becomes the table's header row.
* Rows with fewer fields than the header are padded with empty cells;
  rows with more extend the table by unnamed columns. No row is
  dropped.
* Malformed quoting (an unterminated quote) does not panic; the file
  still parses into a table block.
* Out of scope: sniffing a delimiter from file content when the
  extension is missing or wrong.

## Acceptance criteria

- [ ] `codeless run doc.parse path=data.csv` returns a document of
      kind `table` containing exactly one table block, with rows and columns matching its comma-separated
      fields.
- [ ] A `.tsv` file parses using tab as the delimiter.
- [ ] The first row becomes the table's header row.
- [ ] A quoted field containing a comma (`"a,b"`) parses as one
      field, not two.
- [ ] Malformed quoting in a CSV file does not panic; the file still
      parses into a table block.

## Execution notes

* **Crates:** codeless-source, codeless-model.
* **Commands:** doc.parse (kind `table`).
* **Depends on:** source-documents, markdown/milestone-3.
* **Model:** sonnet.
