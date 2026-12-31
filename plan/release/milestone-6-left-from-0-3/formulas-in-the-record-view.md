# The record view draws formulas

As a reader looking at one row of a table as a record
I want its formulas drawn as in the table
so that I do not have to read their source there.

## Refinement

* **Found 2026-12-28** by the review of room-in-a-line; from the backlog 2026-12-31 (P136).
* **Today:** a row shown as a record (`layout_record`) gets no drawings from the viewer, so its formulas are
  their source, while the table shows them drawn. The layout can place them already; the viewer's record
  view has to ask for them, and to place, select and search them.
* Near it: record-view-scroll in this milestone changes the same view, and goes first.

## Acceptance criteria

- [ ] A formula that is drawn in the table is drawn in the record view, and is source where the table shows source.
- [ ] Selecting, copying and searching in a record with a drawn formula give what they give in the table.
- [ ] A drawing that comes after the record is shown takes its place without moving the cursor.

## Execution notes

* **Crates:** pathlamp-tui. **Depends on:** markdown/milestone-6, record-view-scroll.
* **Points:** 3, an estimate made without reading the code. **Model:** sonnet.
