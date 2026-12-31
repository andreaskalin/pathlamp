# A job for an old text is always dropped and asked again

As a reader of files that change while I read
I want links, outlines, colours and drawings to be those of the text I see
so that nothing is missing or old after a quick change.

## Refinement

* **Why:** some 35 stories were about the order of jobs and events. Links, outlines, colours, formatting and lists each
  have a rule of their own for a job that runs when the text changes, and for one that failed.
* **One small part in the core** for a question about a document at a revision: at most one job for each document and thing asked for (links, outline); an ask
  for a newer revision is carried out when the old job has ended or been cancelled; an answer for an old revision is
  dropped; a job that failed is not started again by itself; whoever asks learns "made", "still at it" or "failed" in one
  look that starts nothing.
* **A question about a place** (a definition, references; the language servers of 0.5) may have several under way at
  once, each with its own job handle. It takes the other rules without that limit.
* This story makes it and moves two users to it, links and outlines, whose faults are the best known.

## Acceptance criteria

- [ ] The five rules above, by property tests with reloads, cancels, failures and ends in any order.
- [ ] Links and outlines use it, and their own rules are gone.
- [ ] `doc.links` and the outline answer a script as before.

## Execution notes

* **Crates:** pathlamp-core
* **Depends on:** nothing; not beside the place stories in the same files
* **Points:** 5. **Model:** opus (scheduling); a stress run
