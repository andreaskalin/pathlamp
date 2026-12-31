# Colours use the same way to ask for a job

As a maintainer
I want no second set of rules for when a job is out of date
so that a new kind of job cannot bring the old faults back.

## Refinement

* After jobs-are-asked-in-one-way. Which users fit is seen then; one that does not is named with the reason. It is split
  if it proves over 8 points.

## Acceptance criteria

The criteria that hold are those under "Adjusted" below.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui
* **Depends on:** jobs-are-asked-in-one-way
* **Points:** 5. **Model:** opus (scheduling); a stress run

## Adjusted (2026-12-31)

The table of users in jobs-are-asked-in-one-way (a job for an old text is dropped and asked again) says which fit.

**Wrong or missing in the story**

* **Drawings and the lists that fill themselves do not fit**, though the title names them. Drawings are kept by their text
  over a reload, and run up to four at once. The lists start no job. `doc.read` and `sym.index` do not fit either.
* **Changed lines (`git.marks`) fit and are not named.**
* **The outline of source comes here**, with the colours that make it.
* **The colours need one thing more:** a job is also started anew for the same revision, when the reader scrolls far or the
  rules change (`set_rules`, `highlight.rs:266`). That is `restart` with another version, not a failure. Their lock (`live`,
  126) stays: it keeps chunks of a stopped job from being sent, which the table does not do.
* The viewer decides on its own in `tokens.rs` (`Held.wants`) and `format.rs` (`refresh`, `follow_auto`) when to ask again.
  These use the one look.

**Split** (over 5 as it stands)

1. **colours-ask-the-same-way, 5 points:** `doc.highlight` with the outline of source.
   - [ ] Colours and the outline of source use the one part; `first_ask` is gone.
   - [ ] A far scroll and a change of the rules start a new job for the same text; a failed job is not started again by an
         outline or a frame.
   - [ ] No chunk of a stopped job reaches the viewer, by a test that holds the job between two chunks.
   - [ ] The time to the first colours is as before, by the budget tests of today.
2. **formatting-and-marks-ask-the-same-way, 3 points:** `doc.format` and `git.marks`.
   - [ ] Both use the one part. `=` and a change of an option start a failed formatting again; nothing else does.
   - [ ] Drawings, reading, the index and the lists have a comment where their rule is, why they do not use the part.

For both:

- [ ] The tests that change wait for an event, not for the clock. Those of today with a sleep or a time limit are, among
      others, `format_large_job.rs`, `git_marks.rs`, `outline_reload_guards.rs` and `outline_without_colour*.rs` in
      `crates/pathlamp-tui/tests/`, and `format_job.rs`, `outline_without_colour.rs` in `crates/pathlamp-core/tests/`. A limit that
      only ends a test that hangs may stay.
- [ ] No command answers otherwise than before.

**Files:** core: `highlight.rs`, `format.rs`, `commands/{sym,config,doc,git_marks}.rs`; viewer: `tokens.rs`, `format.rs`, `marks.rs`,
`toc.rs`.
**Roles:** one implementer each, an opus reviewer, a stress run each (scheduling).
**Order:** after jobs-are-asked-in-one-way, one after the other (both change `commands/doc.rs`). Not beside the place stories
or what-each-action-ends in the viewer's part.
