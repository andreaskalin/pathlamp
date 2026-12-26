# A send to tmux that is stopped leaves no text in a tmux buffer

As a reader who sends code to an agent
I want what I send to be nowhere else afterwards
so that it cannot be pasted by accident, or read, later.

## Refinement

* **Found 2026-12-26** by reading, in the review of send-picks-the-pane; older. A send loads the text
  into a tmux buffer of its own, pastes it, and deletes the buffer, also when the paste fails. When the
  job is cancelled, or its ten seconds are over, between the two calls, the delete is not run and the
  buffer stays.
* Settled: the buffer is deleted then too, by a call with a short limit of its own.

## Acceptance criteria

- [ ] With a fake tmux that hangs in `paste-buffer`, the time limit and `job.cancel` are each followed
      by a `delete-buffer` of that buffer, once.
- [ ] A send that succeeds, and one whose paste fails, make the calls they make now.

## Execution notes

* **Crates:** pathlamp-core, perhaps pathlamp-ext. **Split roles** (P100). After send-picks-the-pane.
* **Points:** 1. **Model:** sonnet, both.
