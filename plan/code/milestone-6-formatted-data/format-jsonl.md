# JSON Lines, one record at a time



## Refinement

As a reader of a JSON Lines log
I want each record formatted on its own
so that a log of events reads as a list of objects.

## Acceptance criteria

* `.jsonl` / `.ndjson` (and a file whose lines each parse as JSON):
  each line is formatted on its own, records separated by a blank line;
  a line that does not parse is shown as it is, marked.

## Execution notes

* **Depends on:** - [ ] A JSON Lines file shows each record indented, mapped to its line;
      a broken line shows as written with a mark.
* **Points:** 2.
* **Split roles:** no.
* **Model:** sonnet.
