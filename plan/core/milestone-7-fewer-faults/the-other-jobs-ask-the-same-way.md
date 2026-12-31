# Colours, formatting, drawings and lists use the same way

As a maintainer
I want no second set of rules for when a job is out of date
so that a new kind of job cannot bring the old faults back.

## Refinement

* After jobs-are-asked-in-one-way. Which users fit is seen then; one that does not is named with the reason. It is split
  if it proves over 8 points.

## Acceptance criteria

- [ ] Highlighting, formatting, drawings and the lists that fill themselves use the one part, or it is noted why not.
- [ ] The timing tests among those that change wait for an event and not for the clock.
- [ ] No command answers otherwise than before.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui
* **Depends on:** jobs-are-asked-in-one-way
* **Points:** 5. **Model:** opus (scheduling); a stress run
