# A request that searches does not hold the viewer: the design

Split on 2027-01-01 into six stories; this file has what they share. It was one story of 5 points in release 5
until a design of 2026-12-31, made by reading `main` at 5bf529a2a, found it to be some 23. Times marked (M) are measurements that
older stories recorded; nothing was measured for this.

| | Story | Points | Leaves `main` fit to ship |
|---|---|---|---|
| A | filter-beside-the-loop (release 5, 0.3): `&` and `:search.filter_lines` | 3 | yes; no contract change |
| B | request-waits-beside-the-loop: a single request that searches the open document; SIGTERM of `serve` | 5 | yes: arrays, feeds and lines wait on the loop as today |
| B2 | file-searches-beside-the-loop: `text.search` and `search.filter_lines` over the socket | 5 | yes |
| C | arrays-and-lines-go-on: arrays, and the lines of user commands and hooks | 5 | yes |
| D | fed-keys-go-on: `keys.feed` | 3 | yes |
| E | pattern-at-start-after-the-file: `pathlamp +/pattern` | 2 | yes |

Order: A, B, then B2, C and E in any order, D after C.

**Why not in 0.3** (Andreas, 2027-01-01): 0.2.2 holds in the same way for requests, and it takes an unusual pattern on an
unusual file. Only `&` in the less profile is new in 0.3, and no key gets out of that freeze, so A stays there.

The design before it, for keys: [search-does-not-freeze](../milestone-2-packaging/search-does-not-freeze.md).

How long a reader can be held (release builds):

| Text, pattern | Time |
|---|---|
| 10 MB log, `needle`; `\w+`; `.` (all matches) | 1 ms; 0.1 s; 0.47 s (M) |
| 10 MB, `(.{0,300}foo){3}` | 1.6 to 2.6 s (M) |
| one line of 1 MB, `name.*zzz\|v`, all matches | 16.8 s (M); four times that for twice the length, so half an hour for 10 MB (computed) |
| one line of 1 MB, `name.*zzz\|` | "hours", says the test in `serve.rs` |

There is no limit on the size of an open document that I found. A pattern has no limit but the engine's on its compiled size
(an error), and the line's 1 MiB. So: ordinary patterns, no freeze; minified files with `.*` and an alternative, minutes to hours.

## 1. What held the loop on 2026-12-31

A request is run with `Patience::Script` (`Session::as_script`, called by `wire::handle_line`). `Open::need` then gives
`Wait::Answer`, and `Searcher::ask` waits in `Shared::wait(None)` on the condition variable, without a limit
(`crates/pathlamp-core/src/searcher.rs`). The matching is on a worker, but the loop sleeps until it is done.

| Way in | Where it holds | Held by |
|---|---|---|
| One request on a socket | `Runtime::apply_now`, `Event::Line` -> `wire::handle_line` -> `as_script` (`runtime.rs`, `wire.rs`) | `search.start`, `update`, `accept`, `next`, `prev`, `matches`, `view.column`, `prompt.accept`: the wait. `text.search`, `search.filter_lines`: found on the loop itself, no worker |
| An array | the same; `handle_message` runs all of it in one turn | the sum of its commands |
| `keys.feed` | its handler sets `Patience::Script` (`commands/keys.rs`) and runs every key in one call | also when it is itself run by a key |
| Lines of a user command | `Lines::go_on` in `commands/user_output.rs`, `Patience::Script`, run by `jobs::follow_up` | as a request |
| A hook | the same `Lines::go_on`, wrapped by `attributed` in `commands/hooks.rs` | as above. Starting the hook's program holds nothing |
| `pathlamp +/pattern` | `place` in `crates/pathlamp/src/viewer.rs`: `search.start` by `Session::dispatch`, `Patience::Command`, which also waits without a limit | before the first frame, and before `lifecycle::enter`: ctrl-c still ends it |
| The reader's `&`, Enter | `prompt.accept` is in `PUT_BACK`, but `prompt/search.rs::filter_lines` -> `commands/search.rs::filter_lines` calls `matching_lines` on the loop | **a key of 0.3 that could hold the viewer**: filter-beside-the-loop. `filter_fault` compiles the pattern there too, when the directory pane is shown |
| `:search.filter_lines ...`, `:text.search ...` | the same functions | as `&`; 0.2.2 too |
| `run`, `run --batch` | `Session::dispatch` / `handle_line_waiting`. `term_commands::session` sets no wait: found on the spot | nobody else is served, and the signals end the process (`before_an_end_by`). **Nothing to do** |
| `serve --headless`, SIGTERM | the signal thread posts `session.close` as an event (`serve.rs::run`); a held loop never takes it | still true. SIGINT, SIGHUP and SIGQUIT end it. The viewer has a signal thread that ends it whatever the loop does |

While the viewer is held no key works, `q` and ctrl-c neither (raw mode): only a signal from another terminal ends it.

Two tests are written already, taken out of a branch of keys-never-wait-for-a-search: `git show
23dee474:crates/pathlamp-tui/tests/search_held_changes.rs`. They use `Event::Command` with a reply, so that event must wait too, not only
`Event::Line`. `Lines` can already stop and go on (`jobs::Step::Waits`, for large files).

## 2. The design

### 2.1 Why not as `job.wait`

`job.wait` works on the connection's thread because a job has a number, a state in a table and an event at its end, and because it
changes nothing. A search has none of these, and it moves the cursor when it is done. The thread would have to ask the loop again and
again; what ended it (a move, another search) is known in the loop only; and arrays, `keys.feed` and user lines are not on
that thread. A handle for scripts was turned down in search-does-not-freeze.

**Instead: what a key does already.** A key's command that has no answer is *put back* (`is_put_back`): it changed nothing,
the loop keeps it and runs it again when the worker has woken the loop. A request does the same, and the loop
keeps its `reply` sender. The connection's thread sits in `response.recv()` meanwhile, as it does today. So the order for one
client is kept without any work: its next line is not read before the answer is written.

### 2.2 What is kept, and where

In `Runtime` (`runtime.rs`), beside `behind`:

    /// The requests that wait for the search worker, the oldest first.
    waiting: VecDeque<Waiting>,

    struct Waiting { what: Request, reply: Reply, since: Stand }
    enum Reply { Line(Sender<String>), Command(Sender<Result<Value, Error>>) }

`Stand` exists (generation, cursor, prompt). It gets the count of searches begun, typed or ended (below).

* **Patience is a parameter.** Under `wire::handle_line`, which stays, a function is given the patience and returns
  `Handled::Done(Option<String>)` or `Handled::PutBack`. `run --batch` passes `Script`, the loop passes the new
  `Patience::Request`. That one is as `Key` (`Wait::Turn`, put back), for the commands in `PUT_BACK` only; every other
  command of a request keeps `Script`. The list and the choice go to one function, used by `run_fed` and by the wire.
* **An event without a reply** (the watcher's `doc.reload`, `session.close` of SIGTERM) never waits.
* **When it is run again:** when the worker's answer was collected, or when its question is no longer the one asked (a
  reload). Not in every turn: each `ask` may use what is left of the 8 ms, and each key of the reader would pay that.
* **A text that grows:** a request takes the answer in the text there was, as a key does (`ask`, not `ask_anew`), or a
  document that grows would never let it end. Positions are the same in both texts (`TextStore::extends`).

### 2.3 Order, and what ends a wait

`Searcher` has one question at a time, and the session has one cursor and one search. So:

* **At most one request that steers waits** (`start`, `update`, `accept`, `next`, `prev`, `view.column`, `prompt.accept`).
  Another one that comes ends it: the newest wins, as for typed patterns.
* **`search.matches` only reads.** It waits for its turn behind what waits, and ends nothing. (If it asked at once, it and
  the other would give up each other's question for ever.)
* **The reader goes first.** A key that waits is not ended by a request that begins to wait: the request waits behind it. A
  search by key (`/`, a typed character, `n`) ends a request that steers.
* Everything else runs at once, between any two clients: replies come in the order the commands end.

| Meanwhile | The request that waits |
|---|---|
| another search that steers, `search.abort`, `prompt.abort` of `/` | 1005 `search.superseded` |
| the location or the view is moved, by a key, the mouse or a client | 1005 `search.superseded`; the move stands. `search.matches`: only when another document became current |
| its document is closed | 1001 `search.document_closed`, at once |
| a reload with other text | it is searched again in the new text |
| a reload that only adds text | goes on; the answer is of the text there was |
| `search.clear`, a command that only reads, a resize | goes on |
| its client hangs up | goes on to its end, as today: the thread does not read while it waits. Another search ends it |
| a job is cancelled | no matter to a request. A user command's job: what is left of its lines is dropped (`run_step` does it today) |
| the session ends | 1005 `session.closed`, before the loop returns; `Server::shutdown` then writes it. A stuck worker is not waited for |

A move by the search itself (a typed pattern that settles, `Open::follow_search`) is no move by another. `follow_search`
already corrects `awaited` for that; it must correct the request's count as well. **So the count lives in `Open`, not in
`Runtime`.** This is where I expect the first bug.

What ends a request must be looked at **before** it is run again: after an abort `search.update` would else answer 1002.

### 2.4 Commands in several steps (story C, D)

An array, `keys.feed` and user lines have changed things when they stop, so they cannot be run again from the start.

* **An array:** `wire` keeps `{left, responses}` and goes on. Each command counts as a request of its own: one that is ended by
  a move is 1005 and the next runs. The array is answered once, whole.
* **User lines and hooks:** `Step::Waits { on: u64, .. }` gets `on: On::Job(u64) | On::Search`. An ended line is recorded as
  failed and the next one runs, as today for any error.
* **`keys.feed`:** its handler is a command like others and can run inside a key, a line or another `keys.feed`. What it has left
  (keys, resolutions, `dispatched`) goes in a stack in `KeysState`, taken up when the same call is run again. When its wait is
  ended, **the keys left are dropped**, as for keys typed: they were meant for another place. `dispatched` ends with the
  one that got the error.
* A reader's keys can come between the keys of a feed. `resolver.pending` is then shared: a fed `g` and a typed `g` make `g g`.
  A feed only stops where a command ran, so with nothing pending of its own: harmless, but test it.

### 2.5 `text.search` and `search.filter_lines` over the socket (story B2)

They read a file, and **a file that is not open is read again on each run**: the text is another one, the question another one,
and the request would wait for ever. So the text is kept with the request (`Kept`, lent to `Open` while it runs). They
belong to no search of the session, so nothing ends them but `search.document_closed` for a file by its open document, and the
end of the session. Each has a worker of its own, not the session's one slot. **Limit: 4 at once** over all clients, as
`MAX_WORKERS`; more wait in their order. No other limit is needed: a connection has at most one line in the loop, of at most 1 MiB.

### 2.6 What still takes time on the loop afterwards

`text.search` and `search.matches` of `.` in 10 MB: some 10 million matches made into JSON on the loop. Not measured;
**guess**: seconds and gigabytes. The worker does not cure that, a limit does (search-matches-limit, milestone 6; `text.search`
has no such story). Same for the list that `search.filter_lines` makes (`results_document`, then the layout).

## 3. The contract, a proposal

Nothing of this is in `docs/` yet: the orchestrator puts B's text in with B, and the sentences marked [C] and
[B2] with those stories, so that the contract is never ahead of the code.

**`docs/architecture.md`, "Process model", in place of the last sentence of "A search in the open document"** ("A request over the
socket gets the finished answer, and the loop waits for it."):

> A request over the socket gets the finished answer too, and never a handle: the loop keeps the request and its reply until
> the answer is there, and serves the keys and the other clients meanwhile. [C] So do an array of requests, the keys of
> `keys.feed` and the lines of a user command or a hook, which go on where they stopped. A session without a loop (`pathlamp
> run`) waits where it is.

**`docs/command-api.md`, "Wire protocol", after "... the view's part included."**:

> A command that has to wait for a search (`search.start`, `update`, `accept`, `next`, `prev`, `matches`; [B2] `text.search`,
> `search.filter_lines`) is answered when the search is done, and other clients and the reader's keys are served
> meanwhile. The requests of one connection are still answered in their order; between connections a later request may be
> answered first. [C] In an array, in `keys.feed` and in the lines of a user command, the commands after it wait with it, and what
> other clients do can come in between.
> A search that waits is ended by whatever steers the session after it: another search, `search.abort`, or a move of the
> cursor or the view, by a client or by the reader. It then changes nothing and is error 1005 `search.superseded`; send it
> again if it is still wanted. When its document is closed it is 1001 `search.document_closed`, and when the session ends
> 1005 `session.closed`. `search.matches` steers nothing: it waits for its turn, and is ended only when another document
> becomes current. [C] The keys of a `keys.feed` after a command that was ended are not run.

**The same file, error 1005:** "Cancelled, timed out, or overtaken by another command (`search.superseded`). A git that ..."

**`docs/command-signatures.md`**, added to the third column (the result):

| Row | Text |
|---|---|
| `search.start` | "; over a socket 1005 `search.superseded` when another search, an abort or a move ends it before its match is known (`command-api.md`, Wire protocol)" |
| `search.update`; `search.accept`, `search.abort`; `search.next`, `search.prev` | "; 1005 as `search.start` (not `search.abort`)" |
| `search.matches` | "; over a socket it waits for a search before it, and is 1005 `search.superseded` when another document becomes current meanwhile" |
| [B2] `text.search`, `search.filter_lines` | "; over a socket others are served while it searches; four such searches run at once, and further ones wait" |
| [C] `keys.feed` | "; when a command it runs is ended with 1005 `search.superseded`, the keys after it are not run" |

`job.wait` does not change.

**`docs/decisions.md`:** do not rewrite P19, it is right as it stands; a row of its own (P148 below stands for the next free number), and in P19
after "never in the main loop": "(a search that a request waits for is kept by the loop instead: P148)".

> | P148 | How a request waits for a search (2026-12-31) without holding the viewer | **The loop keeps the request and its reply,
> and runs it again when the search worker has answered**, as it does with a key; nobody gets a handle. The newest that steers wins:
> another search, an abort or a move ends the one that waits with 1005 `search.superseded`; the reader's keys go before requests.
> Not on the connection's thread as `job.wait` (P19): only the loop knows what has overtaken a search |

**What a present script notices.** One client alone: nothing, but that a slow search no longer stops others. Two
clients, or a script beside a reader: a search that takes over 8 ms can be 1005 where it was always answered, and the reader may
have moved between two commands of an array. A script that does `search.start` and then `search.accept` as two lines could be
overtaken between them before this, too. `ctl` exits 1 on the new error.

## 4. Tests to write first

All in `crates/pathlamp-tui/tests` with `search_held_common` unless said. Certain without sleeps: the gate holds the worker
until the test opens it, `wait_arrived` says that the search is there, and `Gate::check` fails a loop that waited (20 s
limit). "Not answered" is `try_recv` after a whole turn.

**B**
1. The two of 23dee474: closed is `search.document_closed`, moved is 1005, both with the search still held.
2. While a request is held: a key moves the cursor and is drawn; another client's `session.info` is answered.
3. Each row of the table in 2.3, one test; the reader's `/` and `n` against a request, and a request against a key that waits.
4. A second `search.next` ends the first; `search.matches` ends nothing and is answered after it.
5. A typed pattern that settles does not end a request that waits for it (`search.accept` by a client after typed keys).
6. A growing document: the request is answered although a line is added before each turn.
7. `session.close` while one waits: it is answered 1005, and the loop ends.
8. A property test: two clients and a reader, random commands, reloads, moves and gate. Every request gets exactly one answer; one that is not
   1005 or `document_closed` leaves the state of a model that runs the same commands in the order they were answered.
9. Binary (`serve.rs`): SIGTERM with `search.start name.*zzz|` stuck ends with status 0. No sleep: a second connection's
   `rpc.ping` is sent after it; its answer shows that the loop is free.

**B2:** a held `text.search` lets others in; it is not ended by a move; a fifth is answered after one of four; a file changed on disk
meanwhile gives the answer of the text that was read. **C:** an array held in the middle, with another client's command between; the lines of a
command and of a hook; `job.cancel` meanwhile; the hook does not run for its own action. **D:** a feed held at Enter; nested in a key; ended by a
move, its rest is not run. **E:** the first frame is there while the search is held; no match gives the message.

**Old tests that change.** `search_held_requests.rs`: its comments ("the turn waits for it") and, for B, nothing else: its helper
allows both. `requests_in_flight_at_session_close...` in `serve.rs`: should hold as it is. Tests in `pathlamp-core` and
`pathlamp-tui` call `wire::handle_line`: keep it, as the one that waits, and give the loop a function beside it.

**Stress before each merge of B to D:** pinned to one CPU and free, the property test with many cases, and `serve` with 30 connections
that search, move, close and hang up at random. It must hold: no request without an answer, no reply on the wrong connection, at most 4 (B2: 8) workers,
the end within a second of SIGTERM, no growth of memory when clients hang up.

## 5. Risks

* The move that is the search's own is taken for another's (2.3): that was the fault the property test found in
  keys-never-wait-for-a-search. Two waiters now share the mechanism.
* A client that hangs up leaves its search in place until another ends it, and `search.matches` of others waits behind it. Seeing a hang-up needs
  another way to read in `pathlamp-rpc`; I would not build it now.
* The marks of rows newly on the screen are not drawn while a request's search runs, since what is drawn asks last (`has_more_urgent`).
* A reader who holds `j` ends an agent's slow search every time. That is what "the reader first" means.

## To settle before B is dispatched (the orchestrator)

| Question | Proposed |
|---|---|
| Does the reader's own movement end an agent's slow search? | Yes; else the cursor is pulled away under the reader's hand |
| Of two scripts that search, is the older ended or does the newer wait? | Ended; a stuck search would else lock out every other script |
| What becomes of the rest of an array after a 1005? | It runs, as single requests would. Of a `keys.feed`: it does not, as for typed keys |
| A new kind `session.closed` (1005), or no answer as for `job.wait`? | The kind: a script can tell it from a crash |
