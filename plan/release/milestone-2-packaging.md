# Milestone 2 — Packaging

Goal: install pathlamp with one command on the owner's actual
platforms — Ubuntu, Arch and macOS — and let it be dropped onto a
fresh remote host as a single static binary with no dependencies to
install first.

Phase: 4
Depends on: release/milestone-1.

Demo: `cargo install pathlamp`; an Arch package; a Debian package; a
static binary copied to a fresh remote host runs.

⚠️ Andreas: `pathlamp` and the nineteen `pathlamp-*` library crate
names were free on crates.io on 2026-10-13. There is no reservation:
the names are taken by publishing the workspace, which needs his
crates.io account (login is by GitHub account; the private one), a
token for the first publish, and about 45 minutes of his time plus
two and a half hours of rate-limited waiting
([Publishing 0.1.0](milestone-2-packaging/crate-publish.md)).

⚠️ Andreas: publishing to the AUR and a Homebrew tap needs his
accounts.

Review findings and other working notes are in
[notes](milestone-2-packaging/notes.md).

## Design notes (apply to all stories)

* `cargo-dist` builds the release artifacts; `cargo-zigbuild` handles
  cross compilation. `cross` is treated as stale — its last release
  was 2023-02 — so it is not used. (Adjusted 2026-11-01: `cargo-dist`
  runs on GitHub Actions only, so `cargo xtask release` drives
  `cargo-zigbuild` instead; see release-builds.)
* Targets: Linux x86_64 and aarch64, both glibc and static musl; macOS
  aarch64. This matches the platform table in `docs/architecture.md`
  ("First-class, tested in CI").
* Every artifact ships with a checksum.

## Stories

Bugs, fixed before publishing (Andreas, 2026-10-17: bugs are fixed
before the release; moved from the backlog):

* [x] [Test binaries that crash](milestone-2-packaging/test-crashes.md) — 5 pts
* [x] [Symbols in a results list use the right project](milestone-2-packaging/results-root.md) — 2 pts
* [x] [Two layout properties that give up at high case counts](milestone-2-packaging/property-rejects.md) — 2 pts
* [x] [`g d` asks again once the index is built](milestone-2-packaging/reask-not-made.md) — 3 pts (from code 2's demo, reproduced 2026-10-18)
* [x] [Two sessions starting at once from a stale socket](milestone-2-packaging/socket-start.md) — 3 pts (external review, 2026-10-19)
* [x] [Unsubscribed event forwarders end](milestone-2-packaging/event-forwarders.md) — 3 pts (external review, 2026-10-19)
* [x] [`job.wait` asks again when its event may be lost](milestone-2-packaging/job-wait-status.md) — 2 pts (external review, 2026-10-19)
* [x] [Shutdown never hangs when the socket file was replaced](milestone-2-packaging/shutdown-wake.md) — 3 pts (second external review, 2026-10-19)

The four of 2026-10-19 are concurrency bugs external reviews found
and reproduced with stress programs: the first three by one review,
the fourth by a second review the same day, confirmed in the code.
None leads to a crash (the first review found no path to a SIGSEGV;
the crashes are most likely a faulty processor core, not proven by
Intel's diagnostic tool or OCCT, see
[Test binaries that crash](milestone-2-packaging/test-crashes.md)).
Socket start and event forwarders are split roles and can run beside
each other; `job.wait` comes after event forwarders, since both edit
pathlamp-rpc; shutdown wake comes last, after socket start (both edit
`ipc.rs`) and after the two pathlamp-rpc stories.

From use (2026-10-25):

* [x] [Viewer options before a subcommand are refused](milestone-2-packaging/session-before-ctl.md) — 1 pt

From the backlog, fixed before 0.3 (Andreas, 2026-10-30: bugs are not
backlog items):

* [x] [Say when a file cannot be watched](milestone-2-packaging/watch-failure-shown.md) — 2 pts
* [x] [`doc.text` takes an open document's id](milestone-2-packaging/doc-text-results-id.md) — 1 pt
* [x] [The flaky file-finder test](milestone-2-packaging/file-finder-flaky.md) — 2 pts
* [x] [The flaky alternate-screen tests](milestone-2-packaging/alternate-screen-flaky.md) — 1 pt
* [x] [`view.info` without a cursor](milestone-2-packaging/view-info-cursor.md) — 2 pts
* [x] [The flaky pause test](milestone-2-packaging/pause-test-flaky.md) — 1 pt (found 2026-10-31)
* [x] [Tree-sitter by default](milestone-2-packaging/tree-sitter-default.md) — 3 pts (Andreas, 2026-10-31; P81)
* [x] [The tree-sitter test that crashes](milestone-2-packaging/tree-sitter-segfault.md) — 3 pts (found 2026-11-03)
* [x] [The flaky reload-window test](milestone-2-packaging/reload-window-flaky.md) — 1 pt (found 2026-11-03)
* [x] [The Windows opener runs what a file name says](milestone-2-packaging/windows-opener.md) — 3 pts (found 2026-11-04; P83)
* [x] [The tests read the reader's own configuration](milestone-2-packaging/tests-read-user-config.md) — 3 pts (found 2026-11-14)
* [x] [A place at the top of a rewritten file is lost](milestone-2-packaging/reanchor-snippet-line.md) — 2 pts (found 2026-11-14, markdown 5 demo)
* [x] [Down from the first row skips two rows](milestone-2-packaging/scroll-skips-rows.md) — 2 pts (found 2026-11-14, markdown 5 demo)
* [x] [The status line names the line the reader went to](milestone-2-packaging/cursor-line-of-row.md) — 2 pts (found 2026-11-14, ext 2 demo)
* [x] [The editor without `$EDITOR`](milestone-2-packaging/editor-fallback.md) — 2 pts (found 2026-11-14, ext 2 demo; P84)
* [x] [The Windows opener runs what a file's type says](milestone-2-packaging/windows-open-executables.md) — 2 pts (found 2026-11-14; P85)
* [x] [Property tests that fail once in a red run](milestone-2-packaging/window-property-flaky.md) — 3 pts (found 2026-11-15)
* [x] [What pathlamp keeps is private to the reader](milestone-2-packaging/private-state-files.md) — 2 pts (found 2026-11-15, security review)
* [x] [A huge file does not exhaust memory in a tree search](milestone-2-packaging/tree-search-file-size.md) — 3 pts (found 2026-11-15, security review; P86: stream, skip over 8 MiB)
* [x] [One copy of the run sanitising and of the listing error](milestone-2-packaging/share-duplicates.md) — 1 pt (cleanup, 2026-11-15)
* [x] [The flaky xtask docs test](milestone-2-packaging/docs-test-busy.md) — 1 pt (found 2026-11-15)
* [x] [Text a reader cannot see is shown](milestone-2-packaging/hidden-tag-characters.md) — 1 pt (found 2026-11-15, ext 3 re-check; P86)
* [x] [The tests' homes do not pile up](milestone-2-packaging/test-homes-removed.md) — 1 pt (cleanup, 2026-11-15)
* [x] [clippy for Windows passes](milestone-2-packaging/windows-clippy-drop.md) — 1 pt (cleanup, 2026-11-15)
* [x] [A project search covers the ignored folder I am reading in](milestone-2-packaging/search-reading-place.md) — 2 pts (Andreas, 2026-11-15)
* [x] [A key that opens the project search with its scope set](milestone-2-packaging/project-prompt-presets.md) — 3 pts (2 before `fs.root`, 2026-12-05) (Andreas, 2026-11-15)
* [x] [The key sheet shows every group](milestone-2-packaging/help-sheet-whole.md) — 1 pt (found 2026-12-05 by mark-keys; P88)
* [x] [Marks have keys in the vi and emacs profiles](milestone-2-packaging/mark-keys.md) — 1 pt (Andreas, 2026-12-05; P87)
* [x] [A key with a backtick reads right in the key reference](milestone-2-packaging/keys-doc-backtick.md) — 1 pt (found 2026-12-05 by mark-keys)
* [x] [A key runs the same after-steps as a command](milestone-2-packaging/key-turn-settle.md) — 2 pts (refactoring review, 2026-12-05)
* [x] [A table's borders measured as the rest of the line](milestone-2-packaging/table-ambiguous-width.md) — 1 pt (refactoring review, 2026-12-05)
* [x] [A large paste does not stall the viewer](milestone-2-packaging/paste-scan-linear.md) — 2 pts (refactoring review, 2026-12-05)
* [x] [One rule for text shown on one row](milestone-2-packaging/sanitise-line.md) — 3 pts (refactoring review, 2026-12-05)
* [x] [Copied text holds no hidden tag characters](milestone-2-packaging/yank-tag-characters.md) — 1 pt (found 2026-12-05 by sanitise-line)
* [x] [One way to find a program on PATH](milestone-2-packaging/platform-which.md) — 2 pts (cleanup, refactoring review, 2026-12-05)
* [x] [Small duplicates, second round](milestone-2-packaging/small-duplicates-2.md) — 2 pts (cleanup, refactoring review, 2026-12-05)
* [x] [The tree watcher's window tests do not race the clock](milestone-2-packaging/tree-watch-window-flaky.md) — 2 pts (found 2026-12-05)
* [x] [The test homes' clean-up test does not race other tests](milestone-2-packaging/hostile-home-finish-flaky.md) — 1 pt (found 2026-12-05)
* [x] [The hook recipe's tests do not race the script's early exit](milestone-2-packaging/follow-recipe-broken-pipe.md) — 1 pt (found 2026-12-05)
* [x] [The reload-watch debounce test does not race the clock](milestone-2-packaging/reload-watch-rapid-flaky.md) — 2 pts (found 2026-12-05)
* [x] [The status line says why more definitions may come](milestone-2-packaging/followed-unindexed-message.md) — 2 pts (1 before 2026-12-07; found 2026-12-06 by later-answers)
* [x] [A tags pattern is matched in bounded time](milestone-2-packaging/tags-pattern-bounded.md) — 2 pts (found 2026-12-07 by the review of tags-provider)
* [x] [The late-reply test does not depend on the checkout's path](milestone-2-packaging/query-test-path-independent.md) — 1 pt (found 2026-12-07 by send-adapters-kitty-wezterm)
* [x] [Long lines of a source file wrap](milestone-2-packaging/wrap-long-lines.md) — 5 pts (found 2026-11-04 by Andreas)
* [x] [`--raw` keeps the empty lines of a list](milestone-2-packaging/ctl-raw-empty-lines.md) — 1 pt (found 2026-12-08, git 2 demo)
* [x] [Code indented in a list item keeps its text](milestone-2-packaging/list-code-block-range.md) — 2 pts (found 2026-12-08 by Andreas, ext 3 demo)
* [x] [Keys fed together act as keys pressed one by one](milestone-2-packaging/keys-feed-sequence.md) — 2 pts (found 2026-12-08, reproducing a demo finding)
* [x] [An unknown setting suggests the one meant](milestone-2-packaging/option-did-you-mean.md) — 2 pts (Andreas, 2026-12-08)
* [x] [Keys fed from a binding or the prompt act as keys pressed one by one](milestone-2-packaging/keys-feed-nested.md) — 3 pts (found 2026-12-09 by keys-feed-sequence's review)
* [x] [A panic in another thread leaves the viewer's socket in place](milestone-2-packaging/panic-hook-socket.md) — 2 pts (found 2026-12-09 by session-names' review)
* [x] [The wrap key says why a table too wide does not wrap](milestone-2-packaging/wrap-too-wide-says-why.md) — 2 pts (found 2026-12-09 by Andreas, a ten-column table; he decided the message)
* [x] [One line step in the record view shows the next row](milestone-2-packaging/record-row-step.md) — 2 pts (found 2026-12-09 by Andreas, the same table; before record-selection)
* [x] [The column cursor works in the record view](milestone-2-packaging/record-cursor.md) — 4 pts (split 2026-12-12 from record-selection; split roles)
* [x] [Selecting works in the record view](milestone-2-packaging/record-selection.md) — 5 pts (found 2026-12-09 by Andreas, the same table; he decided it; split roles; after record-cursor; 8 before the split)
* [ ] [A record taller than the screen can be scrolled](milestone-2-packaging/record-view-scroll.md) — 3 pts (found 2026-12-12 by record-selection's plan; after it)
* [x] [The column cursor never stands outside a record with no values](milestone-2-packaging/record-cursor-empty-row.md) — 2 pts (found 2026-12-12 by record-selection's test writer; after it)
* [x] [A session named after a folder keeps the folder's letters](milestone-2-packaging/session-name-unicode.md) — 2 pts (Andreas, 2026-12-09)
* [x] [A suspended viewer keeps its session name on macOS](milestone-2-packaging/socket-lock-file.md) — 3 pts (found 2026-12-09 by session-names' review); merged 2026-12-12, ticked once CI's macOS job passes AC1
* [x] [The outline of an open diff, named by its path](milestone-2-packaging/outline-of-open-document.md) — 2 pts (found 2026-12-10 by git-2-mutants-core)
* [x] [keys-feed-sequence's property indexes the working directory](milestone-2-packaging/keys-feed-property-root.md) — 2 pts (found 2026-12-10: failed under load, then twice alone)
* [x] [The callers list is the same each time it is asked](milestone-2-packaging/callers-list-stable.md) — 3 pts (found 2026-12-10 preparing the code 3 demo; blocks code 3's tick)
* [x] [A commit's dates are readable](milestone-2-packaging/show-readable-date.md) — 2 pts (Andreas, 2026-12-10, git 2 demo)
* [x] [A results list's lines are not underlined](milestone-2-packaging/results-no-underline.md) — 2 pts (Andreas, 2026-12-10, git 2 demo)
* [x] [The status line says when the viewer follows](milestone-2-packaging/follow-in-status.md) — 2 pts (Andreas, 2026-12-10, ext 4 demo)
* [x] [Pasting into a prompt](milestone-2-packaging/paste-into-prompt.md) — 3 pts (Andreas, 2026-12-10: a paste into a prompt is dropped; split roles)
* [x] [A callers list reached back in history is the latest answer](milestone-2-packaging/results-back-in-history.md) — 2 pts (found 2026-12-11 by callers-list-stable's review; after it)
* [x] [A later definitions answer is the list the session shows](milestone-2-packaging/definition-later-answer-shown.md) — 2 pts (found 2026-12-11 by callers-list-stable's review; after it)
* [x] [A long paste into a search prompt keeps the viewer responsive](milestone-2-packaging/paste-search-budget.md) — 2 pts (found 2026-12-11 by paste-into-prompt's review; after it)
* [x] [A paste too long for the decoder is said, not lost](milestone-2-packaging/paste-too-long-said.md) — 2 pts (found 2026-12-11 by paste-into-prompt's review; split roles; after it)
* [x] [A key typed into `/` on a large document answers within a frame](milestone-2-packaging/search-keystroke-cost.md) — 3 pts (found 2026-12-11 by paste-search-budget)
* [x] [A panic in another thread leaves the terminal as the viewer set it](milestone-2-packaging/panic-hook-terminal.md) — 2 pts (found 2026-12-11 by panic-hook-socket)
* [x] [A paste whose start marker arrives in two reads is never typed as keys](milestone-2-packaging/paste-start-split.md) — 2 pts (found 2026-12-11 by paste-too-long-said's review; split roles)
* [x] [The paste search budget tests never hang](milestone-2-packaging/search-budget-test-hang.md) — 3 pts (found 2026-12-12: hung twice under `cargo xtask red`; after search-keystroke-cost)
* [x] [Opening a large markdown file never stalls the viewer for its links](milestone-2-packaging/implicit-links-first-cost.md) — 3 pts (found 2026-12-12 by search-keystroke-cost: 3.9 s on the main loop, debug)
* [x] [A turn on a document with links costs no copy of it](milestone-2-packaging/current-document-cost.md) — 2 pts (found 2026-12-12 measuring implicit-links-relayout-cost: 35-65 ms a turn in release)
* [x] [Showing a large document's links lays out only what changed](milestone-2-packaging/implicit-links-relayout-cost.md) — 5 pts (found 2026-12-12 by implicit-links-first-cost; measured and route chosen 2026-12-12; split roles; after current-document-cost)
* [x] [Turning implicit links on finds the links of the document shown](milestone-2-packaging/implicit-links-turned-on.md) — 2 pts (found 2026-12-12 by implicit-links-relayout-cost's test writer; after it)
* [x] [A sequence split after ESC [ is never typed, and a paste start given up on expires](milestone-2-packaging/paste-start-expiry.md) — 2 pts (found 2026-12-12 by the day's review: a regression of paste-start-split; split roles)
* [x] [Turning implicit links on or off never replaces the file shown](milestone-2-packaging/implicit-option-dir-pane.md) — 1 pt (found 2026-12-12 by the day's review)
* [x] [A thread's panic never writes raw text into the running screen](milestone-2-packaging/panic-message-sanitised.md) — 3 pts (found 2026-12-12 by the day's review; split roles)
* [x] [The session lock file holds at its edges](milestone-2-packaging/lock-file-edges.md) — 3 pts (found 2026-12-12 by the day's review)
* [x] [The tests never write the reader's state](milestone-2-packaging/tests-write-user-state.md) — 3 pts (found 2026-12-13 moving Andreas's state after the rename)
* [x] [The symbol tests pass without tree-sitter](milestone-2-packaging/sym-tests-without-tree-sitter.md) — 2 pts (found 2026-12-13 by github-move's first GitHub run)
* [x] [Laying out one long line takes linear time](milestone-2-packaging/layout-ceiling-arm64.md) — 3 pts (found 2026-12-13 by github-move's first GitHub run; 2 before it proved quadratic; split roles)
* [x] [clippy passes on macOS](milestone-2-packaging/clippy-macos.md) — 1 pt (found 2026-12-13 by github-move's first GitHub run)
* [x] [`cargo xtask ci` formats on Windows](milestone-2-packaging/fmt-windows-command-line.md) — 2 pts (found 2026-12-13 by github-move's first GitHub run)
* [x] [A key typed into `/` stays within its budget on CI runners](milestone-2-packaging/search-budget-on-runners.md) — 2 pts (found 2026-12-13: second failure, on GitHub's Linux runners)
* [x] [The agent recipe tests start their server on macOS](milestone-2-packaging/agent-recipe-macos.md) — 2 pts (found 2026-12-13, macOS job after clippy-macos)
* [x] [The tests build on Windows](milestone-2-packaging/xtask-tests-windows.md) — 3 pts (found 2026-12-13, Windows job after fmt-windows-command-line; 1 before it was widened to every crate)
* [x] [The bookmark test knows where macOS keeps state](milestone-2-packaging/bookmarks-state-macos.md) — 1 pt (found 2026-12-13, macOS job after agent-recipe-macos)
* [x] [`cargo xtask ci` lints for Windows when it can](milestone-2-packaging/ci-windows-lint.md) — 2 pts (proposed 2026-12-13 by xtask-tests-windows; default taken)
* [x] [Every test that starts a server runs on macOS](milestone-2-packaging/server-tests-macos.md) — 3 pts (found 2026-12-13, macOS job after bookmarks-state-macos)
* [x] [The red check runs only the tests a red commit can fail](milestone-2-packaging/red-touched-crates.md) — 2 pts (2026-12-15, where the time goes; first in the queue)
* [x] [The story check runs the tests of the crates a branch affects](milestone-2-packaging/ci-affected.md) — 3 pts (2026-12-15, where the time goes)
* [x] [A test's server dies with its test](milestone-2-packaging/test-server-dies-with-test.md) — 2 pts (found 2026-12-15 in code 6's mutants run: 25 orphaned servers)
* [x] [The viewer's panic tests do not race each other](milestone-2-packaging/viewer-panic-test-race.md) — 3 pts (found twice, 2026-12-14 and 12-15; reproduced 1 in 3 without load)
* [x] [The story check tests what files outside the crates feed](milestone-2-packaging/ci-affected-gaps.md) — 2 pts (found 2026-12-15 by the day's review)
* [x] [The boundary property covers the units of the known library bug](milestone-2-packaging/boundary-property-units.md) — 1 pt (found 2026-12-15 by the day's review)
* [x] [A send goes to the pane asked for, and only its target is rewritten](milestone-2-packaging/send-target-fixes.md) — 2 pts (found 2026-12-15 by the second review of the day)
* [x] [`cargo xtask ci` runs the tests on Windows](milestone-2-packaging/windows-xtask-exe-lock.md) — 2 pts (found 2026-12-13, Windows job after xtask-tests-windows)
* [x] [The window test never counts below line 1](milestone-2-packaging/window-test-underflow.md) — 1 pt (found 2026-12-13 verifying panic-message-sanitised)
* [x] [send_ui's tests leave nothing in the temp directory](milestone-2-packaging/send-ui-temp-leftover.md) — 2 pts (found twice 2026-12-13)
* [x] [`G` goes to the last row of a wrapped long line](milestone-2-packaging/go-to-end-of-long-line.md) — 2 pts (found 2026-12-14 adjusting code 6, question 3)
* [x] [A long line is laid out in pieces](milestone-2-packaging/long-line-pieces.md) — 5 pts (split 2026-12-14 from long-line-layout-cost: the layout half, first)
* [x] [The macOS job's second pass of test assumptions](milestone-2-packaging/macos-tests-second-pass.md) — 2 pts (found 2026-12-14, GitHub run 49359144239)
* [x] [The URL property knows tag characters are refused](milestone-2-packaging/url-property-tag-characters.md) — 1 pt (found 2026-12-14, GitHub run 49359144239)
* [x] [`--help` wraps to the terminal's width](milestone-2-packaging/help-wraps.md) — 1 pt (Andreas, 2026-12-14)
* [x] [A very long line does not stall the viewer](milestone-2-packaging/long-line-layout-cost.md) — 8 pts (found 2026-12-14 by code 6's format-large-job: a 16 MiB one-line file takes 1.9 s in release; adjusted 2026-12-14: the viewer half, after long-line-pieces)
* [x] [A very long line of text that is not ASCII opens within the budget](milestone-2-packaging/long-line-non-ascii-cost.md) — 6 pts (split 2026-12-15 from long-line-layout-cost: the non-ASCII open and wrap off; adjust before dispatch)
* [x] [Turning wrapping off on a very long line stays within the budget](milestone-2-packaging/chopped-turn-cost.md) — 7 pts (found 2026-12-15: long-line-non-ascii-cost's stop rule; adjusted 2026-12-15, split roles)
* [x] [The first sideways scroll of a very long line stays within the budget](milestone-2-packaging/sideways-reach-cost.md) — 5 pts (found 2026-12-15 adjusting chopped-turn-cost; question 1 decided, P99)
* [x] [A config file's problems are reported in line order](milestone-2-packaging/config-issues-in-line-order.md) — 1 pt (found 2026-12-14 by code 6's view-format-command; `pathlamp-config` tested alone)
* [x] [Following changes works on macOS](milestone-2-packaging/changes-on-macos.md) — 3 pts (found 2026-12-13, macOS job after server-tests-macos; FSEvents, P101; `changes.rs` passed on macOS in run 49739070710)
* [x] [On macOS a directory the watcher cannot read is reported](milestone-2-packaging/unwatched-on-macos.md) — 2 pts (found 2026-12-16, macOS job after changes-on-macos); merged 2026-12-16, ticked 2026-12-17 (run 49880498835)
* [x] [A socket where a lock file should be is no lock file on macOS](milestone-2-packaging/socket-at-lock-file-macos.md) — 1 pt (found 2026-12-16, macOS job); merged 2026-12-16, ticked 2026-12-17 (run 49880498835)
* [x] [A prepended mark before a tab measures as the builder shows it](milestone-2-packaging/chopped-measure-prepend-tab.md) — 2 pts (found 2026-12-17, linux-arm64 job's random cases; split roles)
* [x] [A tab after a prepended mark is laid out as wide as it is drawn](milestone-2-packaging/builder-prepend-tab.md) — 3 pts (found 2026-12-17 by chopped-measure-prepend-tab; split roles)
* [x] [A write made before a watch starts is not reported on macOS](milestone-2-packaging/watch-setup-events-macos.md) — 2 pts (found 2026-12-17, macOS job); ticked 2026-12-17 (run 49988679302)
* [x] [The watch compares with the file as it was read](milestone-2-packaging/watch-stamp-as-read.md) — 3 pts (found 2026-12-17 by the day's review; split roles)
* [x] [Graphemes join only within a style run and a row](milestone-2-packaging/join-within-run.md) — 4 pts (found 2026-12-17 by the day's review; 3 before the wrapped-row case; split roles)
* [x] [The implicit links budget holds on CI runners](milestone-2-packaging/implicit-links-budget-on-runners.md) — 3 pts (found 2026-12-17, linux-glibc job: 405 ms against 400; 2 before --show-output); merged 2026-12-17, ticked 2026-12-19 (five runs, last 50473976074)
* [x] [The weave turn lays the changed block out once and drops off the loop](milestone-2-packaging/weave-links-within-a-frame.md) — 5 pts (found 2026-12-17 by implicit-links-budget-on-runners: 18-27 ms in release; split 2026-12-17)
* [x] [The turn that weaves found links in stays within a frame](milestone-2-packaging/weave-links-without-copy.md) — 5 pts (split 2026-12-17 from weave-links-within-a-frame: the copy of the document); ticked 2026-12-17 (5 ms)
* [x] [One write's burst of events is one change on macOS](milestone-2-packaging/watch-event-burst.md) — 5 pts (found 2026-12-17, macOS job: send_ui; 2 before racily clean stamps; split roles); ticked 2026-12-17 (run 50014536856)
* [x] [The re-ask after indexing waits for the loop's own job end](milestone-2-packaging/reask-job-collected-early.md) — 2 pts (found 2026-12-17, macOS job; split roles); ticked 2026-12-17 (run 50014536856)
* [x] [Every open records what it read, and a spent record is the right one](milestone-2-packaging/watch-read-gaps.md) — 3 pts (found 2026-12-17 by the day's second review; split roles)
* [x] [A woven document lives only while it is shown](milestone-2-packaging/woven-lifetime.md) — 2 pts (found 2026-12-17 by the day's second review; split roles)
* [x] [The search-tree example counts files the same way on macOS](milestone-2-packaging/scripts-wc-macos.md) — 1 pt (found 2026-12-17, macOS job); ticked 2026-12-17 (run 50023628626)
* [x] [The serve test replaces the socket file only once the server is up](milestone-2-packaging/serve-test-waits-for-bind.md) — 1 pt (found 2026-12-17, linux-glibc job); ticked 2026-12-19 (run 50495106883)
* [x] [The unwatch test does not see the write made before its watch](milestone-2-packaging/unwatch-test-late-event.md) — 1 pt (found 2026-12-17, macOS job); ticked 2026-12-19 (run 50495106883)
* [x] [A reload keeps the cursor and the screen where they were](milestone-2-packaging/reload-keeps-screen.md) — 3 pts (found 2026-12-19, linux-musl job; split roles)
* [x] [A reload keeps the place in a document formatted by a job](milestone-2-packaging/reload-place-while-formatting.md) — 3 pts (found 2026-12-19 by reload-keeps-screen; split roles)
* [x] [The place held over a reload is cheap, and gives way to a jump](milestone-2-packaging/reload-place-regressions.md) — 5 pts (found 2026-12-19 by the day's review; split roles)
* [x] [A reload keeps the place in hard-wrapped markdown](milestone-2-packaging/reload-place-markdown.md) — 3 pts (found 2026-12-19 by the day's review; split roles)
* [x] [A blank or repeated line is found again after an edit above](milestone-2-packaging/reanchor-repeated-line.md) — 5 pts (found 2026-12-19 by reload-place-markdown; split roles)
* [x] [Laying the document out again keeps the place](milestone-2-packaging/relayout-keeps-place.md) — 5 pts (found 2026-12-19 by the day's review; split roles)
* [x] [Commands after a reload in one request see the new text](milestone-2-packaging/reload-then-command.md) — 5 pts (found 2026-12-19 by reload-place-regressions; split roles)
* [x] [A block added below like the one being read does not take the cursor](milestone-2-packaging/reanchor-twin-below.md) — 3 pts (found 2026-12-19 by the evening's review; split roles)
* [x] [The tmux record test allows for a marker that forms again](milestone-2-packaging/tmux-record-marker-rejoined.md) — 1 pt (found 2026-12-19 by `ci --affected`)
* [x] [A step to the next heading at the end goes nowhere](milestone-2-packaging/heading-step-at-last-line.md) — 2 pts (found 2026-12-19 by the review of goto-bottom-long-last-line; split roles)
* [x] [Escape from a search goes back to the place after a new layout](milestone-2-packaging/search-return-place.md) — 3 pts (found 2026-12-19 by the evening's review; split roles)
* [x] [A reload while a search is typed leaves the cursor where typing left it](milestone-2-packaging/reload-while-typing.md) — 5 pts (2 before its special cases; found 2026-12-20 by search-return-place; split roles)
* [x] [A table cell is padded for the width it is drawn at](milestone-2-packaging/table-cell-width-per-run.md) — 6 pts (3 before the wrapper and the record view; found 2026-12-20 by ci-failures-2026-12-20; split roles)
* [x] [A wrapped line of code is not wider than its width](milestone-2-packaging/code-wrap-joined-cluster.md) — 2 pts (found 2026-12-20 by table-cell-width-per-run; split roles)
* [x] [A table's divider fits with ambiguous characters taken as wide](milestone-2-packaging/table-wide-divider.md) — 1 pt (found 2026-12-20 by table-cell-width-per-run; split roles)
* [x] [Rules and frames fit with ambiguous characters taken as wide](milestone-2-packaging/ambiguous-wide-rules.md) — 2 pts (found 2026-12-22 by table-wide-divider; split roles)
* [x] [Formatting what is formatted, and cancelling a search by command, keep the place](milestone-2-packaging/format-and-abort-place.md) — 2 pts (found 2026-12-20 by the review of search-return-place; split roles)
* [x] [With the cursor mode off, a search begins and ends without moving the screen](milestone-2-packaging/search-place-mode-off.md) — 5 pts (found 2026-12-20 by the review of search-return-place; split roles)
* [x] [A reload keeps the cursor on its character when lines above it go away](milestone-2-packaging/reload-character-above-top.md) — 2 pts (found 2026-12-20 by search-return-place; split roles)
* [x] [Panes, reloads and a narrow screen do not end the program](milestone-2-packaging/panes-random-panics.md) — 3 pts (found 2026-12-20 by the review of reload-while-typing; split roles)
* [x] [Enter in the history pane after another file was opened goes to the entry chosen](milestone-2-packaging/history-pane-stale-entry.md) — 5 pts (3 before P102; found 2026-12-20 by the review of pane-close-place; split roles)
* [x] [A resize that moves nothing, then a reload, does not scroll the search](milestone-2-packaging/typed-place-after-resize.md) — 4 pts (found 2026-12-21 by the review of reload-while-typing; split roles)
* [x] [Back, Escape and marks go to a place that is there](milestone-2-packaging/history-closed-corners.md) — 5 pts (found 2026-12-21 by the review of history-pane-stale-entry; split roles)
* [x] [A place found again after a close, a move or a mark is the right one](milestone-2-packaging/history-corners-review.md) — 3 pts (found 2026-12-22 by the review of history-closed-corners; split roles)
* [x] [Back to a replaced results list, and out of a search, go to a place that is there](milestone-2-packaging/replaced-results-and-abort-place.md) — 2 pts (found 2026-12-23 by the review of history-corners-review; older; split roles)
* [x] [nav.goto finds an open document that has no file](milestone-2-packaging/goto-open-generated.md) — 1 pt (found 2026-12-23 by replaced-results-and-abort-place; older; split roles)
* [x] [Back to a filtered directory goes to a place that is there](milestone-2-packaging/back-to-filtered-directory.md) — 3 pts (1 before the review's three; found 2026-12-23 by replaced-results-and-abort-place; older; split roles)
* [x] [A mark in a file opened again shorter stays within it after a reload](milestone-2-packaging/stale-mark-after-reload.md) — 2 pts (found 2026-12-23 by back-to-filtered-directory; older; can fail a CI run by chance; split roles)
* [x] [Standard input is never read on the main loop](milestone-2-packaging/stdin-read-on-loop.md) — 5 pts (3 before the commands that only read a path; found 2026-12-22 by the review of history-closed-corners; older; split roles)
* [x] [A document closed and opened again in one request shows its new text](milestone-2-packaging/reopen-in-one-request-stale.md) — 2 pts (found 2026-12-23 by the review of stdin-read-on-loop; new for standard input; split roles)
* [x] [Opening standard input does not take the keys of the viewer](milestone-2-packaging/stdin-is-the-terminal.md) — 2 pts (found 2026-12-23 by the review of stdin-read-on-loop; older; Andreas's decision; split roles)
* [x] [In a list, j moves to the next entry](milestone-2-packaging/list-cursor-by-entry.md) — 3 pts (P105, decided by Andreas 2026-12-23; split roles)
* [x] [Escape does not open a file again that was closed](milestone-2-packaging/escape-after-origin-closed.md) — 2 pts (P106, decided 2026-12-23; split roles)
* [x] [Standard input is not mistaken for a file named -](milestone-2-packaging/file-named-dash.md) — 3 pts (2 before the command line; found 2026-12-23 by the review of stdin-read-on-loop; older; split roles)
* [x] [Enter on a hit in piped input goes to the line](milestone-2-packaging/follow-hit-in-stdin.md) — 2 pts (found 2026-12-23 by file-named-dash; older; split roles)
* [x] [A request in run --batch that reads standard input does not hang](milestone-2-packaging/run-batch-reads-dash.md) — 1 pt (found 2026-12-23 by the review of stdin-read-on-loop; older; split roles)
* [x] [Wrapping code measures plain cells without joining strings](milestone-2-packaging/code-wrap-cell-cost.md) — 2 pts (found 2026-12-23 by the review of 2026-12-22's merges; new, from code-wrap-joined-cluster; split roles)
* [x] [Code rows, padding and label are measured as drawn after a prepended mark](milestone-2-packaging/code-prepended-marks.md) — 3 pts (found 2026-12-23 by the review of 2026-12-22's merges; older; split roles)
* [x] [A table measures its bars where ambiguous characters are wide](milestone-2-packaging/table-bars-ambiguous-wide.md) — 4 pts (3 before the list's indent; found 2026-12-23 by the review of 2026-12-22's merges; older, no option sets that width yet; split roles)
* [x] [A wide table in a list or a quote keeps its whole first column when scrolled](milestone-2-packaging/frozen-column-in-container.md) — 2 pts (found 2026-12-24 by table-bars-ambiguous-wide; older; split roles)
* [x] [A rule in a quote or a list fits what the container leaves](milestone-2-packaging/rule-in-container.md) — 1 pt (found 2026-12-23 by the review of 2026-12-22's merges; older; split roles)
* [x] [The compact map's oracle wraps code as the layout does](milestone-2-packaging/map-compact-oracle-code.md) — 1 pt (found 2026-12-23 by the review of 2026-12-22's merges; tests only)
* [x] [Text after a mark that joins as shown still maps to its source](milestone-2-packaging/align-joined-marks.md) — 3 pts (found 2026-12-23 by map-compact-oracle-code; older; split roles)
* [x] [Entities in alt text, and rare characters in code spans, keep their place](milestone-2-packaging/align-older-losses.md) — 8 pts (5 before the parser handed the places over; 3 before the review's findings; found 2026-12-23 by align-joined-marks; older; split roles)
* [x] [A long line full of markup opens in time in proportion to its length](milestone-2-packaging/inline-markup-quadratic.md) — 5 pts (found 2026-12-23 by align-older-losses; older; do it early; split roles)
* [x] [The parser gives inline text its place in cells, tabbed lists and beside a NUL](milestone-2-packaging/inline-places-parser.md) — 3 pts (found 2026-12-23 by align-older-losses; older; split roles)
* [x] [Text after a link definition in the same paragraph has its own source](milestone-2-packaging/places-after-definition.md) — 3 pts (found 2026-12-23 by inline-places-parser; older; split roles)
* [x] [A paragraph right above a table has its places in a file with CRLF](milestone-2-packaging/places-above-crlf-table.md) — 3 pts (found 2026-12-23 by places-after-definition; older; split roles)
* [x] [An escaped pipe in the lines above a table does not shift what follows](milestone-2-packaging/escaped-pipe-above-table.md) — 3 pts (found 2026-12-23 by places-above-crlf-table; older; split roles)
* [x] [Front matter is found after a byte order mark](milestone-2-packaging/front-matter-after-bom.md) — 1 pt (found 2026-12-23 by escaped-pipe-above-table; older; split roles)
* [x] [Cells of a row that starts elsewhere than the header have their places](milestone-2-packaging/cells-without-leading-pipe.md) — 3 pts (found 2026-12-23 by escaped-pipe-above-table; older; split roles)
* [x] [Markup after a link written over two lines has its own source](milestone-2-packaging/places-after-multiline-link.md) — 5 pts (found 2026-12-23 by inline-places-parser; older; split roles)
* [x] [Back returns the cursor to the line it was on](milestone-2-packaging/back-keeps-cursor-entry.md) — 5 pts (found 2026-12-23 by the review of list-cursor-by-entry; older; split roles)
* [x] [The end of the cursor mode is told in time, and leaves no blank row](milestone-2-packaging/cursor-mode-end-told.md) — 3 pts (found 2026-12-24 by back-keeps-cursor-entry; older; split roles)
* [x] [Escape from the search prompt gives back all it took](milestone-2-packaging/search-prompt-gives-back.md) — 3 pts (found 2026-12-23 by the review of search-place-mode-off; older; split roles)
* [x] [`n` keeps the direction of the search, and Enter on an empty line repeats it](milestone-2-packaging/search-repeats-as-less.md) — 3 pts (Andreas's decision, 2026-12-24; split roles)
* [x] [Escape from the `:` prompt leaves the session's cursor where it was](milestone-2-packaging/command-prompt-keeps-column.md) — 2 pts (found 2026-12-24 by the review of search-prompt-gives-back; older; split roles)
* [x] [A file closed and opened again has its change marks](milestone-2-packaging/marks-after-reopen.md) — 2 pts (found 2026-12-24 by the review of reload-then-command; older; split roles)
* [x] [The flaky xtask smoke test](milestone-2-packaging/smoke-test-busy.md) — 1 pt (found 2026-12-24 in a full run; older)
* [x] [The test of change marks behind the help passes every time](milestone-2-packaging/marks-behind-help-test-race.md) — 1 pt (found 2026-12-21 by `cargo xtask red`)
* [x] [The ANSI input test does not look for ok in the directory's name](milestone-2-packaging/ansi-input-random-ok.md) — 1 pt (found 2026-12-22 by the baseline run in the container)
* [x] [The compact map breaks a line where its oracle does](milestone-2-packaging/map-compact-mark-after-wide.md) — 3 pts (found 2026-12-21, three CI jobs; split roles)
* [ ] [The hostile tags test holds on a slow CI runner](milestone-2-packaging/tags-hostile-on-runners.md) — 2 pts (found 2026-12-21, linux-no-tree-sitter job); merged 2026-12-22, ticked after five CI runs
* [x] [The table of contents of a JSON file is not left blank](milestone-2-packaging/toc-blank-after-dir-pane.md) — 3 pts (found 2026-12-20 by pane-close-place; split roles)
* [x] [Closing the directory pane or the help keeps the row of a wrapped line](milestone-2-packaging/pane-close-place.md) — 5 pts (2 before its special cases; found 2026-12-19 by the evening's review; split roles)
* [x] [The end of a long line that is not ASCII is reached quickly](milestone-2-packaging/long-line-not-ascii-heights.md) — 5 pts (found 2026-12-19 by goto-bottom-long-last-line; split roles)
* [x] [Going to the bottom keeps the cursor on the screen](milestone-2-packaging/goto-bottom-long-last-line.md) — 2 pts (found 2026-12-19 by reload-place-regressions; split roles)
* [x] [The record view test does not look for 42 in the directory's name](milestone-2-packaging/record-cursor-random-42.md) — 1 pt (found 2026-12-19 by reanchor-repeated-line)
* [ ] [The long line budgets hold on a slow CI runner](milestone-2-packaging/long-line-budgets-on-runners.md) — 3 pts (found 2026-12-19, linux-musl job); merged 2026-12-19, ticked after five CI runs
* [x] [The definition test reads the message before the index is done](milestone-2-packaging/cursor-definition-index-race.md) — 1 pt (found 2026-12-19, macOS job); merged 2026-12-19, ticked 2026-12-20 (run 50602164190)
* [x] [Four tests that failed in the CI run of 2026-12-20](milestone-2-packaging/ci-failures-2026-12-20.md) — 3 pts (found 2026-12-20, four jobs); ticked 2026-12-20 (run 50621026059)
* [x] [search_headings' tests do not share a scratch file](milestone-2-packaging/search-headings-scratch-race.md) — 1 pt (found twice, 2026-12-13 and 12-16)
* [x] [An error that ends pathlamp is said](milestone-2-packaging/silent-exit-error.md) — 2 pts (found 2026-12-16 by term 5's windows-pipe)
* [x] [The zellij smoke test passes every time](milestone-2-packaging/mux-smoke-zellij-flaky.md) — 3 pts (failed twice, 2026-12-15 and 12-16)
* [x] [A reload that changed nothing says nothing](milestone-2-packaging/reload-unchanged-quiet.md) — 2 pts (found 2026-12-16 by term 5's macos-pty-harness; behaviour default taken)
* [x] [Ending a group never waits forever](milestone-2-packaging/kill-group-eperm-bounded.md) — 2 pts (found 2026-12-16 by the day's review)
* [x] [Builds take less disk](milestone-2-packaging/build-disk-size.md) — 2 pts (Andreas, 2026-12-12; after the rename)
* [x] [The test executables run side by side](milestone-2-packaging/parallel-test-binaries.md) — 3 pts (measured 2026-12-12: tests run 7 min one after another, the build 52 s; after the rename)
* [x] [The core's tests leave nothing in the temp directory](milestone-2-packaging/temp-dirs-core.md) — 3 pts (found 2026-12-08: 554 452 directories in /tmp, a slow boot; first of five split on 2026-12-09 from [test-temp-dirs](milestone-2-packaging/test-temp-dirs.md), 5 pts before, 15 together)
* [x] [The tui's tests leave nothing in the temp directory](milestone-2-packaging/temp-dirs-tui.md) — 3 pts (split from test-temp-dirs, 2026-12-09)
* [x] [The binary crate's tests leave nothing in the temp directory](milestone-2-packaging/temp-dirs-binary.md) — 3 pts (split from test-temp-dirs, 2026-12-09)
* [x] [The smaller crates' tests leave nothing in the temp directory](milestone-2-packaging/temp-dirs-rest.md) — 3 pts (split from test-temp-dirs, 2026-12-09)
* [x] [The terminal tests' screen model draws U+FFFD](milestone-2-packaging/ptytest-replacement-char.md) — 2 pts (found 2026-12-09 in temp-dirs-binary; before the guard)
* [x] [A check that the tests leave nothing in the temp directory](milestone-2-packaging/temp-dirs-guard.md) — 3 pts (split from test-temp-dirs, 2026-12-09; after the four above)

Packaging (the rename first, before anything is published; the name
is `pathlamp`, P94, Andreas 2026-12-13):

* [x] [The project's new name](milestone-2-packaging/rename.md) — 3 pts (pathlamp, P94)
* [x] [The repository and CI on GitHub](milestone-2-packaging/github-move.md) — 5 pts (P93, Andreas 2026-12-12; with the rename, after it)
* [x] [The version on the command line](milestone-2-packaging/version-flag.md) — 1 pt (Andreas, 2026-10-18)
* [x] [Publishable workspace](milestone-2-packaging/publishable-workspace.md) — 5 pts
* [x] [`/` and `?` take a regular expression, as in `less` and vim](milestone-2-packaging/search-takes-a-pattern.md) — 5 pts (found 2026-12-24 by the review of search-repeats-as-less; P108's rule; split roles)
* [x] [After a resize the session is still on the match](milestone-2-packaging/resize-keeps-match.md) — 2 pts (found 2026-12-24 by the review of search-repeats-as-less; older; split roles)
* [ ] [A cursor on the first letter of a heading stays there over a reload](milestone-2-packaging/heading-letter-over-reload.md) — 1 pts (found 2026-12-24 by reload-character-above-top; older; split roles)
* [x] [A line that changed and moved is found again](milestone-2-packaging/changed-line-with-new-number.md) — 2 pts (found 2026-12-24 by typed-place-after-resize; split roles)
* [x] [A red check that was killed leaves no wrong builds](milestone-2-packaging/red-killed-leaves-builds.md) — 1 pts (found 2026-12-24 by typed-place-after-resize; split roles)
* [ ] [A reload of a very long line that changed does not hold the viewer](milestone-2-packaging/long-line-reload-cost.md) — 5 pts (found 2026-12-24 by the second review of typed-place-after-resize; partly older; split roles)
* [ ] [Escape after several reloads gives the place the view would have](milestone-2-packaging/prompt-over-several-reloads.md) — 2 pts (found 2026-12-24 by the second review of typed-place-after-resize; split roles)
* [x] [The program and the READMEs say that pathlamp is made with AI](milestone-2-packaging/made-with-ai-said.md) — 2 pts (Andreas's decision, 2026-12-24; before Publishing 0.1.0; split roles)
* [x] [The match stays when the focus comes back from a pane](milestone-2-packaging/panes-keep-match.md) — 2 pts (found 2026-12-24 by resize-keeps-match; older; split roles)
* [ ] [Back goes to the row left also when the file changed above it](milestone-2-packaging/back-to-the-row-in-a-changed-file.md) — 3 pts (found 2026-12-24 by the review of resize-keeps-match; partly older; split roles)
* [ ] [A lower screen scrolls instead of moving the cursor](milestone-2-packaging/lower-screen-keeps-cursor.md) — 2 pts (found 2026-12-24 by resize-keeps-match; as vim; split roles)
* [ ] [The test with a pipe on standard input does not race on macOS](milestone-2-packaging/stdin-pipe-test-macos.md) — 1 pts (found 2026-12-24 by CI on macOS; no behaviour)
* [x] [The time limits of the tests hold on GitHub's Intel Macs](milestone-2-packaging/budgets-on-slow-macs.md) — 3 pts (found 2026-12-24 by CI on macOS)
* [x] [A build from the repository says its commit in `--version`](milestone-2-packaging/version-says-the-commit.md) — 2 pts (Andreas, 2026-12-24; split roles)
* [ ] [The view and the session are on one line when the line left is blank now](milestone-2-packaging/blank-last-line-after-reload.md) — 2 pts (found 2026-12-24 by panes-keep-match; older; split roles)
* [ ] [A test program that dies says how, and the one on macOS is explained](milestone-2-packaging/test-program-died-on-macos.md) — 3 pts (found 2026-12-24 by CI on macOS; split roles)
* [x] [Matching and positions cost what the text does, and can be stopped](milestone-2-packaging/search-matching-linear.md) — 5 pts (split from search-does-not-freeze, 2026-12-24; before 0.2.0; split roles)
* [x] [The prompt looks for the first match and the rows shown](milestone-2-packaging/search-only-what-is-shown.md) — 5 pts (split from search-does-not-freeze, 2026-12-24; before 0.2.0; after search-matching-linear; split roles)
* [x] [Keys never wait for a search](milestone-2-packaging/keys-never-wait-for-a-search.md) — 8 pts (split from search-does-not-freeze, 2026-12-24; before 0.2.0; after search-only-what-is-shown; split roles)
* [ ] [A request that searches does not hold the viewer](milestone-2-packaging/requests-never-hold-the-viewer.md) — 5 pts (split from search-does-not-freeze, 2026-12-24; after 0.2.0; after keys-never-wait-for-a-search; split roles)
* [ ] [`search.matches` has a limit and says so](milestone-2-packaging/search-matches-limit.md) — 2 pts (split from search-does-not-freeze, 2026-12-24; after 0.2.0; split roles)
* [x] [`/^$` goes to the empty lines](milestone-2-packaging/search-finds-empty-lines.md) — 2 pts (found 2026-12-24 by the review of search-takes-a-pattern; split roles)
* [ ] [An empty line in a list of results can be opened](milestone-2-packaging/empty-entry-opens.md) — 2 pts (found 2026-12-25 by the review of search-finds-empty-lines; older; split roles)
* [ ] [The format check does not grow out of a Windows command line](milestone-2-packaging/fmt-in-parts.md) — 1 pts (found 2026-12-24; split roles)
* [ ] [Ptyxis, GNOME Terminal and other VTE terminals show what they can](milestone-2-packaging/vte-terminals.md) — 2 pts (Andreas, 2026-12-24; split roles)
* [x] [Every cell of a code block in nested quotes maps back at one column](milestone-2-packaging/narrow-quoted-code-cell.md) — 1 pts (found 2026-12-24 by a random test; older; split roles)
* [ ] [A copy that a VTE terminal drops is not called a copy](milestone-2-packaging/copy-refused-in-vte.md) — 2 pts (found 2026-12-24 by vte-terminals; older; after vte-terminals; split roles)
* [x] [A yanked crate in the lock file fails the check](milestone-2-packaging/yanked-crates-fail.md) — 1 pts (Andreas, 2026-12-24, installing 0.1.0; before 0.2.0; no behaviour)
* [ ] [The daily CI run is skipped when nothing has changed](milestone-2-packaging/daily-ci-only-after-a-change.md) — 2 pts (Andreas, 2026-12-25, P114; no behaviour)
* [x] [`cargo xtask ci` lints for macOS when it can](milestone-2-packaging/ci-mac-lint.md) — 1 pts (found 2026-12-25)
* [x] [`E` opens the document in the editor](milestone-2-packaging/editor-key.md) — 1 pts (Andreas, 2026-12-25, P117; before 0.2.0; split roles)
* [x] [A search cancelled after the cursor mode ended leaves no trace of the mode](milestone-2-packaging/window-keeps-cursor-row.md) — 2 pts (found 2026-12-25 by a random test; split roles)
* [x] [The PTY harness opens a terminal although macOS says no the first time](milestone-2-packaging/pty-open-again-macos.md) — 1 pts (found 2026-12-25 in CI; before 0.2.0; no split roles)
* [ ] [The test of a long ANSI line's cost holds on a busy machine](milestone-2-packaging/ansi-ratio-on-runners.md) — 1 pts (found 2026-12-25 in CI; no behaviour)
* [x] [The tests of the Windows viewer do not catch it between two drawings](milestone-2-packaging/windows-viewer-test-race.md) — 1 pts (found 2026-12-25 in the run of the tag v0.2.0; no behaviour)
* [ ] [A link to a named pipe or a device does not hold pathlamp](milestone-2-packaging/links-to-a-pipe.md) — 2 pts (found 2026-12-25; split roles)
* [ ] [A code span over lines that end in CRLF maps back right](milestone-2-packaging/code-span-places-crlf.md) — 2 pts (found 2026-12-24 by narrow-quoted-code-cell; older; split roles)
* [ ] [A row scrolled past column 65,535 shows its text](milestone-2-packaging/blank-past-column-65535.md) — 2 pts (found 2026-12-24 by marks-of-a-chopped-long-line; older; split roles)
* [x] [The marks of a very long line with wrapping off cost what is on the screen](milestone-2-packaging/marks-of-a-chopped-long-line.md) — 3 pts (found 2026-12-24 by search-only-what-is-shown; before 0.2.0; split roles)
* [x] [Publishing 0.1.0](milestone-2-packaging/crate-publish.md) — 3 pts; ticked 2026-12-26
* [ ] [Release builds](milestone-2-packaging/release-builds.md) — 5 pts (adjusted 2026-11-01: `cargo xtask release` over `cargo-zigbuild`, ten artifacts, no `cargo-dist`)
* [ ] [Release pipeline](milestone-2-packaging/release-pipeline.md) — 4 pts (split from release builds, 2026-11-01)
* [ ] [Packages](milestone-2-packaging/packages.md) — 5 pts
* [x] [Manual page and completions](milestone-2-packaging/man-and-completions.md) — 3 pts

The crate stories come first: they depend on nothing else in the
milestone, the source-based AUR package builds from the published
crate, and Andreas wants `cargo install pathlamp` before the rest
(`plan/journal.md`, 2026-10-12). The old single story "Publishing the crate"
(3 pts) was rewritten on 2026-10-13 against the workspace as built
and split in two, since the internal crates must be published too.

Total: 694 pts (693 before windows-viewer-test-race; 692 before ansi-ratio-on-runners; 690 before empty-entry-opens; 689 before pty-open-again-macos; 687 before window-keeps-cursor-row; 686 before editor-key; 684 before links-to-a-pipe; 683 before ci-mac-lint; 681 before daily-ci-only-after-a-change; 679 before code-span-places-crlf; 677 before blank-past-column-65535; 676 before yanked-crates-fail; 674 before copy-refused-in-vte; 671 before marks-of-a-chopped-long-line; 668 before vte-terminals and narrow-quoted-code-cell; 651 before search-does-not-freeze was split into five; 650 before fmt-in-parts; 640 before search-does-not-freeze and search-finds-empty-lines; 638 before search-takes-a-pattern grew; 635 before test-program-died-on-macos; 631 before version-says-the-commit and blank-last-line-after-reload; 628 before budgets-on-slow-macs; 620 before stdin-pipe-test-macos and the three from resize-keeps-match; 618 before typed-place-after-resize grew; 611 before long-line-reload-cost and prompt-over-several-reloads; 610 before red-killed-leaves-builds; 602 before the four from the reviews of 2026-12-24; 600 before made-with-ai-said; 597 before search-repeats-as-less; 594 before cursor-mode-end-told; 592 before back-keeps-cursor-entry grew; 590 before marks-after-reopen; 588 before command-prompt-keeps-column; 586 before frozen-column-in-container; 585 before smoke-test-busy; 582 before search-prompt-gives-back; 581 before cells-without-leading-pipe grew; 577 before front-matter-after-bom and cells-without-leading-pipe, and escaped-pipe-above-table grew; 575 before search-place-mode-off grew; 573 before escaped-pipe-above-table; 570 before places-above-crlf-table; 567 before places-after-definition; 564 before back-keeps-cursor-entry; 559 before places-after-multiline-link; 554 before list-cursor-by-entry and escape-after-origin-closed; 550 before align-older-losses and file-named-dash grew; 548 before follow-hit-in-stdin; 540 before inline-markup-quadratic and inline-places-parser; 538 before stale-mark-after-reload; 535 before the review of 2026-12-23's layout merges; 532 before align-older-losses; 530 before back-to-filtered-directory grew; 528 before goto-open-generated and back-to-filtered-directory; 525 before align-joined-marks; 523 before replaced-results-and-abort-place; 516 before the four from the review of stdin-read-on-loop; 514 before stdin-read-on-loop grew; 504 before the five from the review of 2026-12-22's merges; 498 before history-corners-review and stdin-read-on-loop; 496 before ambiguous-wide-rules; 490 before ansi-input-random-ok, map-compact-mark-after-wide and tags-hostile-on-runners; 482 before typed-place-after-resize, history-closed-corners and marks-behind-help-test-race; 479 before panes-random-panics; 474 before history-pane-stale-entry and reload-while-typing grew; 465 before pane-close-place grew, history-pane-stale-entry and toc-blank-after-dir-pane; 463 before reload-character-above-top; 460 before search-place-mode-off; 455 before table-cell-width-per-run grew and code-wrap-joined-cluster; 452 before table-wide-divider and format-and-abort-place; 449 before table-cell-width-per-run; 447 before reload-while-typing; 444 before ci-failures-2026-12-20; 441 before tmux-record-marker-rejoined and heading-step-at-last-line; 428 before the evening review's three and long-line-not-ascii-heights; 427 before record-cursor-random-42; 422 before reanchor-repeated-line; 415 before reload-then-command and goto-bottom-long-last-line; 402 before the day's review's three reload stories; 399 before reload-place-while-formatting; 398 before cursor-definition-index-race; 392 before reload-keeps-screen and long-line-budgets-on-runners; 390 before serve-test-waits-for-bind and unwatch-test-late-event; 389 before scripts-wc-macos; 388 before implicit-links-budget-on-runners grew; 383 before watch-read-gaps and woven-lifetime; 378 before weave-links-without-copy; 373 before weave-links-within-a-frame; 370 before watch-event-burst grew; 366 before watch-event-burst and reask-job-collected-early; 365 before join-within-run grew; 363 before implicit-links-budget-on-runners; 357 before watch-stamp-as-read and join-within-run; 354 before builder-prepend-tab; 350 before chopped-measure-prepend-tab and watch-setup-events-macos; 348 before kill-group-eperm-bounded; 346 before reload-unchanged-quiet; 343 before mux-smoke-zellij-flaky; 341 before silent-exit-error; 337 before unwatched-on-macos, socket-at-lock-file-macos and search-headings-scratch-race; 335 before send-target-fixes; 331 before ci-affected-gaps, boundary-property-units and viewer-panic-test-race's cause; 329 before viewer-panic-test-race; 322 before red-touched-crates, ci-affected and test-server-dies-with-test; 315 before chopped-turn-cost was adjusted and sideways-reach-cost; 310 before chopped-turn-cost; 309 before long-line-non-ascii-cost was adjusted; 304 before long-line-non-ascii-cost; 301 before macos-tests-second-pass and url-property-tag-characters; 300 before help-wraps; 292 before long-line-layout-cost was adjusted and split; 290 before go-to-end-of-long-line; 285 before long-line-layout-cost; 284 before config-issues-in-line-order; 282 before send-ui-temp-leftover; 281 before window-test-underflow; 278 before changes-on-macos; 273 before server-tests-macos and windows-xtask-exe-lock; 271 before ci-windows-lint; 268 before xtask-tests-windows grew and bookmarks-state-macos; 265 before agent-recipe-macos and xtask-tests-windows; 263 before search-budget-on-runners; 262 before layout-ceiling-arm64 grew; 255 before the four from github-move's first run; 252 before tests-write-user-state; 227 before the totals were recounted on 2026-12-13; 224 before parallel-test-binaries; 222 before build-disk-size; 213 before the day's review's four; 211 before implicit-links-turned-on; 206 before github-move; 204 before current-document-cost; 202 before record-cursor-empty-row; 195 before record-cursor and record-view-scroll; 190 before implicit-links-relayout-cost; 187 before implicit-links-first-cost; 184 before search-budget-test-hang; 182 before paste-start-split; 180 before panic-hook-terminal; 177 before search-keystroke-cost; 173 before paste-search-budget and paste-too-long-said; 169 before results-back-in-history and definition-later-answer-shown; 166 before paste-into-prompt; 164 before follow-in-status; 160 before show-readable-date and results-no-underline; 163 with show-highlighting, moved to git 2 on 2026-12-10; 157 before callers-list-stable; 155 before keys-feed-property-root; 153 before outline-of-open-document; 148 before session-name-unicode and socket-lock-file; 139 before the three record-view and wrap stories of 2026-12-09; 134 before keys-feed-nested and panic-hook-socket; 132 before ptytest-replacement-char; 122 before the test-temp-dirs split of 2026-12-09; 121 before followed-unindexed-message grew; 120 before query-test-path-independent; 118 before tags-pattern-bounded; 117 before followed-unindexed-message; 116 before project-prompt-presets grew; 113 before the two stress flakes; 112 before yank-tag-characters; 111 before hostile-home-finish-flaky; 109 before tree-watch-window-flaky; 97 before the refactoring review's six; 96 before keys-doc-backtick; 95 before help-sheet-whole; 94 before mark-keys; 92 before project-prompt-presets; 90 before search-reading-place; 89 before tree search streams; 87 before the two cleanups of 2026-11-15; 86 before hidden-tag-characters; 85 before docs-test-busy; 80 before the 2026-11-15 review stories; 77 before window-property-flaky; 72 before wrap-long-lines; 69 before windows-opener; 61 before the release-builds split of 2026-11-01; 65 before tree-sitter-segfault and reload-window-flaky)
