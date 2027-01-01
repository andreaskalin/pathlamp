# Journal

What each session did, newest first. `HANDOFF.md` holds only the
current state and is rewritten every session; when a session ends, its
story goes here as one dated entry at the top of "Sessions".

Everything below "Sessions" was moved unchanged from `HANDOFF.md` on
2026-11-08, when that file had grown to 1800 lines. Entries before
2026-10-17 are not strictly in date order, and many items in them
were open then and are done now: the plan's checkboxes and
`HANDOFF.md` are the truth, not this file.

## Sessions

**2027-01-01, all day, the 0.3 session. 0.2.4, and four joint rounds.** 0.2.4 is published: on Windows a link or a junction in a folder no longer makes pathlamp contact another server before you open it. Andreas ran its test on the laptop in three builds (before, between, after), and only the last contacted nobody; a junction to a server is not proven, as `mklink` makes none. Nothing of it was in `main` or on GitHub before the tag, and the merge for `main` lay tested beside it. The arm64 Mac ran into its limit of 75 minutes in the tag run and says nothing.
The first pull request from outside is in (agent instructions, by bernhauser), with an ordinary merge commit.
`main` got the filter `&`, the ignore rules as git reads them, diagrams that take little memory, the row you are on in a directory (found by Andreas in the morning's test and merged the same evening), and the end of the mutation tests of pathlamp-term: 139 survivors and timeouts settled, no fault that needed a story. The last full `ci` had 15,676 tests.
GitHub's daily run failed in musl and on both Macs. `sessions_that_write_at_once_lose_nothing` passed there with a long wait, so no write is lost but by the short limit. Three failures were faults of tests. The fourth, a stopped process that is not ended by `kill %1`, was explained twice and both times too soon; it is open.

**2026-12-31, all day, the 0.3 session. A release, four joint rounds, and the reader's place.** 0.2.3 is published: `pathlamp *` in a folder that others made took file names for options or commands. It was found by looking at what a file name can do, and its review widened the mend from options to subcommands. It was the first patch
of a line that was never merged into `main`, so the mend was carried over as a difference between tags.
Twenty-odd stories went to `main` in four rounds, each with one full `ci` (15,132, 15,266, 15,282 and 15,395 tests); one more `ci` failed in three tests that held the old behaviour. The first joint branch was committed over an unresolved conflict; `join.sh` came of it, and later the same mistake was made once more by a line that did not depend on the one before it, and seen by the next build.
wheel-leaves-a-selection was designed twice. The first version let the cursor itself leave the screen, and its review found that too much takes for granted that it is on it; in the second the view remembers the place in the text, and a twin viewer without a wheel is compared with it at random.
GitHub's first test branches (P141) paid at once: a file called `nul.rs` kept Windows from checking out `main`, both Macs hung on a lock that our own harness held, and a random test found a small fault. The own-sequence story, built as it was worded, would have taken `g` from a reader with `g s`; the shipped keys that give way are now a list in each profile.
In the afternoon Andreas gave his principles (P147): small bugs go to triage now, and are not mended as they are found.

**2026-12-31, afternoon. 0.3 stops growing (P138).** Asked for the date of 0.3, the count showed that more was found than done in three days. 17 open stories (44 points) moved to 0.7, and new findings go there but for grave ones. Then the question why there are so many: a look at 443 stories gave three causes in the design, and a milestone for them, core 7 (P139). Versions get release branches from 0.3 on (P140). No code.

**2026-12-31. A version 0.7 for what 0.3 need not wait for (P136).** Andreas asked what was left for 0.3. Installing without cargo, PuTTY and six other stories moved to 0.7, and three from the backlog came with them; 0.4 keeps its scope. Plugins and web are phase 10 now. No code.

**2026-12-30, morning. A large file no longer holds the viewer.** The four open points of the large file's review are settled, and large-file-parsed-beside-the-loop and large-file-answers-a-script are merged. The memory of ten files at once was mostly the documents themselves; the
real fault beside it was that a closed file went on being parsed, so four are parsed at a time now. Then socket-answers-escaped: everything the server writes goes through one writer that escapes. New story: session-name-in-messages.
Before noon large-file-read-again: a large file that an agent writes to is parsed beside the main loop too. Its review found four faults by reading, and random walks nothing further; after the mends the walks seemed to fail, and the fault was in the walks' twin. New story: follow-moves-to-the-second-write. Then session-name-in-messages, and from its review the story panic-text-is-plain.
In the afternoon record-of-empty-cells. A property test merged in the morning failed in 18 % of its runs, and four `ci` had passed by luck: one random line in a hundred was 24,000 characters long, and without it the large file was a small one. New stories: marks-in-the-record-view.
Andreas tried the demos the same day, led by a third session, and what he found became ten stories and four decisions (P130 to P133). `V` and `S` sent half a line, a click and the wheel stretched a selection, and in the less profile `y` and an empty `&` did not do what less does. The weekly stress run gave
three rounds in four hours; its three failures were tests that took a large file for read at once, which is so no longer. The review of hit-in-a-path-with-a-hash-sign found that a directory called `https:` made a plain file name in a text lead to a web address. Four stories were merged in one `ci` in the evening: that one, panic-text-is-plain, and the two of the less profile. A test with random keys had started a real editor, since `v` opens it now. In the evening three more of his answers became stories (P132 to P134: the click, the wheel, a chosen link), and a release of its own, 0.6, for own keys and behaviour (P135). send-takes-whole-lines is built and waits for its review. Andreas shut the machine down at 20:00 UTC.

* **2026-12-29, evening:** large-file-answers-a-script is built, and joined with large-file-parsed-beside-the-loop and `main` in one branch; full `ci` green. Not merged: its review ended early at the shutdown and left four points (in the story). GitHub's run of 5e62344a: green but for a time limit on the Intel Mac, mended in the branch like two before it.

**2026-12-29, afternoon. A test that failed now and then was right.** Tests of formatting failed once each in four runs, and it was a race: a job that failed between two questions was started again (failed-formatting-started-again). Merged with it: change marks in CSV files, on the row that changed, and
copies that end with the whole of `""`; blank-past-column-65535 was mended before it was begun. large-file-parsed-beside-the-loop is built; its review found five faults, of which follow mode at line 1 was the worst, and they are mended. New stories: record-of-empty-cells, exchange-in-scrolled-markdown.

**2026-12-29, before noon. What a Mac said, and a click that counts rows.** GitHub's musl job is green. The Intel Mac's two failures were faults of the tests: a command that seemed to stand still had ended, and a cost was measured with other programs' time in it. click-in-a-changed-listing-with-wrapped-names is merged, the first
story by P129's new way of working from its implementer on. large-file-parsed-beside-the-loop is settled, and its tests are being written.

**2026-12-28, evening. What scrolls less and copies less.** new-pipe-known-under-musl, kept-lines-are-moved and pane-click-keeps-its-listing are merged in one `ci`, and `main` is pushed. A slide of a wide table takes a third of its time. large-file-parsed-beside-the-loop is designed and split in four;
the test writer of the smallest, a word on the status line, found that a formatting job that fails is started again for ever. Both were mended and merged two hours later, in the `ci` of the 0.4 session. Andreas shut the machine down at 19:00 UTC.

**2026-12-28, late afternoon. A click scrolls nothing, and one ask is enough.** Merged in one `ci` with two mends of the 0.4 session: click-keeps-the-view, undrawn-match-in-a-tall-row, links-after-a-reload-while-looked-for and outline-after-a-reload-while-parsed. The review
found three faults in the rule for undrawn text that all tests missed, and two of the four stories were found while others were built. A single failing test in GitHub's musl job was a fault of the product: Rust's library does not say under musl when a file was made.

**2026-12-28, afternoon. One document where there were two to four.** document-shared-with-the-view is merged: a table of 60,000 rows opens in 100 ms and not 327. All tests were green when random walks against the old version
found that a link could lead to the wrong file. GitHub's run failed in four jobs, and all but one of the causes lay in the tests: a harness that was slower on a Mac, a needle found in a temporary directory's random name, a git that looks
again only by chance.

**2026-12-28, noon. `main` is on GitHub again, and `tab` goes only where you see it.** Andreas said yes to the push after the notice named the fault that 0.2.2 keeps. one-row-for-a-blank-line and tab-selects-what-is-seen are merged. The first run on GitHub in days found at
once what no machine here could: a test that musl cannot link.

**2026-12-28, before noon. Hints, the history pane, and why nothing was pushed.** history-pane-current-line, two-letter-hint-cut and last-tests-that-race-a-job are merged in one `ci`. The 0.4 session found half of the hint story on its
own in the same hour, so two mends of one line met in a merge. 0.2.2 and its notice came out, and before the push the unpushed stories were held against what 0.2.2 has: table-padding-cost is missing there and in the notice. Measured, not read: 1.3 GB for 128 kB.

**2026-12-28, morning. Four small ones in one `ci`.** code-span-places-crlf, asked-before-it-is-indexed, tmux-buffer-left-behind and empty-list-asks-its-project. A pause after every job that is started
found six more tests that raced one; three of the stories' own texts were wrong or out of date when looked at, which measuring before building showed.

**2026-12-28, early morning. Two small bugs that were not so small.** **command-line-history-kept** and **blank-last-line-after-reload** are merged. The second was a fault of a whole class:
a blank line without a row of its own, in markdown and tables, where the view and the session named different lines. Random walks against `main` found what the exact tests did not.

**2026-12-28, night. The terminal comes back however the viewer ends.** Merged together: **interrupt-gives-the-terminal-back** (SIGINT and SIGQUIT from outside, as SIGTERM) and
**end-past-a-stuck-terminal** (a terminal that takes nothing for 1.5 s does not keep the viewer from ending; a slow one gets everything). The first review found two faults of
the change, the full `ci` three tests that took half a frame for a whole one, and the stress run a fourth of that kind: tests on a PTY wait for all of what they look at.

**2026-12-28, just after midnight. A hit far to the right is shown.** Merged: **search-shows-a-far-hit** (`n`, a search, also while it is typed, and a jump from the results of
a project search scroll sideways to the hit; Escape gives the view back), after two rounds of review. The two signal stories
are built and in review; their implementer found that its own first version left stopped processes, and three test files failed one time in ten because git
did not always read the pipe they wait at: both mended.

**2026-12-27, night. A job that fails says why.** Merged together: **failed-git-job-says-so** (the message line tells it, for every job that the reader started),
**git-child-keeps-the-output** (a program that git left behind holds its job for two seconds at most), **wide-cell-beside-many-columns** (a quarter to a sixth of the memory),
**first-line-copied-without-its-mark**, and the workflow of **suite-fits-the-runners-disk**, which waits for a run on GitHub. The review of search-shows-a-far-hit, by random walks
against `main`, found two faults of the change; they are being mended. The machine ran out of memory at 19:43 UTC by a probe without a limit: probes have one now.

**2026-12-27, evening. Neither git nor another program's file holds pathlamp.** Merged together: **git-waits-on-a-pipe** (a git that gets no
further is ended, and none is left when pathlamp ends, however it ends), **leased-document-in-time** (a file that another program holds
is waited for two seconds, not 45), **prefix-tags-on-one-line**, **code-behind-a-byte-order-mark** and **copy-advice-over-ssh** (on a Mac over ssh the
advice for a dropped copy was wrong). The daily CI run was red for two reasons, both stories now: the test programs have outgrown the
disk of GitHub's Linux machines, and three tests had never run on a Mac.

**2026-12-27, afternoon. Wide tables within a frame, and hostile files that cost little.** Merged together:
**plain-cell-costs-little** (a table of 250 columns: going to a line 16 ms, 163 before), **tags-that-name-one-place** and
**editorconfig-long-numbers**. The review of the first found that a search beside very long paragraphs had become slow, by the same change;
mended before the merge. `xtask red` builds only what it runs now (the 0.4 session): 1 GB and a minute for a commit, not 60 GB, so that
only a full `ci` needs a turn among the three sessions. git-waits-on-a-pipe is implemented.

**2026-12-27, day. Large tables open near the screen, and tests that cannot reach a pane.** Merged together:
**large-tables-open** (a CSV file of 5.5 MB opens in 1.8 s, 2.8 before; the first sideways scroll 0.01 s, up to 2 before; 980 MB
and not 1,700) and **tests-reach-no-real-pane**: text of a random walk had come in as input in panes where people and agents
work, since `S` sends a selection to the next pane and the tests handed on the names of the panes. By mistake a probe also set
`safe.bareRepository` in Andreas's own git configuration; Andreas keeps it. The execution guide says now how probes run. Three
sessions shared the machine: at a load above 60 and little memory a full `ci` failed on time limits, and passed when it was calm.

**2026-12-27, early morning. Long records of a CSV file, and `render` in little memory.** Merged:
**further-rows-of-a-record** (`j`, `n`, a click, a mark and `Y` go by the row one sees in a field of many lines)
and **table-rows-as-pieces** (`render` of a CSV file of 5 MB takes 275 MB and not 2.1 GB). process-substitution-opens
is done and reviewed, not merged yet. **Its review led to a security fault that 0.2.0 has too**
(project-files-looked-at-first), so nothing is pushed until Andreas has answered.

**2026-12-27, night. Suspends that hold, and large tables open twice as fast.** Merged: **continued-without-a-stop**
(Ctrl-Z and `fg` in quick succession could leave the viewer running without the terminal for good, 42 of 2,560
random runs; none now), **copy-refused-in-vte** (GNOME Terminal and Ptyxis drop a copy, and pathlamp says so
now), **table-measured-without-layout** (a CSV file of 5 MB: first drawing 3.2 s, now 1.7; a sideways scroll
1.4 s, now 0.02, but for the first), fmt-in-parts (the session of 0.4). That session also merged markdown-as-written,
format-choice-kept and diagram-arrows. A test of the send key failed once at a load above 300: it did not count
the pause before a key is held; mended, and 80 runs under load passed.

**2026-12-26, night. `S` sends to the agent, and nine stories in one suite.** Merged together, one full `ci` for
all, 52 red commits proven: **send-key** (`S`: the first press asks which pane, the next ones send),
**panic-in-a-frame** (a crash while drawing gives the shell back, with the message), **csv-breaks-and-quotes**
(search and click land right in quoted fields), **links-to-a-pipe**, **prompt-open-says-its-words**,
**rust-version-is-true**, **empty-task-then-definition**, **daily-ci-only-after-a-change** (to be seen on GitHub),
**red-runs-the-commits-own-tests** and the first half of test-program-died-on-macos. A red check took 8 minutes,
since it ran every test of the package; it takes 1 to 2 now, and a test that fails by chance elsewhere no longer
proves anything. large-tables-open was studied and split in five: a table is laid out twice at the first
drawing. The reviews found one regression before the merge (two byte order marks) and older faults that are
stories now: further-rows-of-a-record, and in continued-without-a-stop **a viewer that ran on, suspended for
good**: a stop signal makes the system discard a `SIGCONT` that is on its way. Found on the way: `pathlamp
<(command)` has never worked in the viewer (process-substitution-opens). Decided: P123 (a table's header that
stays: an option, off by default). Andreas travels: builds run day and night until they are back.

**2026-12-26, evening, the session of 0.4. Diagrams are drawn, and pathlamp can show pictures.** Merged, all
in markdown 6: **picture-capability** (does the terminal show pictures, and how large is a cell),
**picture-output** (they are sent, placed and deleted; the viewer does not call it yet) and
**mermaid-diagrams** (flowcharts, sequence, class, state, entity relationship and gantt diagrams as text).
markdown-as-written (`=`) has its tests and is with its implementer. Decided: P122 (what one chose with
`=` is kept for the file); the stories after mermaid-diagrams were read against the code and split, 56
points became 68. The reviews found twenty defects before a merge and four after one: picture-capability
was merged while its review still ran, and **Ctrl-Z right after a resize typed the terminal's answer at the
shell**. The mend, a wait, brought three faults of its own (a second Ctrl-Z, or a `q` meant for the shell,
was carried out after `fg`), which only a second review saw. So: no merge while a review runs, and a mend
of a wait is reviewed again. Others that reading had missed: every save of a file made all its diagrams
flicker (the orchestrator's own design); 200 diagrams in a list held the screen for 0.6 s; kitty drops
pictures by their pixels, not their bytes, and says nothing. Two older faults were filed in release 5:
continued-without-a-stop and panic-in-a-frame.

**2026-12-26, evening. Sending to an agent, links by key in less, and timing tests.** Merged, all in
release 5: **table-padding-cost**, **callers-list-fills-itself**, **ansi-ratio-on-runners**,
**send-picks-the-pane**, **less-follows-links**, **prompt-keeps-the-selection**,
**ceilings-on-a-busy-machine**; on its way: send-key. Decided: P121 (the list of panes is a finder; `tab` and `enter` in the less
profile; `&` in vi). Beside it 0.4's mermaid diagrams and picture code came to `main`. Every story was
reviewed by an opus agent before its merge, with random walks, and each review found something that
reading had not: a search deep in a tall table row never came on the screen; a callers list shrank when
another project was indexed; **an Enter held down pasted into the shell that an agent had left**; `enter`
followed a link beside the screen; `:` drops a selection made with `V`, so that no typed command could
send it (older; the demo of the morning asked for just that). Timing tests failed five full runs of both
sessions: they measured the short runs first and the long ones after, or once against a limit. In turns,
and in CPU time where the work is on one thread, they hold; but two sessions with red checks, a `ci` and
reviews at once made a load of 107, so now one of the big ones runs at a time over all sessions. Builds
without debug information made that possible at all: a `ci` takes some 50 GB, not 170. An agent deleted
`/var/tmp/.tmp??????`, names that others used too; every brief says now to delete by exact name.

**2026-12-26. After 0.2.0: hidden text, memory, and a new parser.** Merged, all in release 5:
**empty-entry-opens**, **blocks-end-with-their-line** (the code of an unclosed fence in a list was not
shown at all), **filter-key-asks** (`&` in the less profile), **comrak-1** (0.55 to 1.4: 2,000 lines of
our corrections gone, two security advisories mended), **wrap-off-in-results** (and every row that
scrolls sideways is drawn from its first visible column), **table-of-missing-cells** and
**csv-missing-fields** (8 kB took 365 MB), **send-says-what-happened**. The review of the parser's
places found no regression and three older faults; each story's review or tests found more: a refused
`&` moved the focus and dropped the forward history, comrak 1 hid the rest of a cell after `\\|`
(GitHub does not; its renderer was asked), a cut wide character let the next text in. 0.2.0 says Rust
1.88 and needs 1.90; `main` says 1.92, for the mermaid library (P120). Found and not mended: an
ordinary CSV file of 5 MB holds the viewer for seven seconds (large-tables-open). A test program
that vanished in an agent's run was probably taken by `prune.py`, run beside it; two red runs side
by side took the disk to 46 GB.

**2026-12-26. The four demos of 0.3.** Andreas ran them on 0.2.0 from his laptop: code 3, code 6, git 2
and ext 3 are closed. Three stories for release 5: callers-list-fills-itself, send-says-what-happened
(a pairing told as "ended by a signal", a refusal not told at all) and send-picks-the-pane, since
nobody will type what pairing takes today.

**2026-12-26. 0.2 is closed in the plan.** Andreas asked for it, for clean bookkeeping. Release 2,
release 3 and term 5 are ticked; their 32 open stories (80 points) moved, unfinished, to three new
milestones of phase 5: release 4 (installing without cargo), release 5 (after 0.2.0) and term 6
(platforms after 0.2.0). What was not checked at the milestones' end is in release 2's notes.
The same day, in a session beside: 0.4 was planned anew (P118): mermaid, mathematics and images first,
language servers and `TAGS` in 0.5.

**2026-12-26. Releasing, after 0.2.0.** Andreas asked for release notes from the next publish on, and
`docs/releasing.md` now separates a normal release (automated but for his go-ahead) from the first
publish. "Trusted Publishing Only" is on for all 23 crates, by a script on crates.io's API that he ran
with a token of his own; crates.io answers 403 to `curl`'s own User-Agent. That was the last criterion
of **crate-publish**. The number of crates stays: above 30 a release no longer fits in one burst.

**2026-12-25, late night. 0.2.0 is published.** Andreas tried the Windows viewer by hand, nine steps,
all as expected, and gave his word before the night. Merged first: **editor-key** (`E` opens the
editor, P117), **ci-mac-lint**, **search-finds-empty-lines** (`/^$`), **pty-open-again-macos** and
**window-keeps-cursor-row** (found by a random test; it was not about large files but about a search
cancelled after the cursor mode ended). The opus review of the search compared 257,000 random steps
with `main` and found that every key took up to seconds on a long run of empty lines in a code block;
mended before the merge. The commit of 0.2.0 passed every required job, but in the run of its tag
`windows` failed: a test read the screen twice and caught it between two drawings. Shown by 439 runs
of the old test (25 failed) and 374 of the mended (none), then the job was run again on the same tag
and passed, and GitHub published (**windows-viewer-test-race**). Two builds side by side took the disk
to 13 GB once.

**2026-12-25, night. The security of links on Windows, before 0.2.0.** Merged:
**windows-config-file**; **windows-no-file-hyperlinks** (P115: no `file:` link is written there);
**musl-two-slashes** (the musl job was right: `//x` and `/x` were two documents there); and
**windows-open-judges-the-file**, found by the opus review of the second: `user.open_with`
opened a `.theme` file by its short name, seen on GitHub's Windows. The documentation says that
there is a viewer on Windows, and what was tried by hand. The test of the query `CSI c` waits
for the answer, since the Windows console never passes that query on; it fails with a viewer that
asks nothing. Windows Terminal makes written-out `file://` text clickable by itself: documented,
not ours to stop. A full suite failed once on a rule of our own (no `temp_dir()` in tests), and
a red check after a suite in the same worktree made its `target` 114 GB.
The full CI then failed on `windows`: a test hung. The stacks of a hung process, taken by a
debugger on GitHub's Windows, showed `notify` 8.2.0 reading on a handle that it had closed and
that Windows had given to somebody else (**notify-closed-handle**); 5,578 runs with 8.2.2 did not
hang. Andreas's brother saw a newer cargo warn of the manifests' `homepage`: removed.

**2026-12-25. 0.1.1 is published, and Windows is mended before 0.2.0.** Andreas's brother
installed 0.1.0 on macOS 27 and saw the screen a row off in Apple's Terminal, which prints
the `p` of a question it does not know (**questions-before-the-frame**). GitHub's Macs had
hidden it: a light background makes pathlamp draw everything again. 0.1.1 has that and
**windows-open-runs-nothing** (Windows runs `LICENSE.exe` when asked to open `LICENSE`), from
a branch on the tag; the first publish by GitHub's trusted publishing. An opus review of
the Windows viewer found that and four more: **windows-programs-found**,
**windows-cmd-finds-its-own**, **windows-ctrl-c-in-a-program**, windows-file-links. Also:
**windows-plain-paths** (its review found five faults), **windows-ctrl-break** (its review
seven), **yanked-crates-fail**, **narrow-quoted-code-cell**, long-line-budgets-on-runners (in
times a reference). Every Windows story was seen red and green on GitHub's Windows from
temporary branches. Later the same day: **keys-never-wait-for-a-search** merged;
**windows-no-uninvited-contact** (showing a document made Windows contact every server its text
named, up to 16 times each; seen on GitHub's Windows, mended, reviewed); **windows-config-file**
finished on its branch; windows-file-links implemented, then put off by its review (P115).
The disk ran low three times and full once, and a prune took a test program from a stress
run under way.

**2026-12-24, night. pathlamp has a viewer on Windows.** Andreas installed 0.1.0 on
Windows 11 and met the refusal; the viewer was planned for 0.2.0 (P113) and built the same
evening: console modes, input as records, capabilities, the viewer. It worked the first
time it ran on GitHub's Windows, where a branch with a probe workflow gives an answer in a
minute. Left there: his own try, `\\?\` paths, Ctrl-Break. Also merged:
**search-only-what-is-shown**, **vte-terminals**, **marks-of-a-chopped-long-line** (a dot
on a line of 1 MB: 1.4 s and 2.9 GB to nothing; its review ran 9,000 random sequences and
found one fault, and three of `main`'s). **keys-never-wait-for-a-search** is written; its
review found that a growing document starved a slow search, which is being mended.
**narrow-quoted-code-cell** turned out to be code spans with wrong places at every width,
not a matter of narrow windows. The publish rehearsal is held: a time limit failed on the
Intel Mac. The disk went down to 31 GB with three builds at once.

**2026-12-24, late evening.** After the publish: **search-takes-a-pattern** (`/` is a
regular expression, P110; two reviews against `less` and vim),
**search-matching-linear**, **version-says-the-commit**, and P112 (a publish waits for
an Intel Mac, not the arm64 one). The review of the patterns found that one can hold
the viewer for half a minute: search-does-not-freeze, designed and split into five.
Publishing from GitHub is set up: trusted publishing for the 23 crates (a script on
crates.io's API), the tag ruleset, the environment. Andreas tried 0.1.0 in Ptyxis on
Arch: works, plainer than need be (vte-terminals).

**2026-12-24, afternoon and evening. 0.1.0 is published.** Andreas ran the loop from
14:23 to 17:27 UTC. macOS cost the morning: GitHub had almost no arm64 Macs, so the
suite ran on Intel ones from temporary branches; a race in a test, time limits too
tight for them (budgets-on-slow-macs: ratios to a reference now), and a test program
that died once without a word (test-program-died-on-macos, 312 runs since without
one). Merged after the publish: **resize-keeps-match**, **panes-keep-match** (one
rule: the place in a line holds until the cursor leaves the line; a copy leaves it at
the start of the selection, as vim), **changed-line-with-new-number**,
**red-killed-leaves-builds**, **budgets-on-slow-macs**. Decided: P110 (`/` takes a
regular expression, literal search to the backlog), P111 (what the parts of a version
number mean).

**2026-12-24, forenoon.** Merged: **column-kept** (command-prompt-keeps-column,
cursor-mode-end-told), **search-repeats** (`n` in the direction of the search, an
empty line repeats it; compared with `less` 668 and vim 9.1),
**typed-and-reloaded-place** (typed-place-after-resize,
reload-character-above-top) and **made-with-ai** (P109: copyright Andreas
personally, the use of AI said in the READMEs, `--help` and
`--acknowledgements`). The second opus review of the place stories found that a
long line with its records in another order stopped the viewer for 3 to 14 s: the
search for common text was rewritten and bounded, and reviewed again. A red check
killed on purpose left old builds that an agent's tests then used
(red-killed-leaves-builds). Three builds side by side took the disk to 18 GB:
superseded test executables are to be deleted between runs, about 40 GB each
time. Seven stories filed. The publish of 0.1.0 is prepared: dry run and trial
install passed, Andreas has his token.

**2026-12-23.** The opus review of 2026-12-22's merges: nothing to revert,
five stories filed. The weekly stress, the first in the container: 10 of 10
in 2 h 57 min. Done: **stdin-read-on-loop** (grown from 3 to 5 points: every
command that reads a path had the fault, three of them also with `-` open;
the stream moved into `Open`, and one function decides what `-` is),
**code-prepended-marks**, **code-wrap-cell-cost** (code blocks laid out 1.6
to 1.9 times slower since the day before; back to the old times, with an
early answer in `joins`), **map-compact-oracle-code** (found
align-joined-marks) and **history-corners-review** (two reviews found three
regressions; the prompt's entry is now held by the history itself, not
looked for by its content, which also fixed Escape with a full history).
Filed from the reviews: reopen-in-one-request-stale, stdin-is-the-terminal,
file-named-dash, run-batch-reads-dash. In the afternoon:
**rule-in-container** (the `map_compact` oracle had the old rule and would
have failed in a random case some day), **replaced-results-and-abort-place**
(a file opened again during a search is searched again, as by a reload; the
orchestrator's first brief said to drop the match, and the implementer
stopped at the test that contradicted it) and **align-joined-marks** (source
found character by character, not grapheme by grapheme). Filed from them:
goto-open-generated, align-older-losses. The day's layout merges were
reviewed in the afternoon: one rare regression, the rest the same as before
on 9 million random layouts. Later: **back-to-filtered-directory** (a filter
or a collapsed folder hides a place and does not lose it; two rounds),
**stale-mark-after-reload** (found by a property, could fail CI by chance),
**file-named-dash** and **align-older-losses**: a first version read alt text
with a second parser of 400 lines in the layout; the orchestrator changed the
document model instead (an image holds the pieces of its alt text), and that
went. Filed: inline-markup-quadratic, inline-places-parser,
follow-hit-in-stdin. The disk fell to 14 GB with two worktrees rebuilding
everything; one build was deleted in time. CI passed on Linux and Windows;
GitHub had no macOS machine, two days in a row.
In the evening, with Andreas's three decisions (P104 to P106):
**stdin-is-the-terminal** (covers `pathlamp -` at a terminal too),
**inline-markup-quadratic** (100 kB of markup in a cell from 8 s to under
0.2 s; the same result as before on 5 million random documents),
**follow-hit-in-stdin**, **escape-after-origin-closed**,
**list-cursor-by-entry** (the review found a subtraction below zero, and
back-keeps-cursor-entry), **inline-places-parser** (found two more faults
with one root, comrak not counting some line endings:
places-after-definition and places-after-multiline-link),
**goto-open-generated** and **run-batch-reads-dash**. Andreas asked for Ink
scripts: in the backlog. In the night: **places-after-definition**,
**places-above-crlf-table** (a paragraph right above a table in a CRLF file
had no places at all) and **places-after-multiline-link**, which replaced four
repairs by one map of a block's joined lines, made safe for any place comrak
may give (54 million hostile documents, no panic);
**heading-step-at-last-line** and **format-and-abort-place** (the review found
a jump taken for the end of a search, and all matches read on the main loop;
the session now numbers its searches). Twice an implementer stopped at a wrong
acceptance test, rightly.

**2026-12-24.** The night went on. The parser: **escaped-pipe-above-table**,
**cells-without-leading-pipe**, **front-matter-after-bom**; every known
misplacement but three contrived ones is gone, and no file made the parser
panic in some 100 million documents. Layout: **table-bars-ambiguous-wide**,
**frozen-column-in-container** (the orchestrator found by reading that a task
item starting with a heading lost its box). Search: **search-place-mode-off**
(one rule for the place a search began at) and **search-prompt-gives-back**
(only an accepted search is the last one). **reload-then-command** with
**reopen-in-one-request-stale**: commands of one request behave as sent one at
a time (`docs/command-api.md`). **smoke-test-busy**: a flaky test of xtask, 18
of 7,552 runs, now none. Each of the four reviews before a merge found
something that the implementer's own comparison had not: compare by
invariants (a twin viewer) as well as with `main`. The red check once ran past
ten minutes and overlapped an implementer started too early: wait for its end.
In the early morning: **marks-after-reopen** and **toc-blank-after-dir-pane**
(results of jobs lost behind the directory pane), and
**back-keeps-cursor-entry** (P107: a history place holds the top row and the
cursor's row; right in 99.8% of random returns, 58% before; the frozen oracle
of the window tests had to learn the rule). Andreas decided P108: `n` and an
empty search line as `less` and vim do. A reviewer deleted
/var/tmp/pathlamp-tui-* by a pattern while suites ran; nothing failed, and the
briefs now say: delete by exact path.

**2026-12-22.** The first session in the incus container (Ubuntu 26.04.1,
kernel 7.0.0-48, rustc 1.98.1, 30 CPUs already pinned to 0-7,10-31). The
checks of the handoff passed; tmux was missing (Andreas installed it) and the
ssh key no longer needs `ssh-add` (no passphrase). The baseline full suite
failed once in `ansi_input` (a short needle found in the temporary
directory's random name), and the CI run of 12-21 had failed in
`map_compact` and `tags_hostile`: filed and done as
**ansi-input-random-ok**, **map-compact-mark-after-wide** (the oracle of the
test was a copy of `src/` from before join-within-run; the oracle was
brought up to date, no change to `src/`) and **tags-hostile-on-runners**
(the lookup found the end of a 2 MiB first line once per entry; 70 times
cheaper; ticked after five CI runs). Done too: **code-wrap-joined-cluster**
(the writer's exception never applied to a framed row; the orchestrator
fixed the premise), **table-wide-divider** (an untested change to the
heading rule taken out and filed as **ambiguous-wide-rules**, also done),
**panes-random-panics** (its review found the first fix lost the directory
pane's place on close and open; fixed in `show_held` instead; the property
runs 64 cases unless `PROPTEST_CASES`, 2000 took 251 s),
**marks-behind-help-test-race** (the watcher reloaded the test's write a
second time; `wait_git` now gives up after 20 s; `git_marks.rs` had the same
pattern), **long-line-not-ascii-heights** (rows counted without laying
out, `line_units` in pathlamp-text; 1.5 s to 80 ms in release) and
**history-closed-corners** (its review: nothing that blocks; filed
**history-corners-review** and **stdin-read-on-loop**). Disk fell to 57 GB
once; `main`'s `target/debug` was deleted. Andreas stopped new work for the
day.

**2026-12-21.** After the upgrade (Ubuntu 26.04.1): the two stories under way
finished, nothing new begun, before the move to an incus container.
**reload-while-typing**: the two regressions of its review fixed; the next
review found that the first fix moved the cursor after a resize of both
width and height, so it was replaced by a simpler rule (a view moved by
something other than typing is held), and a third found nothing that blocks.
**history-pane-stale-entry**: P102 implemented; its review found Back stuck
at, or the session stopped by, a closed document that cannot be opened again,
which led to P103 (Andreas: closing it removes its entries), and the review
of that found that closing the help lost the place it was opened from. Two of
the writer's tests had a wrong premise and were corrected; a test's claim
"as on `main`" is now run on `main` before the implementer starts. The disk
fell to 26 GB free during `xtask red` and stopped a review: a worktree's
`target/debug` is deleted between steps. The plan's totals were 92 points
behind and were counted again. Filed: **typed-place-after-resize**,
**history-closed-corners**, **marks-behind-help-test-race**.

**2026-12-20.** The first CI run with the reload stories (50602164190) failed
in four jobs. Three causes were in the tests (**ci-failures-2026-12-20**);
the fourth, a random case on `linux-musl`, led to a real bug, **table-cell-width-per-run**:
the test helpers measured a line as one string and had hidden that cells,
and wrapped lines in general, were not measured as they are drawn. Run
50621026059 was green in every job and ticked the first; **cursor-definition-index-race**
was ticked too. **search-return-place**: Escape from a search goes back to the
text it began at; two reviews before the merge found three regressions that
the tests had missed. **pane-close-place**: the directory pane and the help
give back the place. CI jobs end after 75 minutes.
**history-pane-stale-entry** led to P102 (Andreas: opening another document
is a jump); its tests are written. **reload-while-typing** is implemented and
its review says fix first. Both are on their branches, the day was cut short
by an upgrade of the machine.
A `.git` that a Codex sandbox makes in `/tmp` for a tenth of a second broke
two test runs: suites now run with `TMPDIR=/var/tmp`. Two acceptance tests had
a wrong premise (a message left by a command, not by a key), and viewers that
watched their file failed now and then. Filed: **reload-while-typing**,
**search-place-mode-off**, **format-and-abort-place**,
**reload-character-above-top**, **table-wide-divider**,
**code-wrap-joined-cluster**, **history-pane-stale-entry**,
**toc-blank-after-dir-pane**, **panes-random-panics**.

**2026-12-19.** CI results of two days: run 50277223886 green, which
ticked term 5's **macos-format-budget** (five runs); run 50036947085
failed on two intermittent tests. Both were the tests' own setup, proven
with scratch delays and fixed: **serve-test-waits-for-bind** (the socket
accepts before binding is over) and **unwatch-test-late-event** (FSEvents
delivers the setup write late; two more `watch.rs` tests had the same
weakness).
In the afternoon run 50473976074 ticked **implicit-links-budget-on-runners**
and, by a test that failed, led to a real bug: a reload moved the screen
and could move the cursor. The rest of the day went to keeping the
reader's place, split roles throughout: **reload-keeps-screen**,
**reload-place-while-formatting**, **reload-place-regressions** (two
regressions of the first, found by the day's review),
**reload-place-markdown**, **reanchor-repeated-line** (a blank or repeated
line is told from its twins by the lines around it),
**relayout-keeps-place** (change marks, options, a resize: one mechanism,
`held.rs`), **goto-bottom-long-last-line** and **reanchor-twin-below** (a
regression of reanchor-repeated-line, found by the evening's review).
Replayed on this repository's history, 795 of 112 655 lines near a change
go to a wrong place (838 before the last of them). Decided on the way: a
resize keeps the text, not the row number; `bottom` is the last row; a
line with nothing changed above it keeps its number.

Tests that failed now and then: **cursor-definition-index-race**,
**record-cursor-random-42**, **tmux-record-marker-rejoined**, fixed;
**long-line-budgets-on-runners** (bounds from measurements), waits for CI.
Four acceptance tests had wrong premises that the orchestrator's red check
did not show: read the failure messages, not only the result. Filed:
**search-return-place**, **pane-close-place**, **heading-step-at-last-line**,
**reload-then-command**, **long-line-not-ascii-heights**.

**2026-12-17.** Andreas said "go ahead" on the morning's status and
asked to "renice all tests" mid-morning (now `nice -n 19 ionice -c3`
everywhere). CI run 49880498835 (yesterday's `main`) ticked eight
stories (release 2 unwatched-on-macos, socket-at-lock-file-macos; term 5
macos-clipboard-tests, macos-short-temp-paths, macos-kill-group,
macos-pty-harness, windows-pipe, windows-session-rename) and found three
failures: a U+0600 width bug (**chopped-measure-prepend-tab**, then
**builder-prepend-tab** and **join-within-run**: one width rule, the
row as drawn, joins only within a style run and a row), FSEvents'
late events (**watch-setup-events-macos**, then the two reviews'
**watch-stamp-as-read**, **watch-event-burst** with git's "racily
clean" rule: a read within 2 s of its mtime is decided by a hash,
**watch-read-gaps**), and the formatting budget on arm64
(macos-format-budget grown). Later runs found **reask-job-collected-early**
(a test-ordering race on macOS), **implicit-links-budget-on-runners**
(a slow runner; then `--show-output` so CI logs carry timing tests'
measurements) and **scripts-wc-macos** (macOS's padded `wc`; the
orchestrator first fixed only the guide's copy and broke
`scripting_guide` in run 50019912104). Performance: the turn that
weaves found links in went from 20 ms to 5 ms in release
(**weave-links-within-a-frame**, split, and **weave-links-without-copy**:
the detection job weaves its own copy, the session shares it; a new
`cargo xtask bench` step holds it to 16 ms), **woven-lifetime**.
Mutants: code 6 reruns clean (**data-check-mutants**, **core-mutants**
ticked); ext 3's first full run of platform, term, core, tui and
pathlamp, 14 survivors killed by tests, **ext-3-mutants** ticked; no
orphaned servers after the whole run (**test-server-dies-with-test**
ticked; 25 before). Two opus reviews (findings filed and fixed the
same day). Run 50023628626 was the first fully green run, macOS
included: term 5 **macos** ticked, its `continue-on-error` removed.
Phase 5 (0.3) has every story done; its four milestones wait for
Andreas's demos. Full suite on `main` 676 of 676 (712a739d).

**2026-12-16.** Andreas answered the open questions: the TDD process
was left to the orchestrator, which decided **P100** (two loops, two
agents for every story with behaviour: the writer's acceptance tests,
then the implementer one red, green, refactor at a time); **P101**
FSEvents on macOS; invalid XML opens like JSON (code 6
**format-xml-claimed**). No demos today; release 2's rest later.
Merged 21 stories between 07:58 and 10:42 with no waiting:
release 2 **changes-on-macos** (ticked: `changes.rs` passed on macOS
in run 49739070710, 22 failing executables down to 13),
**socket-lock-file** ticked on the same run, **search-headings-scratch-race**,
**silent-exit-error**, **mux-smoke-zellij-flaky** (zellij 0.45.1
panics at start under load; the test retries), **reload-unchanged-quiet**,
**kill-group-eperm-bounded**, and unwatched-on-macos and
socket-at-lock-file-macos (merged, wait for macOS); term 5
**windows-pipe** (the control socket as an owner-only named pipe,
smoke green on Windows in run 49744095278; `serve` had exited silently
there), windows-pipe-server-check, windows-session-rename,
**windows-server-check-message**, **tty-select-macos-only**, macos
split into five stories (clipboard tests, temp paths, kill group,
format budget, PTY harness: `poll` on `/dev/tty` hangs foreground
commands on macOS) and its local parts; code 6 data-check-mutants. The
day's opus review found no serious defect and three stories (EPERM
could block `kill_group` on Linux; `select` limits descriptors to
1024; an elevated server's refusal message). Weekly stress on `main`
10 of 10. Mutants: code 6 `pathlamp-data` (68 survivors, then 22, of
them 11 equivalent), layout, core, tui (stopped at 19:25); ext 3's
ext, config, command, rpc. Andreas switched `gh` to his day job's
account at about 09:20: no push, no CI since; the `andreaskalin` token
cannot push workflow changes. The orchestrator then sat idle from 12:40
to 17:37 waiting on the mutants script's end (lesson in the time
measurement). Andreas found `#` shows nothing in markdown (by design
since 2026-10-07); line numbers in markdown went to the backlog, after
0.3 ("complete 0.2 and 0.3 before adding features").

**2026-12-15.** Andreas asked where the time goes; measured (transcripts,
an agent's reading of 124 bug stories): waiting for his "continue" took
2.5 of 9 hours, `xtask red` ran the whole suite per red commit (about
80 hours summed), about 24 stress runs found five flaky tests and no
product bug, reviews twenty product bugs. He adopted all seven
proposals: no idling, the full suite once per story, weekly stress, a
daily opus review, and three stories, all merged the same day:
**red-touched-crates** (red 25-90 s), **ci-affected** (`ci --affected`;
a leaf crate 51 s against 4 min) and **test-server-dies-with-test**
(PR_SET_PDEATHSIG; criterion 2 waits for the mutants run). The code 6
mutants run left 25 orphaned spinning servers (load 33 all day); they
were killed and the run was interrupted at 526 of 608 `pathlamp-data`
mutants by a SIGSTOP of its script (code 6 notes). Merged and ticked
in release 2: macos-tests-second-pass (the macos job to confirm),
long-line-layout-cost (the window counts pieces; a chopped window
kept too long fixed), long-line-non-ascii-cost (stopped by its rule),
chopped-turn-cost, sideways-reach-cost (P99, exact count; pathlamp-text
optimised in debug), ci-affected-gaps and boundary-property-units (the
day's review), viewer-panic-test-race (a product bug: the panic hook
ran no cleanup while another thread held the lock), lock-file-edges
(stress 10 of 10 scoped, 42 min). In the evening (split roles each, contracts written first): ext 3
**session-title**, **send-panes-zellij** and **send-panes-tmux** (all
ext 3 stories done; its demo `untracked/demos-2026-12-16.md`, tried
headless), and release 2 **send-target-fixes** (the second review of
the day: a resolved tmux target rewrote more than the target; two
pairings in flight). Run 49486903909's macOS job confirmed two of
macos-tests-second-pass's fixes; `file_list` went to term 5 macos.
Andreas asked why red commits come in rows; Fable's second opinion is
in `untracked/tdd-red-batches-2026-12-15.md`, and he holds that test
writer and implementer stay separate. `main` pushed at e173437d after
a full suite.

**2026-12-14, late evening.** Andreas fixed GitHub: `gh` back on
`andreaskalin`, the SSH key added; he pushed `main`. Run 49359144239:
windows passed (its `continue-on-error` removed), macOS down from 32
failing executables to 23; term 5's windows and
macos-test-assumptions ticked; two bugs filed from the run
(macos-tests-second-pass; url-property-tag-characters, fixed). code 6
finished its stories: format-large-job (stress 10/10), format-outline
(own slot and job; contract rows written), format-jsonl. A budget test
failed once at load 26 and now measures at the 64 KiB default. The
Region Stockholm contract was checked: no claim on pathlamp.

**2026-12-14, afternoon and evening.** Term 5's windows merged (job =
build + smoke; cross-check without default features, the grammars
being C); its tick waits for GitHub. `main`'s stale `target/` (from
before the rename) was cleaned, 168 GB; that also removed the release
binary Andreas's `pathlamp` shell function runs, rebuilt since. code 6
adjusted (24 -> 42 pts, 11 stories), P97: crate `pathlamp-data`, key
`=`, questions 3-13 as recommended; contracts written. Ticked:
format-json-plan, outline-by-offset, format-json-layout (split roles),
view-format-command, format-auto (checked against 400 real JSON
files), format-xml-layout (split roles; question 14 opened),
format-key, format-copy-source. format-large-job measured a formatted
line at 15 ms per 64 KiB in release: `format.max_line` lowered to
64 KiB; its tests then set their own cap; stress running at 19:00.
Release 2: config-issues-in-line-order (red shown with the crate
alone; `xtask red` builds the workspace, where the bug cannot show),
go-to-end-of-long-line, send-ui-temp-leftover, long-line-pieces (P98:
seams accepted, one row per piece unwrapped) and help-wraps (Andreas
found the help unwrapped) ticked; long-line-layout-cost adjusted and
split. A viewer panic test failed once under load (release 2 notes).

**2026-12-14, morning.** `cargo xtask stress` on `main` passed 10 of
10: parallel-test-binaries ticked. Term 5's macos-test-assumptions was
adjusted, built by a sonnet agent and merged (ci, fmt, clippy, red 3 of
3); its tick waits for the GitHub `macos` job. `main` had been red
since e72b554f (the windows job's comment lost its plan file); fixed.
`mouse_follow`'s macOS failure went to changes-on-macos. The push and
the CI run were stopped: `gh` had switched to `andreaskalin-rs` (his
day job; one refused dispatch and two read-only lookups went out under
it) and GitHub refused the private SSH key. Andreas will separate the
accounts with LXC containers in another session.

**2026-12-13, night.** Andreas renamed the folder to
`~/devel/pathlamp`; Claude's memory and session history were moved to
the new project key. The macOS and Windows failures of GitHub run
49141697471 were sorted by cause in term 5's notes. macOS: the watcher
(release 2's changes-on-macos), `pbcopy` and the PTY harness (term 5's
macos), and wrong Linux assumptions in the tests, a new story
macos-test-assumptions (3 pts). Windows: the known gaps; term 5's
windows already decided the job runs build + smoke (question 11), so
no new story; the `continue-on-error` comments in
`.github/workflows/ci.yml` name these stories. windows-xtask-exe-lock
ticked (its test step ran on Windows).

**2026-12-13.** Andreas chose the name: **pathlamp**, the full name
everywhere (P94). He set up `gh` as `andreaskalin` and an SSH host
alias `github-private` for his private key (plain `github.com` keeps
his customer key). The plan check had been failing on stale point
totals in the plan's READMEs and milestone files; recounted. He
warned that the old rename script (untracked, 2026-10-18) might be
out of date; checked against the tree and fixed (paths named codeless
outside `crates/`, the plan's history kept, worktree check, `git add
-u`, no GitLab step), dry-run in a scratch worktree, then run by a
sonnet agent: release 2 **rename** merged (three script commits and a
fix-up for the idea-review snapshots, which keep the fixture's
"codeless"). Verified by the orchestrator: fmt, clippy, `cargo xtask
ci`, `cargo deny check`, `plan/check.py`, `cargo xtask red
--allow-none`.

**2026-12-13, late evening.** Andreas let the worktrees be cleaned up
and gave two more hours. Merged and ticked: **panic-message-sanitised**
(split roles; while the terminal is entered a worker's panic writes
nothing, its message is printed sanitised after leaving; pathlamp-term
owns the panic hook and may use pathlamp-text, both contract changes by
the orchestrator) and **window-test-underflow** (the orchestrator's own
one-line fix: lines added to docs/architecture.md made a test count
below line 1). The evening run (49141697471) showed the Windows test
step running (windows-xtask-exe-lock works) and, with every failure
visible at once, 109 failing executables on Windows and 32 on macOS:
term 5's work, to be planned, not one story per run. It also showed a
regression of parallel-test-binaries: two tests that build `pathlamp`
with default features (xtask's docs test, the pty harness) raced the
build without tree-sitter; fixed in runner-cargo-race (they run alone).
New: code milestone 6, **formatted data** (JSON, XML; before 0.3;
formatting on its own only for minified files; Andreas). His index
cache cleared.

**2026-12-13, evening.** CI cadence decided (P96): GitHub runs daily,
on demand, on tags and pull requests, not on every push; the publish
job needs every check job; CI per push may come back in maintenance.
Routine checks (fmt, clippy, xtask ci, deny, plan check, xtask red) are
pre-approved, even after an agent's run was refused (twice, haiku
agents). Merged and ticked in release 2: **github-move**,
**search-budget-on-runners**, **clippy-macos**,
**fmt-windows-command-line**, **agent-recipe-macos** (socket path 104
bytes against macOS's 103), **bookmarks-state-macos**,
**xtask-tests-windows** (widened: every Windows compile error listed at
once with `--keep-going`; 10 files, 5 tests, 9 helpers guarded),
**ci-windows-lint** (`cargo xtask ci` lints for Windows when the target
is installed), **tests-write-user-state** (the leak was the symbol
index cache; a session caches nowhere unless the binary says),
**build-disk-size** (a clean build's target/ 72 to 37 GB),
**server-tests-macos** (24 of 36 server tests at or over the macOS
socket limit). Merged, not ticked: **windows-xtask-exe-lock** (xtask
builds into `target/xtask`; waits for the Windows job),
**parallel-test-binaries** (test step 392 s to 112 s; waits for stress
10 of 10, not run in the evening). The orchestrator once merged on an
unread failing exit code (a temp leftover in build-disk-size's
verification); undone, rerun green, the exit code is now read first.
New: **changes-on-macos** (kqueue cannot watch a tree; ⚠️ Andreas
chooses FSEvents, kqueue per file, or off).

**2026-12-13, later.** Andreas's settings, cache and state moved to
the pathlamp directories; the `pathlamp` alias now a function that
finds the release build under either folder name; `../codeless-wt`
emptied of old logs and renamed `../pathlamp-wt`. Found while moving
the state: a plain `cargo test` writes the reader's state (release 2
tests-write-user-state). Release 2 **github-move** merged and `main`
pushed to GitHub (`origin`; GitLab kept as `gitlab`); P95: three-part
versions, `0.N.0` when release 0.N is done, the first publish when
Andreas says. The first GitHub runs failed every suite job; fixed in
turn: git's ownership check in the containers (system-wide
`safe.directory`, since xtask gives the tests their own HOME), zombies
without an init process (`options: --init`, ci-container accepts it;
red first), and three bug stories merged: **sym-tests-without-tree-
sitter** (tests asserted tree-sitter's answer in the build without
it), **layout-ceiling-arm64** (one long line laid out in quadratic
time, 8 s for 5 MB; split roles after the fact: the fix set aside, a
test writer's ratio test red at 9.2x, the fix on top), and
**search-budget-on-runners** (the budget holds for the median key, the
slowest twice; runners are 2-4x slower). clippy-macos and
fmt-windows-command-line wait, their jobs `continue-on-error`.

**2026-12-12.** Andreas said "continue". Merged, each verified by the
orchestrator (fmt, both clippy runs, ci, `cargo xtask red`; stress where
the story touches sockets, signals or dispatch): release 2
**panic-hook-terminal** (stress 10 of 10), **paste-start-split** (split
roles; the orchestrator fixed a test helper that kept `Ignored`
tokens), **search-keystroke-cost** (a key into `/` on 50 000 lines:
1.3 s to 60-106 ms debug, 200 ms to 1-13 ms release; the cost was
`view::follow` laying out again and `nav.breadcrumbs` parsing again),
**search-budget-test-hang** (found when `cargo xtask red` hung twice
for hours: the test waited in a turn for an event already handled;
stacks with an unpacked `eu-stack`), **keys-feed-nested** (route (d):
the registry lent to a temporary `Session` in the `keys.feed`
handler; split roles; the orchestrator fixed the bound-key property,
which bound `f12` in one viewer only; stress 10 of 10),
**implicit-links-first-cost** (4 s to under 5 ms on the turn that
collects no links; the `Any` field replaced by a `Document` re-export
from core), **socket-lock-file** (a lock file per session beside its
socket; stress 10 of 10; merged, not ticked: AC1's macOS half waits
for CI), **record-cursor** and **record-selection** (split from one
8-point story after an opus plan; split roles; the orchestrator fixed
two of record-selection's tests the implementer showed wrong; the
keymap now lets `select` directly above `record` fall through to it)
and **current-document-cost** (35-99 ms a turn to 0.05-0.2 ms in
release; the orchestrator set its test's debug bound to 100 ms so that
`cargo xtask red`, which runs debug builds, sees it red). The
orchestrator wrote the contract rows for socket-lock-file
(`docs/command-api.md`, Discovery) and the record view
(`view.column`, `view.record`, `sel.start`, `sel.get`, Keys). Defaults
taken, for Andreas to reverse: a selection in the record is values
only; `j` after a drag steps a row; the budget of one key in `/` is
50 ms release, 400 ms debug; a record with no values refuses the
cursor (record-cursor-empty-row). New stories: implicit-links-first-cost,
search-budget-test-hang, implicit-links-relayout-cost (measured, route
chosen), current-document-cost, record-view-scroll,
record-cursor-empty-row. **Andreas decided P93: the repository and CI
move to GitHub (his private account `andreaskalin`), no mirror,
together with the rename**; the name is pathlamp or ghostwalk, his
answer on 2026-12-13. He created the empty repository
`andreaskalin/pathlamp`. In the evening (two worktrees): merged
**record-cursor-empty-row** (error 1002, kind `view.no_value`),
**implicit-links-relayout-cost** (split roles; the height pass capped
at 64 KiB of source, kept across a reweave; 784 ms to 70 ms debug, 123
to 21 ms release; at 80 %, 2.4 s to 95 ms, 363 to 26 ms) and
**implicit-links-turned-on** (found by that story's test writer). An
agent wrote `untracked/demos-2026-12-12.md`, tried headless. The
orchestrator drafted github-move (5) and updated rename for
2026-12-13. An opus review of the day's merges found four bugs (all
filed): two regressions of paste-start-split (a CSI split after `ESC
[` typed as keys; a given-up paste start that never expired), both
fixed the same evening in **paste-start-expiry** (split roles; red 3
of 3), and **implicit-option-dir-pane** (merged); panic-message-sanitised
and lock-file-edges wait. Andreas agreed build-disk-size (debug
line-tables-only; no incremental for red and stress). Measured ci on a
quiet machine: the build from empty 52 s, the 638 test executables run
one after another for about 7 minutes; the day's 30-60 minutes came
from parallel and repeated runs: parallel-test-binaries filed.
Seventeen stories merged in all.

**2026-12-11.** Andreas asked for step 1 of the handoff, as much in
parallel as the disk allows (two story worktrees). Merged, each
verified by the orchestrator (ci, red; clippy without default features
and stress where the story asked): git 2 **show-highlighting** (git 2
now waits only for its demo), release 2 **callers-list-stable** (opus;
red 4 of 4), **show-readable-date**, **results-no-underline**,
**follow-in-status**, **keys-feed-property-root**,
**outline-of-open-document** (scoped mutants: one equivalent
survivor) and **paste-into-prompt** (opus, split roles; red 7 of 7,
stress 10 of 10). Andreas decided callers and callees show call lines
when codegraph answers (code 3's notes). Reviews sent work back: an
opus review of callers-list-stable found a quadratic merge on the main
loop and a later answer that could replace another project's list
(fixed); follow-in-status ran `user.follow` after every command, which
a `[commands.follow]` declaration would turn into a program run per
key (fixed: it reads the state); paste-into-prompt found
`prompt.edit insert` quadratic (8.4 s for 64 KiB, now 19 ms) and a
paste that did not end a pending key sequence (fixed). The
keys-feed-sequence property also raced the index on `sym.*` keys:
they are left out of its pool. New release 2 stories:
results-back-in-history, definition-later-answer-shown,
paste-search-budget, paste-too-long-said. The demo file of 2026-12-11
covers code 3, git 2 and four release 2 stories; demo 5c of
2026-12-10 was corrected (`[send.kitty] match` is no key any more:
`user.send_pane`), and must run at a local kitty, not over et.
Later the same day, with more time: merged release 2
**results-back-in-history**, **definition-later-answer-shown**
(`sym.references` and `sym.outline` have no such gap),
**paste-search-budget** (tests only: within budget; it found
search-keystroke-cost), **session-name-unicode** (NFC through
`unicode-normalization`, already in the tree) and **panic-hook-socket**
(stress 10 of 10; it found panic-hook-terminal). ci on the merged
`main` green. paste-too-long-said (split roles; a review's off-by-one
was wrong: the end marker is 6 bytes) and panic-hook-terminal were
verified but for stress, which pins to CPU 0 and took about 2.5 hours
a run (slower while ci shared CPU 0). Filed paste-start-split (a
paste's start marker split over the ESC timeout is typed as keys).
The push failed again: the ssh-agent had no key.

**2026-12-10, morning to afternoon.** Merged, each verified by the
orchestrator: release 2 **keys-feed-sequence** (ci after merging
main) and **record-row-step** (ci, clippy without default features,
red 6 of 6; its side-finding criterion struck: `view.scroll`'s `line`
was right); a ci on the merged `main`. git 2's mutants finished: the
71 codeless-git timeouts came from a 20 s timeout (the baseline said
"0s test"); rerun with `--timeout 600`: git 19, tui 19, core 35
missed, all missing tests. Stories **git-2-mutants-git** and
**git-2-mutants-core** (sonnet, in parallel) added 38 tests; no bug,
red none allowed, ci and both clippy runs green; merged. Found: the
`doc.outline` path of an open non-source document is parsed from disk
(release 2 outline-of-open-document), and keys-feed-sequence's
property indexes the working directory and fails alone (release 2
keys-feed-property-root). The push failed: GitLab refused the SSH key.
Andreas asked, hypothetically, what svn, hg or cvs support would take:
the documents are neutral; the `git.*` names, `staged`, ignore files,
hg's repository config (code execution) and svn/cvs network calls are
the cost.

**2026-12-10, later.** Andreas ran the demos (one guide in priority
order, `--session demo` throughout): tui 12, git 1 and ext 4 ticked.
git 2 waits for show-highlighting (`git.show` has no syntax colours;
his answer: the tick waits). Preparing code 3 found callers-list-stable
(the list alternates between call lines and definitions). His findings
became release 2 stories show-readable-date, results-no-underline,
follow-in-status and paste-into-prompt (a paste into a prompt is
dropped: never built). The kitty send check (5c) waits for a fresh
kitty start. CI minutes are short: pushes use `-o ci.skip`.

**2026-12-09, afternoon.** Andreas asked for as much parallel work as
the disk allows. Merged, each verified by the orchestrator: ext 3
**session-names** (opus; red 8 of 8, stress 10 of 10; an opus security
review led to a non-blocking socket probe, so a suspended viewer with a
full queue no longer hangs every start, rename and exit, and to 1003
for a stray file), release 2 **option-did-you-mean** (red 4 of 4;
`codeless-keymap` now depends on `codeless-command`) and
**wrap-too-wide-says-why** (red 1 of 1). keys-feed-sequence and
record-row-step were reviewed by opus and sent back (a lost full
repaint and unknown parameters; the help's `q` closing the viewer in
the record view, window edges, cost per step) and wait for their last
checks. Andreas reported three problems with the record view and `W`
on a wide table; an opus agent found none a regression, he decided
(W says why and points to `x`; selecting works in the record), and
three stories followed (wrap-too-wide-says-why, record-row-step,
record-selection). Reviews also gave keys-feed-nested and
panic-hook-socket. git 2's mutants ran for git and tui; core was
stopped when the disk filled (twice, with other projects building);
targets of 100-156 GB per worktree are now the budget.

**2026-12-09 (Wednesday).** Andreas asked for status, then said yes
to starting with test-temp-dirs (release 2). Adjusted against the code,
it was far over its 5 points (about 300 test files in 15 crates built
temp paths by hand), so it was split by crate into five stories
(15 pts), with `tempfile` added to the workspace dependencies first so
the four conversions could run in parallel. Merged, each verified by
the orchestrator (full ci with a private `TMPDIR`, red): **temp-dirs-core**,
**temp-dirs-tui** and **temp-dirs-binary** (verified together, since
the tui's and binary's tests include core's `tests/git_support` by
`#[path]`; a review by opus found no early-dropped directory and led
to a per-process static fixture, unlock guards, short `cl-` prefixes
for socket directories and dead counters removed), **temp-dirs-rest**,
and **temp-dirs-guard** (red 2 of 2: `ci` runs its test step in a
private `/tmp/xt-XXXXXXXX` and fails on anything left; a `temp-grep`
step). Found on the way and fixed: **ptytest-replacement-char** (new
bug story, red 1 of 1): the PTY harness's vt100 screen model dropped
U+FFFD, so with an 18-character `TMPDIR` an external-policy test failed
every time; no user-facing defect. Also found: tests that ended while
a background index job still wrote into their directory. A full ci
run now leaves nothing in its temp directory (554 452 entries piled up
before). The conventions learned are in release 2's notes.

**2026-12-08 (Tuesday).** Andreas asked for status, then for as much
parallel work as the machine allows; he ran demos in the afternoon.
Merged, each verified by the orchestrator (full ci, both clippy runs,
red; stress where threads or child processes were touched): git 2
**status-refresh** (red 1 of 1), **diff-document** (split roles, opus
and opus; red 4 of 4, stress 10 of 10; one red-step test fixed by the
orchestrator in a commit of its own: its virtual screen was 8 rows,
too short for git's 8-line diff), **diff-look** (answer (a) of
question 7; red 2 of 2), **hunk-navigation** (split roles; red 4 of 4;
`codeless-markdown`'s `Slugger` made `pub` and shared), **gutter-marks**
(split roles, opus and opus; red 7 of 7, stress 10 of 10; the gating
of P90 reviewed by the orchestrator; a new class
`diff.changed.marker`), so every git 2 story is merged; code 3
**staleness** (red 2 of 2, stress 10 of 10), so every code 3 story of
the plan is merged; ext 3 **agent-recipe** (Andreas's check with
zellij 0.45.1 and Claude Code 2.1.339: one pasted input, `submit =
true` submits at once; written into the recipe and the research file)
and **send-pane** (P92: the pane is chosen per viewer with
`user.send_pane`, `pane?` on a send, no pane in `config.toml`, no
pane is an error); release 2 bugs **ctl-raw-empty-lines** (`--raw`
dropped every empty line of an array result; found preparing the
demo) and **list-code-block-range** (code indented in a list item
drawn as an empty box: comrak's end position; found by Andreas
reading a demo file). Contract edits by the orchestrator: `stale?` on
`Symbol` and the `sym.*` rows; the `diff` kind, `git.diff`,
`git.show`'s diff document; `user.send_pane` and `pane?` on the
sends. Code 3's milestone-end mutants run (d7cb883b) found 140
survivors; stories **code-3-mutants-core** (13 caught, 4 equivalent)
and **code-3-mutants-index** (the run had used `--test-package
codeless` only, so the index crate's own tests never ran; the story's
own scoped run found and fixed a real bug: a long line in a sorted
`tags` file hid the entries before it). Design of the send target with
fable (the notes of ext 3 hold the reasoning): P92 recorded; ext 3 gained send-pane,
session-names (default name from the folder, `session.rename`),
session-title (the name in the terminal title, Andreas's choice),
send-panes-zellij and send-panes-tmux (tmux first-class: codeless is
for the public). New release 2 stories: keys-feed-sequence (keys fed
in one call are resolved against the context at the start of the
call), option-did-you-mean (Andreas: a hint for a misspelt setting;
unknown settings are already reported), test-temp-dirs (a separate
session found 554 452 test directories in `/tmp`, which made the boot
wait over 2 minutes; the old ones were removed at the end of this
session). A demo file of 2026-12-08 (code 3, git 2 with gutter-marks) was
prepared outside git; Andreas reported on 2026-12-07's demos. His feedback on demos (literal
ordered steps, what happens and why) is in memory. Disk ran down to 54
GB once with three ci runs and a mutants copy at once: one check was
paused and an idle `incremental` cache deleted.

**2026-12-07 (Monday).** Andreas asked to resume, to run parallel
work niced (he works on the machine), and to keep the orchestrator to
orchestrating with subagents doing the work. Merged, each verified by
the orchestrator (red, full ci; stress where threads were touched):
ext 3 **send-adapters** (split roles; red 4 of 4, mux-smoke 4 of 4 on
tmux 3.8 and zellij 0.45.1, stress 10 of 10; one red test edited with
Andreas's leave: it compared `job.list` to empty after two sends,
but finished jobs stay listed (P19); `docs/releasing.md`'s publish
order gained `codeless-ext` after `codeless-text`); ext 4
**follow-mode** (the mouse criterion added, question 8 yes, 5 pts;
the feed's drain now returns what it published; red 1 of 1, stress
10 of 10; the contract row `user.follow` by the orchestrator); git 1
**git-1-mutants** and tui 12 **tui-12-mutants**, from the
milestone-end mutants runs of the morning (git 1: 16 survivors, all
killed; tui 12: 10 survivors, 6 killed, 4 argued equivalent, one more
found and killed); **serde-json-advisories** (serde_json 1.0.157 for
RUSTSEC-2026-0649 and -0650, published that day; `cargo deny` failed
on `main` until then). cargo-mutants' copy of the tree has no `.git`,
so codeless-core runs skip `fs_root.rs`'s working-directory test. The
first git-1-mutants agent was stopped by the harness (no safety
verdict) and finished by a second; it had killed the other mutants
agent's waiting script in a shared scratch folder, so agents now keep
their scripts in folders of their own and take
`/tmp/claude-1000/codeless-mutants.lock` for each mutants run (the
wait for stress is `pgrep -f '[t]arget/debug/xtask stress'`).
In the afternoon and evening, Andreas present: ext-4-mutants (19
killed, 3 argued equivalent; stress 9 of 10, a `serve.rs` sigterm test
failed once under load and then passed 20 of 20); ext 3 **send-ui**
and **send-adapters-kitty-wezterm** (merged before his kitty check, at
his word; an existing test helper edit kept with his leave); code 3
**tags-provider** and **codegraph-provider** (stress 10 of 10; tests
use a stub codegraph only); release 2 **tags-pattern-bounded** (found
by the review of tags-provider: the lookup ran on the main loop with a
naive substring search over an untrusted `tags` file),
**query-test-path-independent** (a test failed when the checkout's
path held "kitty") and **followed-unindexed-message** (contract:
`sym.definition`'s `waiting_for`); git 2 adjusted against the code
(opus; questions 6 to 10 answered, P90, P91; status-refresh filed)
and **changed-files** (split roles; the link target `:1:1`, not `:1`,
with his leave). Contract rows by the orchestrator: `user.follow`,
`user.send`, `user.send_kitty`, `user.send_wezterm`, `git.status`,
`waiting_for`. agent-recipe is verified and waits for his check; ext 4
milestone-end mutants ran (22 survivors). He pushed `main` at
00aeb723. At 21:50 code 3 **call-hierarchy** merged (stress 10 of 10;
`Provider::later_counted` added); status-refresh started at 21:30.

**2026-12-06 (Sunday).** Andreas asked to start on release 2's bug
stories, then to run as much in parallel as the disk allowed, until
the machine shuts down between 20 and 21. Twenty-two stories merged, each
verified by the orchestrator (red, full ci; stress where threads or
the main loop were touched): release 2 **follow-recipe-broken-pipe**,
**tree-watch-window-flaky**, **hostile-home-finish-flaky** (cause from
the code: a test helper called `finish()` without `TURN`),
**yank-tag-characters** (split roles; the red step found that a
selection is already sanitised by `doc.text`, so the criterion was
narrowed to link targets and file names), **keys-doc-backtick**
(core's key table reuses help's `code`), **reload-watch-rapid-flaky**
(and the same race in `codeless-fs`'s watcher test),
**table-ambiguous-width**, **paste-scan-linear** (349 s to under 2 s),
**platform-which**, **small-duplicates-2**, **key-turn-settle**
(`Session::settle`); tui 12 **middle-cut**, **dir-entry-roles**
(contract: a block's `entry`; `hidden` narrowed to dotfiles, the
listing cannot know ignored entries), **dir-classes** (it also fixed an
expanded folder's own line being dropped), **dir-tree-look**,
**dir-wrap**, **dir-path-in-status** (via `fs.root`) and
**dir-wrap-depth** (new, found by dir-wrap); git 1 **blame-view**
(split roles; the runner gained a fallible `start_with`); ext 4
**tree-watch-overflow**. Andreas allowed three edits to existing tests
that permission checks or the briefs stopped: dir-tree-look's
`listing()` and `dir_entries()` helpers, and `reload.rs`'s comparison
(the new `line`). Contracts written by the orchestrator: `entry`,
`view.wrap` for directories, `user.changes`/`user.changed` and
`doc.reload`'s `line`, `sym.definition`'s later answers,
`user.send_zellij`/`user.send_tmux`. New stories: tui 12
dir-wrap-depth (done), release 2 followed-unindexed-message. A busy
worktree's `target/` reached 60-80 GB; four at once took the disk to
27 GB free once (incremental caches deleted to recover). Last merged:
ext 4 **change-feed** (split roles; stress 10 of 10) and code 3
**later-answers** (its ctl criterion moved to codegraph-provider).
Left on a branch at the end: send-adapters (red step, checked). Demos in
`untracked/demos-2026-12-06.md`.

**2026-12-05 (Saturday).** Three weeks after the last session.
Merged, each verified by the orchestrator (red, ci; stress where
threads or subprocesses were touched): **agent-hook-recipe** (ext 4;
its payload checked against real Claude Code 2.1.337 with a headless
`claude -p` and a dumping hook: `structuredPatch[0].newStart` is the
hunk's start with up to three context lines, so the first version
landed above the edit; fixed), **search-reading-place** (release 2;
`also` in `search.tree`), **tree-watcher** (ext 4), **help-sheet-whole**
(release 2, P88: no key sheet budget), **mark-keys** (release 2, P87:
vi marks keys, emacs-like aliases), **commit-show** (git 1, split
roles; the git runner blame-view will reuse; stress 6 of 10, the
failures in two older tests, filed), **pane-rows** (tui 12, split
roles: one row drawer for the toc and history, which now use
`sanitise`; `codeless-tui` may depend on `codeless-text`),
**sanitise-line** (release 2, split roles: `sanitise_line`, `is_unsafe`,
`is_unsafe_in_url`; seven places use them) and **toc-look** (tui 12:
`▼`/`▶`, heading colours, `…`) and **project-prompt-presets**
(release 2; it grew `fs.root`, contract row by the orchestrator, after
its first version resolved a relative preset path from the working
directory). The full ci on `main` passed with all of them together.
New: **tui milestone 12, pane looks** (P89, Andreas's comparison with
markless; Fable's design review in its notes), six release 2 stories
from an external refactoring review (Antigravity; evaluation in
release 2's notes, the rest to the backlog), and bug stories for every
flake met: tree-watch-window-flaky, hostile-home-finish-flaky,
follow-recipe-broken-pipe, reload-watch-rapid-flaky, plus
keys-doc-backtick, yank-tag-characters and tree-watch-overflow (ext 4).
Andreas replaced the "two building worktrees" rule with a disk rule
(60 GB free), and asked for ready-to-run demos as a habit; today's
were prepared for his next session. One agent's permission
check refused an edit to a hands-off file; the orchestrator did not
make it in its place but asked Andreas, who lifted the hands-off.

**2026-11-15 (Sunday).** The six release 2 bug stories from the
2026-11-14 demos, two building at a time, each verified by the
orchestrator (ci, red) and merged: **windows-open-executables** (P85,
opus: a pure check of extension, `PATHEXT` and OS in codeless-platform;
1003 `open_with.executable`; the agent added `.jar`, `.ws`, `.msp` and
`.settingcontent-ms` to the story's list, kept for security; the
Windows check waits for Andreas), **scroll-skips-rows** (a line step
walks the cursor to the margin before the view scrolls; about 30 tests
that expected the first `j` to scroll now step further, and the window
tests' frozen oracle got the same rule), **editor-fallback** (P84:
`editor`, then `vi`, `notepad` on Windows; criterion 4's premise was
wrong, as `job.status` can say `running` until the job is collected,
so the description says what holds), **reanchor-snippet-line** (the
snippet stage counts whole lines, a cut snippet a line prefix; two
occurrences are still not guessed between), **cursor-line-of-row**
(the view keeps the row and offset the cursor was placed at and
reports that offset's line while it is in the row) and
**ext-2-mutants** (tests only; the 11 survivors caught in a scoped
`cargo mutants` run). Contract rows written for the two P-decisions.
Two red runs each failed an unrelated property test once (the window
property in codeless-tui, and layout's `source_wrap`); `xtask red`
deletes its worktree and with it the cases. New story
window-property-flaky (3 pts): keep the cases first, then find the
cause. The first briefs left out the shared rules (a placeholder was
never filled in); the agents were sent them at once.
Then, with Andreas away for the day: markdown 5's mutants ran (about
880, 47 survivors; tests for 15, 13 equivalent, the rest already
caught by the binary's standard-input tests) and **markdown 5** is
ticked; **window-property-flaky** found two real bugs, not flakes (the
window tests' frozen oracle was stale; layout left an almost empty row
before a tab wider than the row, fixed with split roles), and `xtask
red` now keeps its evidence. Two Codex reviews Andreas asked for were
checked against the code: **private-state-files** (state and cache
0700/0600, exclusive temporary files; the crate table lets search and
index use platform) and **share-duplicates** (the run sanitising in
one place) were done, tree-search-file-size waits for his limit, and a
shared search parameter type was declined. **docs-test-busy**,
**windows-clippy-drop** and **test-homes-removed** (two leaks found
by measuring, fixed on the branch) were done. Fable re-checked code 3,
git 1, ext 3 and ext 4 against the code: new questions for each, two
security criteria added to ext 3 (one sanitising `Body` for every
send; kitty's bracketed paste), and hidden-tag-characters filed.
Phase 5 began: **provider-interface** (code 3; the orchestrator read
its security test), **git-crate** and **blame-parser** (git 1; git is
a pure crate, a contract change in `CLAUDE.md` too) and
**prompt-templates** (ext 3; its documentation waits for send-ui).
agent-hook-recipe (ext 4) is verified and waits for Andreas's check of
Claude Code's hook payload. A `git commit -a` of the orchestrator's
swept two agents' plan files into its own commits; commits use
explicit paths since. In the evening Andreas answered the re-checks'
questions (P86, all as recommended but tree search, which now streams
and skips files over 8 MiB for response time), and **tree-search-file-size**
and **hidden-tag-characters** (split roles) were done. A chat about his
grep habits (`--include`, `--exclude-dir`) gave search-reading-place and
project-prompt-presets; `.ignore` and `scope=types` cover the rest. A
merge after a partial check broke `main` for 15 minutes (the scripting
guide's copy of an expected output); after a fix on a branch the full
ci runs again before the merge.

**2026-11-14 (Saturday).** Andreas pushed `main` (his desktop's
GNOME SSH agent cannot ask for a passphrase from a Claude Code session;
`ssh-add` first). Merged, each verified by the orchestrator (ci, red):
release 2 **reload-window-flaky** (the test was wrong: writes further
apart than the 100 ms window rightly make more than one event; the
test now asserts growing revisions ending on the last text; 50 runs
pinned to one CPU), **windows-opener** (P83: the shell's `open`,
`ShellExecuteW`, through `windows-sys`; no command line; the job's
result from the return value; the last criterion waits for Andreas on
Windows) and **tests-read-user-config** (found when Andreas's new
`~/.config/codeless/config.toml` failed a test: `ci`, `red` and
`stress` now run the tests in a hostile home, and every binary test
starts codeless through one isolating helper). Andreas demoed ext 1
(passed, ticked), ext 2 (passed after a retry: the first try had a
restarted viewer) and markdown 5 (passed). The demos found five
release 2 stories, diagnosed by an opus agent: reanchor-snippet-line,
scroll-skips-rows, cursor-line-of-row, editor-fallback (P84: fall back
to `editor`, then `vi`, as git does) and, from windows-opener's
review, windows-open-executables (P85: Windows' `open` runs `.js`,
`.bat`, `.lnk`…; refuse them unless a rule names the type; "security
is important"). ext 2's mutants: 131 found, 11 survivors, all missing
tests (story ext-2-mutants). markdown 5's mutants (about 880) were
prepared but not run, so as not to run into the night.

**2026-11-08 (Sunday).** Andreas: a handoff too long to read does not
do its job, and the plan's READMEs and milestone files should be
indexes, small enough to read. `HANDOFF.md` (1800 lines) became a
short current state, rewritten each session; its history moved here
unchanged. The dated sections of twenty milestone files ("Adjusted",
"Re-adjusted", review findings, "Milestone end", "Demo") moved to a
`notes.md` beside each milestone's story files, links adjusted
(milestone files: 5733 → 3186 lines). `plan/README.md` lost the
process and architecture text that `CLAUDE.md` and `docs/` already
hold; its wishes table moved to `plan/wishes.md`. The rules are in
`CLAUDE.md` and `docs/execution-guide.md`. No code changed.

**2026-11-04 (Wednesday).** Andreas reads with codeless only now
(markless dropped). Merged and ticked, each verified by the
orchestrator (red, ci, stress 10 of 10, an opus review): release 2
**tree-sitter-segfault** (200 of 200 runs; review fix: the crash test
fails if its child runs no test); ext 2 **return-and-reload** and
**open-with**, so ext 2's stories are all in and its demo waits for
Andreas; release 2 **wrap-long-lines** (new today, from Andreas
reading a SQL file: `view.wrap` had never been in effect; now long
lines of a source or text file wrap by default, `-S` chops, a
sideways scroll chops as in less and offset 0 wraps again, `W`
outside a table or code block flips the whole document; split roles,
two test expectations corrected by the orchestrator, review fixes for
a full measure on every jump and a search's place). Contracts edited:
`view.wrap` and `view.hscroll` rows. New: release 2 bug story
**windows-opener** (3 pts; P83, Andreas: `ShellExecuteW`, since `cmd
/c start` lets a file name such as `a&calc` run a command; Windows
only, native Windows not shipped). An open-with test ran the real
`xdg-open` and opened file-manager windows on Andreas's desktop; the
opener is now a slot the tests replace, and a watcher saw no opener
during the final runs. Andreas asked to renice test processes: run
cargo as `nice -n 15 taskset -c 0-7,10-31` and brief agents so.
Backlog: copy-key aliases (`ctrl+shift+c`, `ctrl-ins`), vim's `zh`/`zl`
only if someone asks. Andreas said at the end: start no new stories,
finish what runs; nothing runs now. **Next:** reload-window-flaky,
windows-opener, markdown 5's and ext 2's milestone mutants, then
phase 5. **For Andreas:** ext 1's and ext 2's demos; release 2
release-builds' 11 questions; the name; the review file; vi/emacs
profiles without marks keys; the finder's several matches. A release
build (`cargo build --release`) is needed to see the wrapping in
`target/release`.

**2026-11-03 (Tuesday, end of day).** Andreas is busy this week: do
what needs no answer from him. Merged and ticked, each verified by the
orchestrator: ext 1 **hook-on-every-open** (ci, red 3 of 3, stress 10
of 10; the orchestrator added a red commit and fix: a directory listed
afresh while open is no new `doc.opened`), so ext 1's stories are all
in and its demo waits for Andreas; ext 2 **open-in-editor** (ci, red 2
of 2, stress 10 of 10, an opus review: no bug, small fixes made;
xtask's docs test now allows the shipped `user.*` commands). Found
while verifying: a SIGSEGV in `codeless-index`'s tree-sitter tests, on
CPUs 5 and 6 (not the faulty core): release 2 bug story
**tree-sitter-segfault** (3 pts). Its agent (opus) found the cause:
tree-sitter-bash 0.25.1's scanner calls `isdigit` on the code point
after `{`, and glibc reads past its table for one above U+00FF, so a
shell file can crash the viewer (upstream issue #361, PR #348, open).
Fix: the shell grammar is given such code points as DEL bytes, ranges
unchanged. **Committed on branch `tree-sitter-segfault` (worktree in
`../codeless-wt/`), not verified by the orchestrator yet**: run red,
ci, review, the 200-run criterion, merge. A second new bug story,
**reload-window-flaky** (1 pt): `reload.rs`'s three-rewrites test saw
two events under load average 31. Claude Code was pinned with
`taskset -a -p` this session (Andreas forgot to start it pinned; never
pin other sessions, SQL Server in docker needs all cores). **Next:**
verify and merge tree-sitter-segfault; ext 2 wave 2, already scoped
(return-and-reload and open-with in parallel, two sonnet agents, own
worktrees from main; they share only `docs/configuration.md`, other
sections; regenerate `docs/commands.md` for `user.open_with`);
reload-window-flaky; markdown 5's milestone mutants; then phase 5
(code 3, ext 3, ext 4, git 1, git 2: questions answered, adjust
against the code first). **For Andreas** (when he has time): release
2 release-builds' 11 questions (recommended defaults, in the story
file); the name; ext 1's demo; the review file; vi/emacs profiles
without marks keys; the finder's several matches.

**2026-10-31 (Saturday).** Merged and ticked, each verified by the
orchestrator (ci, red; stress where the story touches threads or the
loop; 50 pinned runs for flaky tests): release 2's six bugs
(alternate-screen-flaky, file-finder-flaky, view-info-cursor,
watch-failure-shown with `doc.info`'s `unwatched`, pause-test-flaky (a
code bug: readers counted), doc-text-results-id) and
**tree-sitter-default** (P81: a default feature of the binary; the
hard rule is now "no C in the build without default features"; CI job
`linux-no-tree-sitter`); ext 1 **missing-program-warning**; release 3
**terminal-setup-guide**, **command-reference** (`cargo xtask docs`
generates `docs/commands.md` and `docs/keys.md`, checked in ci: every
branch that changes a command must regenerate them), **acknowledgements**
(`codeless --acknowledgements`; four grammar copyright notices added to
`THIRD-PARTY.md` by hand), **scripting-guide**, **user-guide**.
Demos with Andreas: **code 5, search 2, search 3, tui 7, nav 5
ticked**; ext 1's demo gave hook-on-every-open and
missing-program-warning; release 1's demo found piped colour lost on
reload (story **stream-keeps-colour**: the stream records only the
kind, so a reload parses SGR as plain text). Andreas took every open
question of ext 2-4, code 3, git 1-2 as recommended (P82; review file
kept outside git, 34 + 8 questions). ext 2
and release 3 re-adjusted against the code (ext 2: 13 pts, waves
open-in-editor, then return-and-reload ∥ open-with; release 3: 6
stories, 21 pts). Contracts: ext 2's `user.open_editor` and
`user.open_with`, `doc.text` on an open document, the generated
reference. Andreas upgraded codegraph to 1.6.2 (callers and
callees on the command line; shape in code 3's milestone file). zsh is
not installed (man-and-completions' zsh test skips).
Later merged and ticked: release 2 **man-and-completions** (a hidden
`--generate KIND`; `docs/man/`, `completions/`; zsh test skips, zsh not
installed). Backlog: offer several matches in the finder (Andreas to
decide). **Stopped at shut-down, committed, not verified** (branches
and worktrees in `../codeless-wt/`; every cargo run killed,
`target/xtask-red` removed): **hook-on-every-open** (6 commits; the
agent's own red, ci and stress did not finish), **open-in-editor** (7
commits, ext 2 wave 1; agent was fixing its last tests; it adds
`user.open_editor`, so run `cargo xtask docs` on the branch before
merging), **stream-keeps-colour** (3 commits incl. a merge of main;
fix: `parse_as`'s text arm parses SGR with `parse_ansi`; the test sees
the screen, not span colours; the orchestrator's red, ci, stress and
tmux colour check were stopped before they ran). For each: rerun
`cargo xtask red main..HEAD`, `ci`, `stress` (one at a time), review,
merge. **Next:** verify and merge those; ext 1 and release 1
ticked after their stories; ext 2 wave 2; markdown 5's milestone
mutants; release 2's release-builds (and a build without tree-sitter);
then phase 5. **For Andreas:** the review file (any overturn); the
name; the vi and emacs profiles bind no key to marks or bookmarks.

**2026-10-30 (Friday).** Andreas answered the Rust `impl` question
(P80: label `impl Point`, methods under it, not a definition of its
type) and stopped the codegraph servers holding the inotify watches.
Merged and ticked, each with the full suite (file-watch tests
included), red and, where the story asks, `cargo xtask stress` 10 of
10: ext 1 **mutants-gaps**; ext 1 **first-hook-socket** (from the
demo; the viewer binds its socket before the first file opens) and
**socket-for-every-program** (from the backlog; the link opener and
the clipboard program get `CODELESS_SOCKET`/`CODELESS_SESSION`), both
new 2-point stories; code 5 **tree-sitter-symbols** (ci in both builds,
an independent review, two review fixes). ext 1's stories are all in
(35 pts); ext 1 is ticked after its demo with Andreas. New backlog
items: a flaky `alternate_screen.rs` (one shared file), and `view.info`
without a cursor after `g / f enter` (on `main`, found by
`mouse_select_robust`). Later: `main` green in both builds with all
of it; code 5 **ci-with-grammars** ticked (the musl container job
whole in 497 s, static binary, outline by tree-sitter) and
**query-overrides** merged and ticked (ci both builds, red, stress 10
of 10): code 5's stories are all in. code 5's milestone `cargo mutants`
(in three parts, each crate with its own `--features tree-sitter`,
xtask `--in-place`; 186 mutants, 13 missed) gave story code 5
**mutants-gaps** (merged, ticked: 8 caught by new tests, 5 accepted as
unreachable or equivalent). A `user_foreground` SIGINT race between
parallel tests (nested signal guards) gave ext 1
**foreground-test-race** (merged, ticked). **Both milestones' stories
are all in; each waits only for its demo with Andreas** (ext 1: 36
pts, code 5: 19 pts). Andreas: bugs are not backlog items, they are
fixed before 0.3; the five bugs in the backlog became release 2
stories (8 pts: watch-failure-shown, doc-text-results-id,
file-finder-flaky, alternate-screen-flaky, view-info-cursor), next to
dispatch. Nothing runs; the machine is shut down for the night. **For Andreas:** ext 1's demo; three tree-sitter-symbols points
to know (27 milestone 2 outline tests ignored in the feature build,
four adapted; with the feature a user rule file no longer shapes a
covered language's outline until query-overrides; release binary
17.5 → 28.9 MB with the feature); a hook whose program is missing:
one configuration warning [yes] (still open).

**2026-10-29 (Thursday evening, end of day).** Andreas stopped the
other session's codegraph server; with the watches free `main`
(bb30596) is green: `cargo xtask ci`, `cargo xtask ci --features
tree-sitter` (ci-with-grammars' glibc criterion, now ticked) and
`cargo xtask stress` 10 of 10 (foreground-mode's owed run). ext 1's
demo was tried by the orchestrator (`92 words` on the status line; a
hook and a foreground script too): recorded in the milestone file, to
show Andreas. ext 1's `cargo mutants` over its `src` diff, in two
shards: 406 mutants, 44 missed, rechecked against the binary's and
core's tests: still missed. They are a new 2-point tests-only cleanup
story, ext 1 mutants-gaps (sonnet), which lists the gaps and the
survivors to accept; ext 1 is ticked after it and the demo. Backlog:
the first file's `doc.opened` hook runs before the socket is bound.
**Next session:** mutants-gaps (sonnet, no question needed); ext 1's
demo with Andreas; tree-sitter-symbols once Andreas answers the Rust
`impl` question; then query-overrides; ci-with-grammars' container
run after tree-sitter-symbols. **Questions for Andreas**, both with a
recommendation: (1) Rust `impl` blocks: label `impl Point`, methods
under it, out of `sym.definition` [yes]; blocks tree-sitter-symbols.
(2) A hook whose program is missing: one configuration warning [yes].
Andreas shuts the machine down tonight; nothing runs.

**2026-10-29 (Thursday, later).** Merged and ticked: ext 1
foreground-mode, hooks and status-line, so all seven ext 1 stories
are in (29 of 29 points); code 5 grammar-feature (6 pts). Merged
**unticked**: code 5 ci-with-grammars, whose container run and local
`ci --features tree-sitter` wait for tree-sitter-symbols and free
inotify watches. All day the file-watch tests failed for inotify
watches held by the codegraph server of Andreas's
`ivr-validation-tool-3` session (asked whether to stop it; no answer
yet). That also owes: a full `cargo xtask stress` on main
(foreground-mode got ten runs by hand with `--no-fail-fast`), ext 1's
milestone-end `cargo mutants` (the baseline would fail on the watch
tests) and ext 1's demo with Andreas. New backlog items: a flaky
file-finder test (7 of 10 on main, one CPU), socket variables for
every program, the hooks' event list. **Waiting on Andreas:** (1) Rust
`impl` blocks: label `impl Point`, methods under it, out of
`sym.definition` [recommended]; blocks tree-sitter-symbols. (2) a
hook whose program is missing: one configuration warning
[recommended]. (3) the codegraph server. **Next:** tree-sitter-symbols
(opus) after (1); then query-overrides; ext 1's mutants and demo when
the watches are free.

**2026-10-29 (Thursday).** ext 1 context-passing merged and ticked
(red 3 of 3, fmt, clippy, deny; the suite green but the four
file-watch targets: a codegraph server of another Claude session,
project `ivr-validation-tool-3`, held 453 000 of 524 288 inotify
watches; left running, not ours). ext 1 is at 16 of 29 points.
Andreas chose code 5 to run beside ext (he likes to complete things
over opening the git track) and took all four code 5 questions as
recommended (P79; the `grammar` field is in `sym.rules`'s row).
Contract changes are always acceptable below 1.0 (Andreas). **Running:**
code 5 grammar-feature (opus), ext 1 foreground-mode (opus, `cargo
xtask stress` before its merge) and hooks (opus). **Next:** ext 1
status-line (sonnet) when disk allows (each worktree 50-70 GB); then
code 5 wave 2 (ci-with-grammars sonnet, tree-sitter-symbols opus).
Still open for Andreas: the `commands` lines-per-turn cap (below), and
the questions of ext 2, 3, 4, code 3, git 1, git 2.

**2026-10-28 (Wednesday morning).** `cargo xtask ci` on `main`
(`b090baa`) is green, the file-watch tests included: the first run
failed them again (a codegraph server of another project held about
433 000 inotify watches); Andreas stopped it and the rerun passed.
The watch-test gap of 2026-10-27 is closed. Next, unchanged: ext 1
in waves (user-commands first), Fable adjusts ext 2 and phase 5.

**2026-10-28 (Wednesday, day).** ext 1 user-commands merged and
ticked (red 4 of 4, fmt, clippy, deny; the suite green but the six
file-watch targets: the same codegraph server held the watches again
from 14:37). The crate table now lets `codeless-core` depend on
`codeless-ext` (P69 (1)). **Evening:** wave 2's output-handling
(opus) and filter-mode (sonnet) merged and ticked; `main` (`2f790d9`)
had the full suite green, watch tests included, on filter-mode's
branch, which is `main`'s tip. ext 1 is at 13 of 29 points. Each
story has an "As built" section: output-handling finishes a
`commands` job only after its lines ran (accepted: refused lines are
reported, `--wait` returns after them); its `foreground` criterion
moved to foreground-mode; `job.cancel` and `timeout` now end `async`
programs too. **Next:** context-passing (sonnet), then wave 3
(foreground-mode opus with `cargo xtask stress`, hooks opus,
status-line sonnet). Nothing runs overnight. A question to add to the
list below: a `commands` program's lines all run in one turn of the
main loop, so thousands of lines hold it for longer than a frame; cap
the lines per turn [yes, 1000 per turn, the rest on the next] or
leave it. Fable adjusted ext 2, 3, 4, code 3, 5 and git 1, 2
(merged; 1177 pts). Their questions, for this evening; the full text,
with background, is in each milestone file's "Adjusted" section, and
every recommended default is in brackets there:

* **ext 2** (`plan/ext/milestone-2-editor-handoff.md`), 3 questions.
  (1) A declared `user.<name>` takes no parameters and `run` has fixed
  arguments (P69), so the editor and open-with cannot be shipped
  scripts: built-in commands under `user.*`, which a reader's own
  declaration of that name replaces (one sentence in
  `command-api.md`). (2) Reload after the editor by comparing size and
  mtime. (3) `[open_with.<extension>]` rules.
* **ext 3** (`plan/ext/milestone-3-send-to-terminal.md`), 3 questions:
  adapters built in, not scripts; `user.send target= template=` with
  completion instead of a picker; the recipe is configuration. ⚠️
  three checks on your own setup: how Claude Code takes a bracketed
  paste and a trailing Enter; kitty remote control; whether zellij
  passes paste markers sent with `zellij action write`.
* **ext 4** (`plan/ext/milestone-4-agent-follow.md`), 5 questions: the
  change feed starts on demand; the changed line is the first that
  differs; debounce and `changes.limit`; any key pauses follow mode;
  the recipe is a file in the repository. ⚠️ Claude Code's hook
  payload shape, and the recipe needs `jq`.
* **code 5** (`plan/code/milestone-5-tree-sitter.md`), 4 questions:
  TSX; the binary-size report as its own xtask; a `grammar` field on
  `sym.rules` (contract row); query files ignored without the feature.
* **code 3** (`plan/code/milestone-3-external-indexes.md`), 12
  questions. ⚠️ (1) The installed codegraph (0.7.4) has no `callers`
  on its command line (checked); you upgrade it, or callers come from
  codeless's own index only. Three touch contracts: a result that is
  also a job handle, `source` on the `sym.*` results, `stale?` on a
  symbol.
* **git 1** (`plan/git/milestone-1-blame.md`), 6 questions; **git 2**
  (`plan/git/milestone-2-review.md`), 5. Two contract changes block
  both: `codeless-git` only parses, and the core runs `git` through
  `spawn::run`; every git command is a job.

**2026-10-27 (Tuesday, Andreas at his day job).** Decided P76-P78
(the three open questions of 2026-10-26: alternate screen read at
start only; with `-X` the status line is erased at quit, new 1-pt
story release 1 clear-status-on-quit; the empty finder accept stays
error 1002). Release 1's demo now waits on that story too.

* **Order after 0.3** (Andreas): mermaid (first an investigation of
  text drawing against images), then (La)TeX, then images, then phase
  6 (`plan/README.md`, Phases; backlog).
* **Merged and ticked** (red, fmt, clippy and the full suite by the
  orchestrator on each branch with `main` merged in; `xtask ci` green
  on the merged `main`): release 1 clear-status-on-quit; term 5 tier-d,
  tier-c, multiplexer-smoke; nav 5 quick-go, sibling-step, preview,
  bookmarks; tui 7 finder-fixes (new, 1 pt: a finder opened over a
  search gave back the search's match on abort, and its list drew one
  row short). Contract cells by the orchestrator: `dir.sibling` and
  `bookmark.jump` answer the location (P70), `clip.copy`'s 1004
  `clip.osc52_unsupported` (tier-c).
* **Mutants gaps closed**, tests only: tui 7 (21 killed, 6
  equivalent, 1 unreachable), search 3 (10 killed, 12 equivalent).
  The whole-workspace rerun was skipped; each new test was proved
  against its mutant by a narrow run. Recorded in each milestone file.
* **tier-c changed a sanitising test** (`document_view.rs`): the frame
  now writes `ESC [ 31 m` itself for a red run parsed from the file, so
  the check forbids the file's bytes in context (`colour: ESC [ 31 m`);
  the orchestrator reviewed it: any raw passthrough of the file still
  trips the other forbidden sequences (OSC, DCS, BEL, cursor-up, home,
  C1 CSI).
* **multiplexer-smoke**: `cargo xtask mux-smoke` (strict pins: tmux
  3.5a, zellij 0.45.1; `--any-version` locally, tmux here is 3.7c);
  the CI job has the real sha256 of zellij's tarball (computed, and
  its binary matches the release's published sum), but has never run
  on GitLab. Isolated sockets: Andreas's sessions are never touched.
  Mouse through a multiplexer is a known gap (milestone file).
* **Machine**: Andreas worked on it all day. All builds ran niced on
  CPUs 16-31 (a throttle loop). Two codegraph servers of his other
  sessions held the inotify watches in the morning; watch tests time
  out then (environmental). Main's `target/debug` was deleted (105 GB).
* **Afternoon:** nav 5 visited merged and ticked, so all of nav 5's
  stories are in. A flaky test fixed on `main`: alternate-screen's
  Ctrl-Z test read the screen after `fg` before the status line was
  drawn again (failed under load; now waits for it; 10 of 10).
  Milestone-end mutants of nav 5 (150) and term 5 (22) started, on the
  lines changed today, niced on CPUs 16-31, capped at 4 hours; output
  under the untracked mutants folder of today.
* **Evening:** milestone-end mutants done in 53 minutes: term 5 22
  (3 missed), nav 5 150 (15 missed); all 18 closed by tests (merged).
  The test pass found a bug: a relative path typed from a directory
  listing resolved beside the directory; story nav 5 dir-anchor (1 pt)
  fixed it (`document_base` replaces `document_anchor`;
  `codeless_nav::complete_path` takes the base directory). Merged and
  ticked. **The inotify watches were exhausted again from mid-day**
  (Andreas's other session's codegraph server, about 413 000 watches),
  so the file-watch tests (`reload`, `reload_watch`, `reload_watch_set`,
  `watch`, `watch_bare_name`, `watch_directories`) did not run green on
  the last three merges (mutants tests, dir-anchor); none of them
  touches watch code. **Next:** rerun `cargo xtask ci` on `main` when
  the watches are free.
* **Still open for Andreas:** P71 (how macOS and Windows are tested)
  blocks term 5's macos, windows, windows-pipe; demos of release 1
  (with `-X` now erasing the status line), tui 7, search 3, nav 5
  (`dir.preview`, bookmarks, `dir.sibling`, quick-go, `nav.visited`;
  no keys yet beyond what the stories asked) and term 5 (`codeless
  README.md | head`, `TERM=dumb`, `TERM=vt100`).

**2026-10-26 (Monday, a work day: Andreas's attention is elsewhere).**
`python3 plan/status.py`: 836 of 1161 points (72%), v0.2 at 85%.

* **Decided:** the `search.files` row says the answer is a job handle
  "while the walk or the scoring runs" (Andreas: yes). Row edited,
  files-within-a-frame merged, file-finder and files-within-a-frame
  ticked (ci, fmt, clippy on the merged `main` by the orchestrator;
  red checked on the branch). All of search 3's stories are in; the
  milestone waits for its demo and mutants.
* **CPUs 8-9 stay online:** Andreas runs SQL Server for priority work,
  and it does not cope with offline cores. Do not ask him to offline
  them; run every cargo command (and tell agents to) under `taskset -c
  0-7,10-31`.
* **Not now:** the rename and macOS testing (Andreas is not ready).
* **Afternoon, merged and ticked** (ci, red, fmt, clippy by the
  orchestrator): release 1 alternate-screen (built tier-c's lifecycle
  switch `lifecycle::configure`; the lifecycle, suspend and
  alternate-screen tests 10 of 10 pinned to CPU 0, since `xtask stress`
  failed on watcher tests only: inotify watches exhausted by codegraph
  servers, `ivr-validation-tool-3`'s holding 344 000); tui 7
  results-view, file-finder-ui, heading-finder-ui (stacked branches,
  merged together; an opus review found nothing serious, its five
  small findings fixed with red commits).
* **Decided:** P74 key sheet budget 53 (at 80x24 the Session group is
  below the first screen, at 80x26 four entries); P75 `prompt.accept`
  of a project prompt answers the job handle. Contract cells by the
  orchestrator: `prompt.open kind=project`, `prompt.edit
  action=select`, the `pick` context (P68), `prompt.accept` (P75),
  and as built `doc.links path=` of a results document and `view.goto
  target=result` giving a location.
* **Milestone ends:** release 1 mutants clean (6 survivors all caught
  with `--test-workspace`). tui 7 mutants (206, five hours, evening):
  28 missed, 32 timeouts (mutants that make a test wait forever, such
  as `draw_list` made empty; caught in effect); the missed ones are in
  `prompt.rs`'s `draw_list` (row arithmetic), `results.rs`'s `step`
  bounds, `finder.rs` (`rows`, `reading`, `announce`, `tell`, `news`,
  `refresh`), `link.rs`'s `follow_cursor_line`, `view.rs`'s
  `results_current`, one in `doc.rs`. search 3 mutants (275): 22
  missed, most in `fuzzy.rs`'s `Matcher::score` arithmetic (some may
  be equivalent), four in `search_files.rs`'s `Batch`, one in
  `search_headings.rs`. A `--test-workspace` rerun stopped at its
  50-minute cap with no result (its filter took far more than the 22
  mutants). The diffs were the files the `tui/m7:` and `search/m3:`
  commits changed, tests and xtask left out, from each milestone's
  first commit to `HEAD`. **Tomorrow:** rerun only the survivors with
  `--test-workspace` (daytime; select them exactly, by file and
  function), then a test pass (sonnet) for the real gaps; the ticks
  then wait on the demos. All
  three then wait for Andreas's demos only (release 1: the header's
  three lines and `-X`; tui 7: `g /`, `g n`, `g f`, `g t`; search 3:
  the finders).
* **Open for Andreas, not blocking:** alternate-screen reads
  `term.alternate_screen` once at start (a `config.set` applies from
  the next start); with `-X` the status line stays on screen at quit
  where `less -X` clears its prompt line; an empty file finder accept
  is error 1002 `prompt.no_match` (so the message stays after a key).
* **Next without Andreas:** nav 5 and term 5 (tier-d, tier-c's rest,
  multiplexer-smoke).

**2026-10-25 (Sunday; Andreas answered in the morning, then mostly
away).** `python3 plan/status.py`: 825 of 1161 points (71%), v0.2 at
53% of phase 4.

* **Decided:** P65–P73 in `docs/decisions.md` (release 1, search 3,
  tui 7, ext 1, nav 5 and term 5 questions all as recommended; P72
  `enter` opens the result on the cursor line; P73 viewer-only
  options before a subcommand are refused). Contract cells done by
  the orchestrator: `doc.info`'s `complete`, `text.fuzzy`, the
  `search.files` and `search.headings` rows, the in-house matcher.
* **Merged and ticked** (ci, red, fmt, clippy run by the orchestrator
  each time): fuzzy-matcher, startup-budget (2 MiB factor printed,
  not asserted, P66), pager-mode (`-F` on a pipe; stress 10 of 10),
  less-arguments (stress 10 of 10 on a rerun), heading-finder,
  list-filter-fuzzy, session-before-ctl (release 2; `--keys` and
  `--mouse` became global, the means adjusted, P73 updated).
* **Merged, not ticked:** file-finder. Its scoring of 100 000 paths
  took 75-450 ms on the main loop, so files-within-a-frame was split
  off (3 pts). Tick file-finder together with it.
* **Waiting on Andreas, blocking a merge:** files-within-a-frame
  (branch and worktree `files-within-a-frame`, verified: ci, red,
  fmt, clippy, bench all green; 0.1 ms in the loop at 100 000 paths).
  The faster matcher alone was not enough, so a list above 2 000
  paths is scored by a job. The `search.files` row must then say the
  answer is a job handle "while the walk **or the scoring** runs":
  one word, a contract change. Recommend yes; then edit the row,
  merge, tick both stories.
* **Also merged and ticked:** results-enter (tui 7, P72; ci, red, fmt,
  clippy by the orchestrator; the `view.follow` row says the results
  fallback). A `search.tree` file heading line is a link too, so only
  the cap notice has none.
* **Still open for Andreas:** macOS testing (P71: GitLab for Open
  Source needs a namespace of open-source projects only; a separate
  group is the likely way, eligibility per group to be checked); the
  rename and publish; markdown 5's mutants; search 2's demo is done
  (lines passed; `enter` led to P72), so search 2 can be ticked after
  its mutants run.
* **CPU:** the pinned test ran (suite in a loop, built without 8-9):
  CPU 8 two runs, one SIGSEGV; CPU 10 two runs, none. CPUs 8-9 were
  online all day; every cargo command ran under `taskset -c
  0-7,10-31` (agents `1-7,10-31`, stress on CPU 0). Ask Andreas to
  take them offline again.
* **Disk:** the disk filled (each worktree `target/` is 40-70 GB);
  ENOSPC looked like flaky tests. `target/` of `stress-main` and
  `verify-main` deleted. Check `df -h /` before a wave.
* **Lesson:** Andreas wants every question with background and a file
  reference (memory `decision-background`).

**2026-10-20.** All four concurrency bugs from the external reviews
are done. Stress on `main` passed 10 of 10, and socket-start,
event-forwarders and job-wait-status are ticked. shutdown-wake is
merged and ticked (split roles: sonnet tests, opus implementation;
red, ci and stress 10 of 10 checked by the orchestrator). Its
deviations are in the story's Done section. The blocking questions
listed under 2026-10-19 are still open.

**2026-10-19 (Andreas away; work that did not need him).**
`python3 plan/status.py` for the numbers.

* **Merged:** search-budget (ticked; search 2's five stories are all
  in), pager-mode without its pipe criterion (5 of 6 criteria
  checked, story open), tests for search 2's mutants and a dead field
  removed. search 2's mutants are done; **its demo waits for
  Andreas**, then tick the milestone.
* **Adjusted against the code:** release 1 (11 → 15 pts, a new story
  alternate-screen, after term 5's tier-c), search 3 (13 → 16), tui 7
  (13 → 16). The questions are in each milestone's Adjusted section.
* **Waiting on Andreas, blocking:**
  * release 1 Q5: `-F` on a pipe waits for EOF or a screenful, and
    `doc.info` of `-` gains `complete` (one contract cell) [yes].
    Blocks pager-mode's last criterion.
  * release 1 Q6: several files on the command line as a `results`
    document `results:args` [yes], or `doc.next`/`doc.prev`
    commands. Blocks less-arguments.
  * search 3 Q1–Q3: an in-house fuzzy matcher, no crate [yes]; a new
    command `text.fuzzy` [yes]; the shape of `search.files` [as
    written]. Block all of search 3.
  * tui 7 Q9 (`prompt.open kind=project`) and Q11 (a `pick` key
    context and `prompt.edit action=select`, a contract change).
  * startup-budget (branch `startup-budget`, worktree
    `../codeless-wt/startup-budget`, CI green, not merged): the
    criterion "a 2 MiB file's first frame within three times a 100 KiB
    file's" failed 3 of 4 release bench runs. The cause is opening the
    file (about 20 ms a MiB, a 2 MiB markdown file 242 ms), not
    highlighting. Choose: keep the factor and optimise the open later;
    compare with a 2 MiB plain text file; or compare with the render
    time. 100 KiB files: first frame 13–32 ms in release.
  * search-budget's memory test ceiling is 96 MiB, not the
    adjustment's 64: the results document of 10 000 lines is about
    68 MiB (about 2 KiB a line). Accepted for now; slimming the
    document is a later story if wanted.
* **Still open from yesterday:** nav 5, term 5, ext 1 questions; the
  rename and publish; markdown 5's mutants (on Andreas's word).
* **The colleague on Windows** got the musl Linux build; it runs in
  WSL only (a Linux shell, `user@HOST:~$`), not from PowerShell, and
  must not be renamed `.exe`. A Windows `codeless.exe` with `render`
  and `run` only was offered.
* **Afternoon: four concurrency bugs** from two external reviews
  (Codex, Astra; confirmed in the code; none is a path to a SIGSEGV),
  release 2's bug list:
  * **Merged:** socket-start (a lock on `<dir>/.lock`, only a refused
    probe means stale; split roles), event-forwarders (`Bus` takes a
    subscription out by id, forwarders are joined; split roles),
    job-wait-status (re-asks `job.status`). CI and red checked by the
    orchestrator for each; tests unchanged by the implementers.
    `docs/command-api.md` Discovery names the lock file.
  * **Not ticked yet:** the three stories wait for one `cargo xtask
    stress` on `main` with all three (one run on the first two was
    under way at shutdown; run it alone first next session), then
    tick them.
  * **Next:** shutdown-wake (3 pts, split roles, opus): a test writer
    first. Its three questions take their defaults (wake reported as
    `Interrupted`, one stderr line on a timed-out join, a 1 s bound).
  * **Backlog:** `job.wait` re-asks every 50 ms (slower interval
    wanted); `session.info` gives the pid as `name`; a theme of one's
    own; kitty text sizing (a colleague's ideas).
  * A codeless-fs test (`without_a_git_directory_the_fallback_root_is_used`)
    failed once at random in a red check, with CPUs 8-9 offline;
    passed on rerun. Watch it.
* **CPU:** Intel's diagnostic tool and 18 min of OCCT found nothing;
  the log still ties every codeless crash since 10-05 to CPUs 8/9, and
  none since they went offline. Andreas runs a pinned test (CPU 8 vs
  another core) this weekend; remind him from Friday.

**2026-10-18 (Andreas rebooting into Windows for a CPU test).**
`python3 plan/status.py` for the numbers.

* **Hardware, not code:** the random SIGSEGV/SIGTRAP in tests were one
  faulty core, CPUs 8 and 9 (i9-13900K, kernel log: every codeless
  crash with a CPU named since 2026-10-05). Andreas takes them offline
  (`echo 0 | sudo tee /sys/devices/system/cpu/cpu{8,9}/online`, lost
  at reboot; a systemd unit was offered); `~/.local/bin/cpu-crashes`
  (not in git) lists crashes per CPU. With the core offline: five
  `cargo xtask ci` and a mutants baseline, no crash. test-crashes
  ticked.
* **Merged and ticked:** property-rejects, results-root (P63),
  test-crashes, reask-not-made (P64), version-flag, publishable-workspace
  (release 2); tree-search, results-document, scopes, search-history
  (search 2; search-budget left, wave 3). crate-publish: its
  automatable criteria met (`docs/releasing.md`, tag-only `publish`
  job, `scripts/install-smoke.sh`); the ⚠️ publish and trusted
  publishing are Andreas's.
* **Adjusted against the code:** nav 5, term 5, ext 1. Their 36 open
  questions are in each milestone's Adjusted section; a plain-words
  summary was sent to Andreas (four real choices: macOS/Windows testing; foreground commands
  holding the loop; a `codeless-ext` crate; two signature cells).
  Nothing of the three is dispatched until answered.
* **Rename and publish: not today** (Andreas). A rename script, taking the
  name, is ready outside git and was tested on a clone; run it with no
  story branch open. Then `docs/releasing.md`.
* **Not finished:** markdown 5's mutants stopped at 130 of 590 (low
  memory; 12 survivors so far, in
  `codeless-wt/verify-main` + the scratchpad output); rerun only when
  Andreas says, alone. Then tick markdown 5.
* **Lessons:** run heavy checks one at a time (four mutants copies and
  two stress runs ran the machine out of memory); `publish-check` now
  starts from a clean target dir (cargo caches unpacked crates of the
  same version).
* A static Linux build (musl) for Andreas's colleague; the Windows
  viewer does not exist yet (term 5 windows story).

**2026-10-17, end of day (Andreas answered, demoed, and stopped early).**
Status in numbers: `python3 plan/status.py` (Andreas wants it daily).
Phases 1–3 (v0.1) are complete; 747 of 1112 points.

* **Decided:** P60 (search 2's nine defaults), P61 (`stage` on
  `doc.reload`/`doc.reloaded`, applied to the contract), P62 (plain
  text has no outline); ansi-input's tests corrected as recommended;
  the "Ruled" sections of viewport-layout-cursor and ansi-input
  accepted. Backlog means after the release; bugs go before it.
* **Merged and ticked:** next-shows-matches (search 1; `n` after Esc
  highlights), text-outline, viewport-layout, viewport-layout-cursor,
  reload-stage, ansi-input, back-to-the-row (from code 2's demo; split
  roles). Milestones ticked after demos: nav 4, code 1, code 2,
  tui 11, term 3.
* **markdown 5:** all 12 stories merged and demoed (every step passed);
  **tick the milestone after its mutants** (P40). The run could not
  start: its baseline crashed (SIGSEGV in `sym_index`).
* **Release 2 gained, before publishing:** test-crashes (5 pts:
  SIGSEGV/SIGTRAP seen three times today in different test binaries,
  never alone), results-root (2 pts; needs Andreas's rule before
  dispatch), property-rejects (2 pts), and rename (3 pts; ⚠️ the name
  waits for Andreas, probably `codemore`; do it with no story branch
  open).
* **Not finished:** `cargo xtask stress` and the tui property tests at
  `PROPTEST_CASES=3000` on `main` after today's cursor merges were
  stopped part way (no failure seen) when Andreas shut down; run them
  first tomorrow.
* **Next, in order:** (1) stress and properties on `main`;
  (2) test-crashes (Andreas: tomorrow); (3) markdown 5 mutants
  (`git diff 9b9f6d1..main -- crates` plus back-to-the-row), then tick
  it; (4) the rename once named; (5) search 2 wave 1, tree-search.
* **Worktree left:** `../codeless-wt/gd-first-list`, the diagnosis of
  `g d` (two uncommitted reproduction tests); delete it when no longer
  wanted. `main` is far ahead of `origin/main`; Andreas pushes.
* **Andreas's habits:** shift-drag copies in kitty while codeless has
  the mouse; `codeless run clip.policy` judges the shell it runs in,
  `ctl` the viewer's environment.

Updated 2026-10-07, fourth phase-3 session.

**2026-10-07, later:** tui 6 line-numbers merged and ticked
(split roles: Sonnet red tests, Opus implementation). New option
`view.code_line_numbers` (off by default, `config.toggle`): a gutter
inside a code block's frame, drawn by `codeless-layout`, unmapped in
the position map; `Layout::code_blocks` (`CodeLayout`) gives its frozen
width, which the client's `frozen_width` reads alongside tables. A
gutter that would leave the code under two columns is not drawn
(entry with `frozen_width` 0). The story's `sel.get` criterion stays in
tui 5's mouse-selection; here it is checked on the position map. Two
red-test mistakes were fixed by the orchestrator (a block owns the blank
line above it; `view.render` trims trailing blanks). Mutants on the
diff: 51, 4 survivors killed by tests. **tui 6 now waits only for its
demo.**

**2026-10-10:** layout bug fixed, merged and ticked
(`plan/markdown/milestone-2-layout/unmapped-mark.md`, split roles;
Andreas approved the red test). A unit that joined the grapheme before
it and is wrapped to the start of a line is measured again there
(`Item::alone`, `Wrapper::place`). Mutants on the diff: 2, both caught.
Left alone: `Wrapper::word` sums joined widths for its "fits" check.
Found on the way: at `PROPTEST_CASES=2000`, `a_mode_never_loses_text`
and `code_in_containers_shows_every_character_once_and_no_prefix`
abort on proptest's reject limit (on `main` too); their generators
filter too much.

**2026-10-07:** term 4 and tui 4 have all stories merged and ticked;
both milestones wait only for their demo (as do tui 8 and core 4).
Andreas had no time for demos today. Merged: mouse-events (SGR
reports decode to `Token::Mouse` click/drag/wheel; the reader drops
them until tui 5 uses them), mouse-release (met by mouse-modes; one
PTY test for `codeless ctl term.mouse` against the viewer, decided
by Andreas), option-toggles (`view.line_numbers` in effect: a
numbered gutter for source and text files; `- N` in less, `#` in
vi/emacs, decided by Andreas), search-ui (`/` `?` incremental search
with highlighting; `prompt.open kind=find|filter` in panes), help
(`f1`, `g ?`, less `h`/`H`; generated from `keys.effective` and
`rpc.discover`; emacs `ctrl-h m` dropped, the lint reserves
`ctrl-h`). Milestone-end `cargo mutants` (314 mutants over both
milestones' code since 77733c7): 66 survivors, all killed by tests or
removed as redundant code; the equivalents left are gutter.rs
`numbered` (lines never wrap yet), search_marks.rs `col < frozen`,
view.rs `gutter > 0`.

Notes from today:

* **Layout bug, found by `anything_lays_out_validly`** (proptest,
  random): markdown `_\u{d46}*\u{11937}*` (`_െ*𑤷*`) at width 1 has
  a cell, line 1 col 0, that maps to no source position. Old
  `codeless-layout` code, not today's. The seed was not committed;
  add it as the red test of a bug story (layout's source mapping:
  split roles).
* Older code with surviving mutants, outside today's diff: pane.rs
  `refocus` history branch (391), prompt.rs `accept`/`transpose`/
  `recall` (119, 208, 223), view.rs `render_body` (9), codeless-term
  decode.rs and `Reader` (49).
* Reopening a search the other way restarts the session from the
  current view, so `esc` then returns there, not to the first start.
* `sel.*` commands are bound in the profiles but not registered yet;
  the help pane shows them as "(no description)" (tui 5).
* The help pane reads its content when it opens; `keys.bind` while it
  is open shows next time.
* The toggle's status message ("view.line_numbers: on") appears for
  real keys, not for `keys.feed` sent as a command.
* Agents' `cargo mutants` runs leave `mutants.out/` in worktrees and
  a failing proptest leaves `*.proptest-regressions`; clean both
  before removing a worktree.


**2026-10-06, later:** markdown 4 (render-ansi, P41: one `--color`
flag, `auto|always|never|none|16|256|rgb`) and term 2 demoed by
Andreas and ticked; milestone-end `cargo mutants` found 16 survivors,
all killed by new tests. keys 2's real-chain boxes ticked (Andreas ran
vi and emacs on kitty → et → zellij). Merged and ticked: term 4
mouse-modes (`term.mouse`, option `term.mouse`, `--mouse`), tui 4
command-prompt (P42: `prompt.edit action=complete` for `tab`). An
external review by Codex led
to core 5 (hardening: bounded event queues and request lines; limits
go into `docs/command-api.md` before dispatch), a character-device
criterion in markdown 5's large-files story, and an Internals section
in the backlog. cargo-mutants 27.1.0 installed.

Notes from this session:

* Worktrees go under `../codeless-wt/<story>`; fast-forward merges;
  rebase on `main` and rerun CI when `main` moved.
* mouse-release's last criterion conflicts with headless sessions
  (1006 without a terminal); see the note in that story.
* Under NO_COLOR, emphasis is italic (themes), dropped on terminals
  without italic; Andreas accepted, revisit if it bothers.
* `frame.rs` (TUI) writes named colours as `38;5;n`; `sgr.rs` (render)
  writes 30–37/90–97. A real 16-colour terminal may want the latter in
  the TUI too (term 5, tiers).
* The command prompt's `prompt` key context is pushed after dispatch
  (like hints): one `keys.feed` with `:` plus text types into the
  document context.

**2026-10-06:** tui 8's two last stories merged and ticked (opening a
directory, P38; paragraphs use the full width, P39, option
`view.join_lines`); the milestone still needs its demo. New milestone
**core 4, development tooling** (P40): `cargo xtask red <range>`
(merged, ticked) and `cargo xtask ci-container [JOB…]` (merged, ticked; milestone demo pending).
**Red step now enforced**: every story branch has `red:` commits,
checked by `cargo xtask red main..<branch>` before merge (CLAUDE.md,
execution guide). Hosted CI pipelines 9 and 10 failed with a full disk
on the shared runner; `.gitlab-ci.yml` now sets `CARGO_INCREMENTAL=0`
and line-tables-only debug info. A PTY test of story A raced
(status line drawn after the rows): found by `cargo xtask stress`,
fixed; run stress for any story with a PTY test.

Notes from today:

* `ci-container` seeds the job's `CARGO_HOME/bin` with the image's
  rustup proxies (the local `rust:1` refused to run without); GitLab's
  runs did not need that. Leaves the image (1.7 GB) and named volumes
  `codeless-ci-<job>-{cargo,target}`; `--fresh` drops the volumes.
* `xtask red` runs the whole workspace suite per red commit, in
  `target/xtask-red`; a killed run leaves that path, and the next run
  refuses to start until it is removed (happened to Andreas on the
  demo). Improvement for later: a pid file, so a dead run's worktree
  is cleaned without asking. Fast-forward merges keep `red:` commits
  on `main`, so a range on `main` checks them again (slow, not wrong).
* `ci-container`'s first run found a race: two `codeless-core` dir
  tests shared a scratch directory (fixed). Both jobs pass locally with
  the CI disk fix. Its cache volumes take about 30 GB (musl target the
  largest); `podman volume rm codeless-ci-linux-musl-target` etc. or
  `--fresh` when the disk is short.
* Render snapshot tests no longer read the user's configuration.
* `hard` on `break` is `Option<bool>`, serialised only on breaks; a
  setext heading's soft break joins too (CommonMark).

**Phase 3 is under way: 28 stories merged and ticked today**, each
verified by the orchestrator (`cargo xtask ci`, fmt, clippy; `cargo
xtask stress` for anything touching threads, the reader or the query
engine) and merged fast-forward onto `main`.

Milestones done and demoed: **core 3** (configuration), **markdown 3**
(tables), **search 1** (in-document search), **keys 3** (user keymaps).

Milestones with stories left:

| Milestone | Left |
|---|---|
| term 3 ⚠️ | All five (clipboard, hyperlinks, URL policy); real-chain checklist for Andreas |
| core 5 | Bounded queues and requests (new; limits into command-api first) |
| tui 5 ⚠️ | All five; needs tui 4, term 3, term 4; demo on the real chain |
| tui 6 | Line numbers |
| tui 8 | Opening a directory (`codeless plan/`); paragraphs use the full width (soft breaks joined, `view.join_lines`); both added 2026-10-05 |

Decisions taken today (`docs/decisions.md`): **P34** bincode
advisory ignored narrowly (Andreas chose it after the alternatives were
researched; revisit triggers in deny.toml), **P35** codeless-term reads
`/dev/tty` with its own decoder (crossterm turned query replies into
keys), **P36** options without a consumer say "not yet in effect",
`config.dir` dropped, **P37** prompt editing state in the client,
completion in core. New user doc: `docs/configuration.md`.

Notes for the next stories:

* `prompt.complete` returns `prefix` including the typed word and no
  `start`; the client inserts the part of `prefix` after the longest
  tail of the text before the cursor that `prefix` starts with. The
  command-prompt story must do exactly that.
* `prompt.edit` is registered in the tui; the `prompt` key context
  exists in vi/emacs/less, but nothing pushes it yet (`prompt.open`
  is the command-prompt story).
* Lazy highlighting is started by the Rust method
  `Session::highlight`; tokens arrive as `doc.progressed` events
  (no stored spans). There is no `doc.highlight` command; adding one
  is a contract change. Coloured rendering (render-ansi) and the TUI
  must consume the events.
* `codeless-command`'s `Context::other_state<T>()` exists for commands
  spanning two state slots (used by `config.reload`).
* Layout has per-block `BlockMode {Wrap, Scroll}` in `LayoutOptions`;
  `view.wrap` (`W`) and `view.record` (`x`) and `view.hscroll` (`,` `.`,
  shift-arrows) are client commands.
* Options still not in effect: `tui.breadcrumbs`, `view.wrap` (as the
  document default), `view.line_numbers`, `view.raw_control`,
  `search.case`, `term.quit_if_one_screen`, `term.alternate_screen`.

Wrinkles left (new today):

* Search scans the whole document, not the visible window first; fine
  at fixture sizes, needed before large files (main-loop rule).
* With OSC 11 in the query batch, a terminal that answers DA1 but not
  OSC 11 keeps the batch open until the deadline, so quitting within
  the first second waits up to 1 s.
* A lone Esc resolves after 100 ms (own decoder).
* The record view does not scroll; long records are cut at the bottom.
* `codeless render` draws Unicode unless `--glyphs` is given; only the
  viewer follows glyph detection.
* `keys.bind` bindings are dropped by `config.reload` (whole user layer
  replaced).
* Disk: every worktree builds its own `target` (9 to 12 GB each);
  the disk hit 100% once. Run cargo with `CARGO_INCREMENTAL=0` and
  `cargo clean` merged worktrees.
* Subagents still skip TDD's red step often, despite the brief.

Older wrinkles still open: `keys.feed keys="t esc"` resolves `esc` in
the old context; less-profile `esc` waits for the sequence timeout in
the dir pane; `dir.up` scrolls the selected entry to the pane top;
`xtask/src/licences.rs` hand-written JSON parser.

Andreas's notes from the keys 2 check, still for later: a toggleable
which-key line (now possible with core 3); messages stay until the next
key; help screen is tui 4 (`F1`, `g ?`); zellij takes
`alt-n`/`alt-p`/`alt-<`/`alt->`.

**2026-10-10, demos:** term 4, tui 4, tui 6, tui 8 and core 4 demoed
by Andreas and ticked (term 4 without click and wheel, which do nothing
until tui 5; core 4: Andreas ran `ci-container`, both jobs passed).
**No demo is pending.** Andreas: bookkeeping for completed items needs
no asking. What the demos found is planned: **tui 9** (phase 3,
11 pts: the prompt cursor is invisible because `status` is already
reversed; `esc` clears the search highlight in vi and emacs; help as a
document where `q` goes back; a label and group per bound command in
`profiles/labels.toml`, checked by `keys.lint`; the help opens on a
one-screen key sheet built from them) and **tui 10** (phase 6: row
separation in wrapped tables, row number in the record view,
continuations after a prefix in the status line, the active profile
shown). The key sheet is the "glance" Andreas asked for, decided
2026-10-10 after the one-line hint bar and a popup were dropped; the
tui 10 story on the active profile overlaps the sheet's heading, skim
it then. The contracts for it are written: `docs/decisions.md`, P43
(`help.open context? columns?`, document kind `help`, key context
`help` where `q` and the help keys are `nav.back`, `help` no longer a
pane, `keys.effective` with `label` and `group`).

**tui 9 is done: demoed by Andreas and ticked (2026-10-11).** He
decided: `G` keeps "go to line"; `T` keeps "show contents" (the sheet
needs brief labels; the difference from `t` is focus); `x` stays on
the sheet; `esc` does not leave the help (it does not close a pane
either); the emacs sheet not fitting 80x24 is accepted. Offered and
not taken: a "reference only" flag in `labels.toml`; the client giving
its column count on the first `help.open`, so the help is generated
once. From the demo came a seventh story, **help-links, merged and
ticked 2026-10-11** (decided by Andreas after an opinion by Fable):
each key on the sheet is a link to the line of its entry in the
reference (`#L<n>`; a click or `f` follows it, `q` returns to the
sheet); the reference line leads with the sheet's label and is in
case-insensitive order (in the help only, `keys.effective` is as it
was); a section whose context falls through says that the keys of
document work there too. Under it a bug in `nav.follow` and
`doc.links check`: a link to the current document was refused in a
document that is not a file. Mutants on the diff: 42, none missed.
Not tried in a real terminal by anyone but Andreas. P43's wording of
the reference does not mention the label; amend it when it is next
touched. The first six stories were merged and ticked 2026-10-10: prompt-cursor, search-clear-keys, key-labels, help-readable,
stale-search-marks (a search belongs to the document it ran in:
`Open.searched`, by path and revision), key-sheet. For the demo and
after it:

* The vi sheet fits 80x24 exactly, no row to spare. The emacs sheet
  does not fit one screen at 80x24 (`backspace` widens a key column).
  From the toc and dir contexts Session (`quit`, `help`) is only in
  the reference.
* Labels Andreas has not read yet: `crates/codeless-keymap/profiles/
  labels.toml`. Weak ones: "go to line" (`G`), "show contents" (`T`)
  beside "table of contents" (`t`), "record view" (`x`).
* `q` in a help with nothing to go back to fails with
  `nav.no_history` (only through `ctl` with no document). It needs a
  command meaning "leave this document, or the session if it is the
  last": a contract addition for Andreas.
* The client asks for the help again at its own column count, so
  every `f1` generates it twice.
* The prompt cursor is invisible on a terminal with neither reverse
  nor underline (term 5).
* An incremental search still open during a jump is one global
  `live_search`, unchanged.
* Mutants on the milestone's diffs: 379; survivors killed by tests or
  removed as redundant code, except 5 judged equivalent
  (`help/sheet.rs` `fill` and the budget boundary, where the search
  for the lowest height compensates; `tui/src/help.rs:95`).

**markdown 1** bug story html-block-overlap merged and ticked: comrak
gives a block's end column in expanded columns (tabs, list indents);
`Ctx::offsets` now clamps the end into its own line. Left: start
columns after tabs may have the same mismatch; nothing shows it yet.

**term 3** (2026-10-10): osc52 merged and ticked (`clip.copy`,
`codeless-term/src/clipboard.rs`, registered in
`crates/codeless/src/clip_commands.rs`; result `{bytes, truncated}`).
hyperlinks merged and ticked (split roles; OSC 8 only through
`codeless-term`'s `hyperlink::enclose`; its decisions are in the story
file; mutants: 187 then 115 on the diff, none left but two that loop).
clipboard-policy, native-clipboard and external-url-policy merged and
ticked: **term 3 is done: Andreas ran the real-chain checklist on
2026-10-11 and every item passed** (results in the milestone file: et
sets `SSH_CONNECTION` and `SSH_CLIENT`, not `SSH_TTY`; mosh does not
pass on a copy identical to its last one, now in
`docs/configuration.md`). How each was built is in its story file ("As
built"). Decisions taken by the orchestrator for Andreas to revisit
(P44 and the story files): only `http`, `https`, `file`, `mailto`
become hyperlinks, only in markdown documents; `clip.copy` through
OSC 52 with no terminal is 1006; a clipboard program is started, not
awaited (a copy waits up to 50 ms for the text to be handed over), and
the native one is never killed; an external URL with a control or bidi
character is refused; the `command` policy runs `http`, `https`,
`mailto` only; `ask` is answered with the new command `view.answer` in
the new key context `ask`; `codeless-tui` may depend on
`codeless-platform`; the status line gives a message two thirds of the
row.

**tui 5** (2026-10-10): select-mode and yank merged and ticked
(`sel.*` in `crates/codeless-tui/src/{selection,yank}.rs`; the `select`
context falls through to `document`; copied text is `doc.text`'s
sanitised text, and a hostile path or URL is refused).
mouse-release-ui: the status-line indicator (`mouse`, `mouse off`,
`no mouse`) is merged, the story is not ticked. mouse-navigation merged
and ticked (how it was built and its decisions are in the story file:
a click in a pane selects and focuses, it does not open; the wheel
scrolls what is under the pointer; clicks are ignored while the prompt,
the hints, a question or a selection is active). **mouse-selection merged and ticked** (2026-10-11, split
roles; how it was built is in the story file). A drag selects from the
press cell to the pointer, both characters included, and copies on
release; a click with a selection active clears it. Found on resuming:
a drag that ended on the top or bottom of a code block's frame took a
backtick or the whole fence, and on a table's rule a character of the
rule; such a row now stands for the nearest row with text on the drag's
side, and `mouse::source_offset` gives `None` for its cells. Mutants on
the diff: 74, one survivor, removed as redundant code. The first CI
run failed on a flake in older code, fixed: `codeless-platform`'s
`clipboard_command` test of a missing program forked without the
file's serial lock (6 of 300 runs failed, then none).
For Andreas at the demo: a selection is a range of the
source, so a drag from inside a link's text copies the markup between
its ends (as a selection of bold text copies `**bold**`); whether a
copy should be the rendered text is a design question.
**Two decisions wait for Andreas:**
(1) there is no cursor column, so a keyboard selection is
line-granular and the demo's "three words" cannot be done with keys: a
column cursor with its motions is an unplanned story; (2) nothing can
toggle mouse reporting (`term.mouse` without `enabled` reports):
`term.mouse toggle=true` with one key (`M` proposed), or two keys.

**Bugs found today in older code, each a story:** keys 1
digits-in-text-contexts (digits `1`–`9` typed in the prompt were
swallowed as counts; the rule is in `docs/command-signatures.md`),
merged and ticked; markdown 2 list-escape-unmapped (a text span after a tab list indent
started one byte late; fixed in `codeless-markdown`, not layout), merged
and ticked. Two more came out of it, both merged and ticked: markdown 1
tab-shift-spans (every inline node on such a line is shifted by the
same amount; the shift is read from the line's first node) and
markdown 1 lazy-quote-empty-span. Left, not planned: emphasis or a
link after a multi-line code span on a shifted line.

**core 5** bounded-io is merged and ticked (2026-10-10); the milestone
waits for its demo (the script in the milestone file). Its limits are in
`docs/command-api.md` (1 MiB per request line, 1024 events per
subscription: the story's suggested values, for Andreas to revisit).
The bound first broke `codeless render` (highlighting lost after the
1024th code block, since render drained `doc.progressed` only after the
job); fixed with `Bus::subscribe_in_process`, unbounded, for consumers
the program itself drains. Left: `events.unsubscribe` waits on the
writer lock of a stalled client; `ctl`'s own line reading is unbounded.

Working notes from this session: tests that write a script and run
it at once can fail with "text file busy" under parallel tests (a
thread between fork and exec holds the file open); retry on
`ExecutableFileBusy`, as `crates/codeless/tests/external_policy_pin.rs`
does, or hold a lock, as the native clipboard tests do. every worktree's `target` takes 11
to 23 GB and the disk reached 93%; remove a worktree as soon as its
branch is merged. `cargo xtask red` leaves `target/xtask-red` and a
git worktree entry when killed: `rm -rf target/xtask-red && git
worktree prune`, and run it alone, not chained. An agent that waits
with `pgrep -f "cargo test"` never returns while other agents test.

**core 5 is done: demoed by Andreas and ticked (2026-10-11)** (the
script in the milestone file: 12 MB to 20 MB and flat, 1 753 of 6 001
events read, a gap in `seq` from 1752 to 6001). It has a second
story, bounded-redraws, merged and ticked the same day. Found rehearsing the
demo: the headless session's virtual client kept every redraw it ever
made, so 100 000 `view.goto` to changing lines took `serve --headless`
from 17 MB to 105 MB. It now keeps its latest 256
(`REDRAW_RECORD_BOUND`) and counts all (`Client::redraw_count`); the
same run ends at 18.6 MB (the implementer's measurement, release
build). The socket black-box test was dropped as too slow (minutes);
an in-process test drives a headless loop instead. Mutants on the
diff: 10, none missed. The demo script lacked `ctl --stream` (fixed in
the milestone file); only `doc.opened` was seen on a `*` subscription
while rehearsing, `view.goto` and `nav.goto` publish no event, so the
demo drives `doc.open`. Left: the implementer measured 0.7 ms per
`view.goto` on a release server, not looked into.

**tui 5 copy-on-select merged and ticked (2026-10-11)**, decided by
Andreas after trying the idea out in conversation: a drag no longer
copies by itself. Option `tui.copy_on_select`, boolean, default false;
the selection stays after the release in both modes and ends with a
click, `esc`, a new drag or `y`. With the option on the release copies
through `sel.yank` and selects the same range again (no contract
change). Mutants on the diff: 8, none missed. Written and waiting in
tui 5: `click-select` (double and triple click; skim before dispatch),
and mouse-release-ui's key. Designed with Fable the same day and
waiting for Andreas's approval of the contract additions: a cursor
mode for keyboard selection (key context `cursor`, `view.column`,
`view.cursor col`, motion targets on `view.goto`; four stories, 17
pts), `term.mouse toggle=true` (`ctrl-x m` fails the safe-keys lint,
`M` is free in all three profiles), and no primary selection (zellij
and mosh would turn it into a clipboard write).

**Tried by Andreas in the terminal (2026-10-11):** the help's links
("works great"), and mouse selection with copy-on-select in both
modes. From it a bug story, markdown 2 `link-in-emphasis` (a link
with bold, italic or code inside is not drawn as a link), written
with a decision of the orchestrator's for him to revisit. He went
away with "go ahead as far as you get". Merged and ticked since, each
verified by the orchestrator (red check, `cargo xtask ci`, mutants on
the diff; stress where a PTY test is involved): **tui 5
mouse-release-ui** (`term.mouse toggle=true`, `M` in the three
profiles, the sheet's budget 48, the vi sheet still 22 rows at 80x24),
**tui 5 click-select** (a second click on a cell within 400 ms selects
the word, a third the source line, by the client's clock, which tests
advance; the first click acts at once), **markdown 2
link-in-emphasis** (`Theme::resolve_run(class, linked)`: a linked run
has the link's underline and colour over its class, code keeps its
colour; the help sheet's keys are underlined now), and **tui 11
column-cursor** (split roles; `view.column`, `view.cursor col`,
`PositionMap::units`, the cursor one source offset in
`crates/codeless-tui/src/column.rs`, the sticky column read from where
the character is drawn; two given tests corrected by ruling). **All
stories of tui 5 are done; it waits for its demo on the real chain.**
None of this has been tried in a terminal. For Andreas at the tui 11
demo: on a cell already reversed (a search mark, a selection) the
cursor differs only by bold; on a table's rule the column cursor
reports the delimiter's line. Limits left: no cursor in the record
view; the view does not scroll sideways to a cursor outside it. **tui 11
column-motions merged and ticked** too (split roles; the seven
`view.goto` targets in `crates/codeless-tui/src/column_motion.rs`,
walking the places of `column.rs`; two given tests corrected by
ruling; its rulings and limits are in the story's "As built": vi's
word rule except that an empty line is no stop and `w` at the last
word does nothing, wrapped table cells walked in drawn order, a text
`value` for `line`/`percent` is now `view.bad_value`). **tui 11
cursor-select merged and ticked**: `v` (`esc v` in less) enters the
mode, context `cursor` above the pane layer while the column is on,
`sel.start` anchors at the column cursor and the free end follows it,
a yank, any jump (a search match too), a pane taking the focus and the
prompt leave it; the status line says `cursor`, `select` or `lines`;
the vi sheet still has 22 rows. It also fixed the `select` context
dropping a count or a sequence typed key by key. **Known hole, waiting
for Andreas's decision on a keymap rule:** `f`/`F`/`t`/`T` plus a
character cannot be typed by hand where the document binds the key
alone (all four in vi): the keymap resolves by whole sequence over the
context chain and runs the document's key after 50 ms. Proposed: a
nearer context's longer binding hides a farther context's binding of
its prefix. **Found by Andreas on the tui 5 demo (2026-10-11), also
waiting for his decision:** `V` and a triple click select source
lines, which in a joined paragraph are arbitrary pieces of the rows
drawn (proposed: the rows seen); and `j`/`k` in a selection scroll the
text under the cursor, so the selection's start leaves the screen
(proposed: in `select` and `cursor` they move the cursor and scroll at
the edge; needs a command for "move the cursor a row"). **tui 5 is done:
demoed by Andreas and ticked (2026-10-11)**; the code-block drag, the
double click and `M` passed, and what he found about lines and
scrolling went to tui 11 with his agreement. Its milestone-end mutants
run (389) left 3 survivors, all in `Source::line_of`, pinned by the
cleanup story test-hygiene (merged; it also gives each `mouse_state`
test a file of its own). **tui 11 cursor-placement merged and ticked**
(the mode starts on the first search mark of the cursor line; a click
in the mode places the cursor). **Decided by Andreas the same day, P48,
contracts written:** the innermost key context wins; a line when
selecting is a row as drawn; in the mode the cursor moves and the text
stays (`view.goto target=row`, no scroll margin); `sel.start` turns the
column on, so `V` enters the mode; the cursor shows on an empty line; a
search in the mode keeps it. Stories innermost-context and
rows-and-cursor are in work, search-in-mode waits for the second.
Working method from now on: the orchestrator (and the implementing
agent) walks through a story's result in a real terminal with `tmux`
before a demo, and stories that move things on screen carry stability
criteria; Andreas's finds were all behaviour the tests had been told
to expect. Andreas: cleanup stories need no asking in this project
(memory); and "language support is more important" than selection
polish — asked what he means, not answered yet.

**core 4 gained two tooling cleanups, asked for by Andreas, both
merged and ticked (2026-10-11):** `cargo xtask red` writes
`target/xtask-red.pid` and a new run clears the leftovers of a dead
run by itself (it refuses only while that process lives, asked with
`kill -0`), so the `rm -rf target/xtask-red && git worktree prune`
ritual is gone; and `xtask/src/licences.rs` reads `cargo metadata`
with `serde_json` (335 lines to 139). Andreas on asking first: small
cleanups already listed here as wrinkles could have been started and
reported; he was asked whether to make that a standing rule and had
not answered. A brief for an agent must forbid `pkill -f`: one killed
by name across worktrees today.

**Later on 2026-10-11, merged and ticked** (each verified by the
orchestrator: red check, `cargo xtask ci`, a walk through the result in
`tmux`): tui 11 innermost-context (the nearer key context is asked
about the keys typed so far at every key, its fallback only for what
it neither binds nor begins; `f` then a character works by hand in the
cursor mode, vi's help keeps `g g`), tui 11 rows-and-cursor (`V` and a
triple click select rows as drawn, `view.goto target=row` on `j`/`k` in
the mode, a motion scrolls only at the view's edge, the cursor shows on
an empty line, `sel.start` turns the column on), **code 1
source-documents** (crate `codeless-source`; kind `source`,
`language?`), **code 1 source-highlighting** (the job covers a source
document; `render --color` colours a Rust, Python or shell file) and
tui 11 search-in-mode (a search made in the mode keeps it and puts the
cursor on the match, `n`/`N` too, `esc` in the prompt puts it back; the
orchestrator's walkthrough found the cursor lost on a heading's spacer
row after a search that found nothing, fixed before merging), and
**code 1 viewer-colours-code** (the viewer starts the job and paints
tokens as chunks arrive, `crates/codeless-tui/src/tokens.rs`; seen in a
terminal on the release build: a Rust file and a markdown Python block
in colour). Andreas: source code matters more than keyboard selection;
"syntax highlighting already makes it a good codeless, navigation will
be a killer".

**2026-10-12** (Andreas away, answering short questions; no demos).
**code 1 is built: every story is merged and ticked, and the milestone
waits for its demo.** Merged today, each verified by the orchestrator
(red check, `cargo xtask ci`, a walk through in `tmux`, mutants on the
diff; stress where there is a PTY test or a thread): csv-tables (a
`.csv` or `.tsv` is a `table` document, on `csv-core`),
goto-line-arguments (`+N`, `+/PATTERN`, `FILE:LINE[:COL]`;
`crates/codeless/src/opening.rs`), long-lines (`guarded` on a block,
`source.long_line_threshold`, the job skips such lines),
tabs-and-editorconfig (`Document.tab_width` from `.editorconfig`
through ec4rs in `codeless-fs`, option `tabs.width`, default 4 by
Andreas's choice, `charset = latin1`), and csv-record-row, a bug found
on the way (`Line::row` in the layout; the record view took the row
above in a CSV file). All four older stories were stale against the
code and were adjusted before dispatch ("Adjusted 2026-10-12" in each;
contracts P49, approved by Andreas). What each left is in its "As
built". To know:

* Milestone-end mutants on what code 1's first three stories changed
  (183, on top of each of today's diffs): one survivor, equivalent
  (`tokens.rs`, `Held::distance`, `<` against `<=` where both sides
  give 0), and one that loops.
* `FILE:120:5` goes to the line; the column is parsed and not applied
  (it would turn the cursor mode on). For Andreas.
* An invalid `--set` value (`--set tabs.width=17`) is ignored without
  a message; `config.set` refuses it. Older, not planned.
* A 5 MB file takes about 2 s and 0.7 to 1.4 GB to open, whatever its
  lines: the whole document is laid out at once. The numbers are in
  markdown 5's large-files story; it is not a matter of long lines.
* The repository has an `.editorconfig` (`root = true`, no section),
  so no fixture reads one from above it.
* Still open from 2026-10-11, not planned: `fs.classify` calls an
  unknown extension `text` while it opens as `source`; a far jump
  inside one very long code block colours late (the job starts at the
  block's first line); the viewer's wake-up borrows
  `Event::JobFinished`.
* `python3 plan/check.py .` checks the plan tree (links, totals,
  sections, a model per story); the script the earlier handoff
  mentions was never in the repository.

**code 2 is replanned and begun (P50, D6, D7; Andreas, 2026-10-12).**
He asked what tree-sitter's C really costs; the answer is
`docs/research/tree-sitter-consequences.md` (nothing new for a native
build, a broken build on musl without `musl-gcc`, 23 MB more binary,
C parsing untrusted files, and queries missing or broken for four of
twelve languages; the highlighter's scopes give nearly the same
outline in pure Rust). He chose **scopes first, tree-sitter as a cargo
feature**. A Fable agent rewrote the milestone: **code 2 is "code
navigation"** (nine stories, 38 pts: the outline of a source file in
the contents pane and under `] ]` first, then `sym.index`,
`sym.definition`, `sym.references`; nothing needs search 2 before
story 9, which needs nav 4), and **code 5 is tree-sitter** (four
stories, 15 pts, feature `tree-sitter`, on in release binaries).
Contracts: `Symbol` in the model, tier 1 rewritten, the `sym.*`
signatures, rule files `crates/codeless-highlight/rules/<language>
.toml` that a user replaces from `<config>/rules/`. Merged and ticked:
highlighted-languages (thirty more languages are coloured; the list is
kept in two places against the story, see its "As built").
**scope-symbols** (definitions and references from
the highlighter's scopes, twelve rule files) and **rule-neighbours**
(a story added on the way: a rule may have `after` and `before`, the
literal text beside a name, which finds Rust and Julia constants and
calls through a path) are merged and ticked too. What the scopes
cannot tell is listed per language in scope-symbols' "As built".

**source-outline** (`doc.outline` and `sym.outline` for source files;
the symbols come from the highlighting job and are stored when the
main loop collects it; `sym.upgraded`): merged and ticked (split roles; stress 10 of 10; its
"As built" has the hook, the store and the measurements). The job's
result carries the number of symbols, not the list: with the list,
collecting a large file's job cost the main thread 17 to 31 ms.

**contents-pane-for-code** (the pane lists a source file's
definitions; `] ]` and `[ [` step through them) is **built on its
branch and not merged**: branch `contents-pane-for-code`, worktree
`../codeless-wt/contents-pane`, two commits on top of source-outline.
Its suite passes and its red commit is red; **four mutants survive**
and must be settled first (two missing tests, one redundant
condition, and a thread that wakes the loop on `sym.upgraded` which
may not be needed at all). The story file says exactly which and how
("State 2026-10-12"). Then: `cargo xtask ci`, `cargo xtask stress`,
a walk through in `tmux`, merge, tick.

**Found and planned, not started:** outline-without-colour (3 pts,
opus, split roles): only a client that paints colour starts the
highlighting job, so with `NO_COLOR` or in a headless session a
source file's outline never arrives. Proposed: asking for the outline
starts the job.

**For Andreas to review in P50** (each was taken with a default):
Julia and C# stay on the scope tier; keys vi `g d`/`g r`, emacs
`D`/`R` with `alt-.`/`alt-,`, less `t`/`T`; several candidates open a
`results` document, no picker; a user's rule file replaces the shipped
one whole; the outline of an open file arrives when its highlighting
job ends; `sym.definition` and `sym.references` start the index once
per session; a rule's `after` and `before`; asking for an outline
starts the job (outline-without-colour).

**Andreas, 2026-10-12, evening:** he has switched from markless to
codeless for daily use, and wants to publish it as a crate ("not
today"). That is release 2 (packaging: the whole workspace from
GitLab CI with trusted publishing; crates.io login is GitHub-only,
the private account, never `andreaskalin-rs`), which is ⚠️ on his
accounts; skim it against the workspace as it is now (twenty crates)
before it is dispatched, and decide with him whether a first publish
waits for phase 4 or goes out as 0.1 now that phase 3 is built.
Reserving the name `codeless` on crates.io is still his to do. He
works on this some evenings, not daily: write so that a session days
later starts cold.

**Where the versions stand:** 0.1 (phases 1 to 3) is built; only tui
11's demo is open. 0.2 (phase 4, 213 pts): code 1 is built (27 pts),
the other twelve milestones are not started. 0.3 (phase 5, 135 pts):
code 2 has four stories merged and two more built. code 2 runs ahead
of the rest of 0.2 by Andreas's priority (code navigation first).

**2026-10-13** (Andreas away; no demos). Merged and ticked in code 2,
each verified by the orchestrator (red check, `cargo xtask ci`, stress,
mutants on the diff, a walk through in `tmux` or with the binary):

* **contents-pane-for-code**: its four mutants settled. The thread
  that woke the loop on `sym.upgraded` was not needed and is gone (the
  turn that collects the job refreshes the pane); the client
  subscribes when the loop opens its first document. The guard for a
  cursor on a continuation row was removed instead of tested: a source
  line never wraps (one commit, revertible).
* **symbol-index** (8 pts): crate `codeless-index`, `codeless_fs::walk`
  and `walk_while`, the cache directory in `codeless-platform`,
  `sym.index` (a job) and `sym.search`. This repository: 1 005 files,
  70 000 symbols, 7 s cold and 0.08 s from the cache (release). A
  second agent reviewed it; its six findings were fixed before the
  merge (the story's "As built"). **For Andreas:** a served session
  never reads the cache in `sym.search` (40 ms on the main thread), so
  it says `complete: false` until `sym.index` has run in it; `limit`
  has no upper bound (100 000 results hold the main thread 45 ms); the
  error kinds 1001 `sym.root_not_found`, 1003 `sym.not_a_directory`
  and `sym.unreadable` were added to `docs/command-signatures.md` by
  the orchestrator.
* **outline-without-colour** (split roles): `doc.outline` and
  `sym.outline` of an open source document start its highlighting job
  when none runs, once per document and revision; the viewer reads the
  outline after it has started its own job, so with colour on there is
  still one job per document. The story was wrong that `serve
  --headless` had no outline (its virtual client paints colour). One
  given test was corrected by ruling. Limit: after a cancelled or
  failed outline job the outline stays incomplete until a client
  highlights or the document is reopened.

user-rules and goto-definition each got an "Adjusted 2026-10-13"
section against symbol-index as built (what is read from the cache
file is not trusted; the index and open documents take the rules from
one place; a rule file for a language codeless does not detect is
reported and ignored).

**2026-10-13, later** (Andreas ran demos in the afternoon, then
away). Merged and ticked, each verified by the orchestrator:

* **code 2 user-rules**: `<config>/rules/<language>.toml` replaces or
  adds a rule file; one `RuleSet` in the configuration feeds the
  highlighter and the index; `sym.rules`; a shipped `awk.toml`;
  `config.reload` with changed rule files starts the highlighting job
  again for the open source documents that had one (found in the
  orchestrator's walk: the pane stayed stale). For Andreas:
  `config.sources` has no failures (a broken rule file shows in
  `config.reload`'s `failures` and at start-up); `sym.rules --raw`
  prints JSON.
* **tui 11 blank-rows** (P53, from the demo): every blank row is a
  row to stand on and has one marked cell inside a selection; a
  spacer (a blank the layout draws for no source line) yanks nothing.
  After the merge `cursor_mode_property` failed on random seeds: its
  model was from before P53 (fixed), and one real bug came out of it
  (`V` on the blank under a heading, then `j` onto the first character
  of the next line, selected nothing; fixed with a red test). All tui
  property files pass at 3 000 cases. **Unexplained:** one run of
  `mouse_select_property` died with SIGSEGV, no panic and no seed;
  eight more runs at 3 000 cases passed. Watch for it.
* **term 3 clipboard-in-a-multiplexer** (P51, from the demo): merged,
  **not ticked: it waits for Andreas's real-chain check**. Inside
  zellij, tmux or screen `auto` copies both ways (`osc52+native`): the
  environment there says where the session was started, not where the
  reader sits. Found at the demo: Andreas on his laptop, kitty to et to
  a zellij started locally on the desktop, and `y` went to the
  desktop's clipboard.

**The demos (Andreas, 2026-10-13):** code 1 passed ("Wow!" for the
CSV table) and what is built of code 2 passed ("Excellent!"; flat
outline accepted for now, nested perhaps later). tui 11: the keys
work in vi and emacs; yank went to the wrong machine (above); his
rulings are P53. **To tick with him: code 1's milestone, and tui 11
after he has seen blank-rows and yank work.** Decisions P51 to P53
are in `docs/decisions.md`; another session took P54 and P55 (ext 2),
so the next is P56. In the backlog: `FILE:LINE:COL` marks the column.
The orchestrator's demo script was wrong twice: `--profile emacs` is
a configuration profile (the key profile is `:keys.profile
name=emacs`; story key-profile-option adds `keys.profile` and
`--keys`), and the editorconfig fixture sets `tab_width` for `*.py`
only.

**For Andreas to decide or review** (taken alone on 2026-10-13):
`osc52+native` as the name and the both-ways rule (P51); `--keys NAME`
(P52); a selection by characters started on a spacer takes the first
character of the block below (P53 is silent); `sym.search` has no
upper bound on `limit`; a served session never reads the index cache
in `sym.search`; the three error kinds of `sym.index`; the guard for
a continuation row removed in contents-pane (a source line never
wraps).

**2026-10-13, evening.** Decided by Andreas (P56, after a second
opinion by Fable): the key sheet is not held to 80x24; the less
profile's cursor mode has no till, so `t` and `T` there are go to
definition and references; a single candidate is followed even when
the answer is not complete. Also from him: references go untracked to
plan to docs only (`CLAUDE.md`, "Where things live"; the references
from `docs/` to `plan/` that exist stay until `plan/` is removed), and
the three references to a file under `untracked/` are gone. The key
sheet's layout (titles that read as column headings) is an open
question in the backlog, with `docs/research/key-sheet-layout.md` as
its background; he likes how the table adapts to the width. **release
2's crate publishing is rewritten** against the workspace and split in
two: publishable-workspace (5 pts) and crate-publish (3 pts, the
runbook; twenty crates, a token for the first publish, about 45
minutes of his time and two and a half hours of rate-limit waiting).
All `codeless*` names were free on crates.io that day.

**code 2 goto-definition is merged and ticked** (split roles; the
given tests corrected twice by ruling; verified by the orchestrator:
red check 7 of 7, `cargo xtask ci`, four tui property files at 3 000
cases, stress 10 of 10, a walk in `tmux` in vi and less).
`sym.definition` with ranking, `g d` (vi), `D` and `alt-.` (emacs),
`t` (less, in its cursor mode too), the status line's `indexing…`,
and the client reporting the column cursor's offset with `nav.update`
(so a search in the cursor mode now starts at the cursor's
character). What a cache file says is not trusted. **Owed: mutants on
its diff** (87 found, 6 tested when the session ended, one missed:
`Indexing::job_of` replaced by `Some(1)`); the story's "As built"
says so. In the first session of a project `g d` answers "not indexed
yet" and has to be pressed again when `indexing…` is gone.

**2026-10-14** (Andreas away). Merged and ticked, each verified by the
orchestrator (red check, `cargo xtask ci`, mutants on the diff, a walk
in `tmux` with the branch's release build):

* **goto-definition's owed mutants**: 87, 73 caught, 10 unviable, 3
  timeouts, 1 missed (`Indexing::job_of` as `Some(1)`), now caught by
  a unit test in `crates/codeless-core/src/index.rs`.
* **keys 3 key-profile-option** (P52): option `keys.profile`, `--keys
  NAME` (before the subcommand, as `--mouse`), `keys.profile name=`
  sets the option, `config.set` and `config.reload` swap the profile;
  `--profile`'s help and its not-found issue point to `--keys`. The
  viewer was checked in `tmux` (`--keys emacs`, `ctrl-v` pages).
  Mutants: 22, none missed. **keys 3 is ticked again.**
* **code 2 find-references**: `sym.references` (`name`, `complete`,
  `document`), always a `results` document; vi `g r`, emacs `R` and
  `alt-,`, less `T` (also in its contents, directory and results
  contexts, by fall-through). The vi sheet: at 80x24 `T show
  contents` and `w next pane` are below the first screen, at 80x26
  none; the sheet's 48 entries are its budget (P56). Mutants: 13, none
  missed. **For Andreas:** asked from a results document, both
  `sym.definition` and `sym.references` take the working directory's
  project as the root (`default_root` of a results path), not the
  project of the file the list came from; a small story if wanted.
* **Written**: code 2 reask-after-indexing (Fable, 3 pts, split
  roles; no contract change; its design choices are listed in the
  story and below), and markdown 3 cell-width-by-grapheme (2 pts,
  split roles), found when `anything_lays_out_validly` failed on a
  random seed: a table cell of a letter and a spacing mark (`ᤳ𑶓`) is
  padded one column too wide, so a row's end maps beyond its line.
  Older than today's work; it reopens markdown 3. The story's first
  diagnosis (`width_of` sums characters) was wrong: `width_of` is by
  grapheme; the cause is in the table's units.

Later the same day: **markdown 3 cell-width-by-grapheme merged and
ticked, and markdown 3 again** (split roles; red check, `cargo xtask
ci`, the layout property tests at 3 000 cases, mutants 18 with none
missed). The cause was neither guess in the story: a grapheme
cluster's boundaries depend on what precedes it, and a cell was
measured alone though it is drawn after its padding space, which a
leading mark joins (` ᤳ𑶓` is one cluster). A cell is now measured
after a space (`Builder::scratch`). Limit: a key-value table's label
is measured so too, exact only when what precedes it ends in a space.
Also fixed: three PTY tests in `crates/codeless/tests/query.rs` waited
for the word `after` anywhere on screen, and the status line showed a
worktree path with `reask-after-indexing` in it; they now wait for
the shell's own row.

**code 2 reask-after-indexing merged and ticked** (split roles; red
check 2 of 2, `cargo xtask ci`, stress 10 of 10, a walk in `tmux`:
`g d` on `parse` followed the file's own, said not indexed yet, and
about 8 s later, with no key pressed, the list of twelve came up with
`indexed: 12 definitions`; `H` twice went back). One given test was
corrected by ruling: its `sym.index` re-indexed the working
directory's project (73 s), now the fixture's own. Mutants: 36, three
missed in the client's choices (which answer is noted, which job is
waited for, what the message says); they are functions of their own
now with unit tests, 39 mutants, none missed. A limit in the story's
"As built": when the index job ends between the key and the client
noting it, a cancel cannot prevent the re-ask (never seen). One full
`cargo xtask ci` died with SIGSEGV in `codeless-core`'s `sym_index`
binary, not changed by the branch; it passed sixteen runs alone and
the next full run: in the backlog (Internals) with the first sighting.

**nav 4 begun (2026-10-14, Andreas at the desk part of the day).**
Fable adjusted the four stories against the code; Andreas ruled P57
(`doc.links` says `complete`; several matches open a list; partial
paths by suffix; no clamping past the end). Merged and ticked, each
verified (red check, `cargo xtask ci`, stress for path-detection,
mutants): **path-detection** (implicit `implicit-path` links found by
a job, `nav.implicit_links`; 22 mutants missed at first, closed with
tests; the weave's early stop kept, an equivalent mutant accepted)
and **line-suffixes** (`:40`, `:40:5`, `#L40`, `(40,5)`, ` line 40`
into `path:line[:col]`; the orchestrator fixed `a.md:1:2:3`, which
was the path `a.md:1`). **For Andreas:** a verified name outside the
project root is a link too; `doc.links path=` checks on the calling
thread (detection-budget bounds it); nothing in the viewer asks for
implicit links until detection-budget. In work: basename-resolution;
then detection-budget (split roles, stress). Also today: a regex
search entry in the backlog (Andreas); the SIGSEGV hunt is bounded
(one daytime run of all test binaries, never overnight: the machine
is by his bed).

**nav 4 built, 2026-10-14 evening** (all four stories merged and
ticked, each with red check, `cargo xtask ci`, mutants on its diff;
detection-budget also stress and the whole tui suite pinned to one
CPU). **basename-resolution**: a bare `command-api.md` or a partial
`commands/doc.rs` resolves by suffix over the walked project; several
matches open `results:nav.follow:<name>` on follow. **detection-
budget**: the viewer asks for the links of a shown markdown document
and lays it out again when the job is collected, keeping top line,
cursor, history and the focused link; never while the link hints show
(a bug found by cargo-mutants' baseline on a loaded machine: the job
landed during `f` and ended the hints; fixed with a deterministic
test); at most 10 000 candidates per document. Two given tests
corrected by ruling (`view.goto target=link` needs `direction`; one
job per markdown document shown). 31 older tui test helpers now turn
the loop until a command's reply comes. **The milestone waits for
Andreas's demo** (below); its mutants are covered story by story.

**code 2 symbols-in-prose merged and ticked** (red check 2 of 2,
`cargo xtask ci`, mutants: 5 missed, closed with tests or equivalent
code removed; an identifier in backticks that the index or an open
source document defines is an `implicit-symbol` link; following it is
`sym.definition`; at most 10 000 identifiers, as paths). On its
rebase over detection-budget the red commits stopped compiling (the
store's unit tests used the old `Found`); fixed in the red commit,
the tip unchanged. Its viewer part is a story of its own,
symbol-links-after-indexing (2 pts, split roles), not started.
Decisions with defaults, for Andreas (Fable, no contract change):
`doc.links` never starts `sym.index`; following a symbol link gives
`kind: location`; any definition kind counts; one option
`nav.implicit_links` for both kinds; target `sym:<text as written>`,
looked up by the last segment; the split itself.

For Andreas to review (reask-after-indexing, taken by Fable): any
answer given unindexed is asked again, list or follow; a 1001 is not;
any key or mouse gesture drops the re-ask, a resize does not; a
script's move prevents it through the session's location, a script's
scroll does not; a failed job shows its error, a cancelled one
nothing; messages `indexed: N definitions` and the like.

**Next:**

0. **nav 4**: built; the demo with Andreas, then tick the milestone.
   Tried by the orchestrator: a `notes.md` naming
   `` `docs/architecture.md:40` ``, `command-api.md (2, 1)`,
   `README.md` and `missing/none.md`; `codeless run doc.links
   path=notes.md | jq -r '.links[] | select(.kind == "implicit-path")
   | .target'` gives `docs/architecture.md:40`,
   `docs/command-api.md:2:1`, `README.md`; in the viewer the links
   come by themselves, `f` labels them, `tab` `enter` follows.
1. **code 2 built (2026-10-15)**: symbol-links-after-indexing merged
   and ticked (stress 10 of 10 the next morning; red check, `cargo xtask
   ci` and mutants were done on 2026-10-14). code 2's milestone end:
   mutants are covered story by story; the demo from the milestone
   file with Andreas, then tick the milestone.
1b. **markdown 5 (end of 2026-10-16, Andreas away; nothing decided for him).**
   Merged and ticked today: stdin-streaming, live-search-across-reload
   (7 of 10 stories; reload-stage still waits for his OK). Also on
   `main`: the reask hang was a race in the test helpers (they turned
   the loop before reading an event already received), fixed in four
   helpers with red witnesses; the flaky hyperlink property rewrote a
   file a view was watching, fixed in the test. Neither was a product
   bug. Built, not merged, stacked in worktrees under `../codeless-wt/`
   (all rebased on `main` today):
   * `viewport-layout` (half 1): red 7 of 7, suite passes except
     `first_frame` (question 3 below blocks the merge). Mutants: 250,
     198 caught, 11 timeouts, 39 missed; 22 now killed by tests on the
     cursor branch, 3 gone, 14 argued equivalent (in that commit).
     Merge order once question 3 is answered: viewport-layout, then
     viewport-layout-cursor (tests in its `window_tests/mutants.rs`
     cover half 1 too), then ansi-input, rebasing each; all three are
     verified short of the merge (each story's "Verified" section).
     Not run: half 2's last ~30 mutants and ansi-input's last ~130
     (Claude Code stopped both runs for low memory; not restarted).
   * `viewport-layout-cursor` (half 2, on half 1): red 5 of 5 (split
     roles), built by opus, tests untouched, independent review found
     nothing serious; dead `reconcile`/`widen` removed. Rulings in the
     story ("Ruled"): two criteria contradicted the contract (link goto
     beyond the view; drag-scroll); the contract won. Limit recorded: a
     column motion with a large count can exceed a frame.
   * `ansi-input` (on half 1): red 6 of 6 + 1 (review), built by opus;
     the Fable architect review found it safe, with a quadratic parse
     of long lines and CAN/SUB in strings (being fixed). **Three tests
     fail and wait for Andreas** (story, "Waiting for Andreas"): two
     wrong given tests and the hostile viewer test, which now shows
     `Clear screen:  after` since the hostile fixture holds an SGR line.
     The auto-mode classifier stopped the orchestrator editing those
     sanitising tests, so they are his.
   **Open for Andreas (Saturday 2026-10-17):**
   1. search 2's nine questions (plan/search/milestone-2-project-search.md,
      "Adjusted"), each with a recommended default;
   2. reload-stage: the `stage` field on `doc.reload`/`doc.reloaded`
      (exact text in reload-stage.md);
   3. `doc.outline` of a `text` document: no headings, no parse
      (recommended), as a small story before viewport-layout merges;
   4. ansi-input's three tests and the hostile display (architect:
      keep the skipping, change the viewer test, add a no-SGR hostile
      fixture for the `^[` path); also span `bg`/`dim` not drawn (a
      follow-up), and a possible follow-up to show skipped sequences.
   5. the rulings in viewport-layout-cursor and ansi-input ("Ruled").
   Also for review: `doc.blocks path=` answers from the open document;
   the `deny.toml` skip for windows-sys 0.60; error name
   `doc.not_a_file`; `max_hscroll` measured with the layout's width.
   **Machine:** the disk filled once (build dirs ~40 GB per worktree,
   cargo-mutants ~25 GB per job with debug info; use
   `CARGO_PROFILE_DEV_DEBUG=0`). inotify watches were exhausted again
   (524 229 of 524 288) by two codegraph servers of
   `ivr-validation-tool-3`; reload tests time out then, which is what
   failed stress today, not the code.
1a. **Asked by Andreas (2026-10-14):** is there a story for
   documenting how to send commands to codeless? Yes: release 3
   scripting-guide (3 pts, not started; four example scripts exist
   under `examples/scripts/` since core 2). It stays where it is
   (Andreas, 2026-10-14: he only wanted to know it exists).
2b. **release 2 publishable-workspace**, when Andreas says go.
3. **Demos by Andreas**: the real-chain check of the clipboard (`y`
   over et into the zellij started on the desktop, paste on the
   laptop; and at the desk), blank rows in a selection; tui 11 (`v`,
   `w`, `v`, `e e e`, `y`; `V j j`; `f` and a character; `/` in the
   mode), then tui 11 and phase 3 are done; code 1's milestone to
   tick with him; new since 2026-10-13: `codeless --keys emacs FILE`,
   `g r` (vi) on a name in the cursor mode, `g d` in a project not
   yet indexed (the list comes by itself).
4. **Publishing** (above), when Andreas has the time.
5. Backlog added: resume where I was (after an accidental `q`, or the
   next day).
6. A review by Andreas of the decisions taken alone on 2026-10-10 is
   still open (P43, P44, the "As built" bullets of term 3 and tui 5).
   `main` is ahead of `origin/main`; Andreas pushes.

Working notes from 2026-10-12: never run two cargo commands in one
worktree at once, and that includes `cargo xtask red`, which shares
the worktree's `target` (an implementer saw stub-built test binaries
run under its own cargo); two `cargo xtask stress` runs at once pin to
the same CPU and take three times as long. A Sonnet agent that ends
with background work of its own may report again and again: stop it
(`TaskStop`) once its work is committed. A branch started on another
unmerged branch (contents-pane on source-outline) saved an hour;
rebase it with `git rebase --onto`.

Standing items:

1. GitLab project `andreas.kalin/codeless` (public); Andreas pushes
   (his key needs its passphrase; the agent cannot push). The
   2026-10-06 commits are not pushed yet; the next pipeline checks the
   CI disk fix.
2. crates.io, at release 2 (D4): login is GitHub-only (the private
   account, never `andreaskalin-rs`); publish the whole workspace from
   GitLab CI with trusted publishing.
3. Milestone end includes `cargo mutants` on the milestone's changed
   code (P40); cargo-mutants 27.1.0 is installed. Run it with `-j 2`
   and `--in-diff` (disk); 257 mutants took 16 minutes.

## The planning session, 2026-09-27

The report of the session that wrote the plan, as it was handed over.

Report from the planning session, and handoff to the next session.
Written by Claude; Andreas was mostly away from the keyboard.

### What was asked

From `prompt.md`: a detailed plan for codeless, usable for
implementation and as a feasibility study. Additions during the
session:

* Scripting through **external languages** (bash, for example), not an
  embedded one. Tests therefore go through the command interface.
* **Read-only** to start. Editing later through external programs, and
  possibly plugins.
* **Markdown first.**
* **Inside-out** test-driven development.
* Not limited to Linux. Modern terminals and old ones.
* The everyday stack is **kitty → Eternal Terminal → zellij → bash**.
  zellij causes recurring trouble; the emacs undo key is one case.
* Use subagents freely, and cheaper models where they suffice.

### What was done

#### Research

Five reports, read from primary sources, in `docs/research/`:

| File | Subject |
|---|---|
| `markless.md` | markless's source, licence, architecture, limitations; alternatives |
| `terminal-compatibility.md` | The terminal stack, the everyday chain layer by layer, old terminals, other platforms |
| `external-scripting.md` | How other tools are scripted from outside; a recommended design |
| `code-intelligence.md` | Highlighting, tree-sitter, tags, codegraph, language servers, search, blame, licences |
| `web-and-navigator-ux.md` | Web client options; file managers, link hints, key maps, completion, wide tables |

#### Contracts

| File | Subject |
|---|---|
| `CLAUDE.md` | Definition of Done; hard architectural rules |
| `docs/architecture.md` | Process model, crates, document model, terminal tiers, stack |
| `docs/command-api.md` | Protocol, discovery, command line, events, jobs, extension, catalogue |
| `docs/command-signatures.md` | Every command's parameters; conventions; decisions |
| `docs/execution-guide.md` | Roles, the inside-out loop, test levels, escalation |

#### Assessment

| File | Subject |
|---|---|
| `docs/feasibility.md` | Verdict, what the research changed, risks, what is unverified, size |
| `docs/decisions.md` | Nine decisions for Andreas, with defaults; four actions; decisions taken |

#### Plan

`plan/README.md`, `plan/backlog.md`, and twelve tracks, all broken out
to story files: **228 stories, 865 points, six phases.**

| Phase | Name | Stories | Points |
|---|---|---|---|
| 1 | First light | 43 | 157 |
| 2 | Navigator | 39 | 142 |
| 3 | Daily driver: version 0.1, replaces markless | 46 | 161 |
| 4 | Pager and project | 56 | 206 |
| 5 | Code and agents | 25 | 107 |
| 6 | Servers and web | 19 | 92 |

Each story has a three-line user story, refinement, acceptance
criteria, and execution notes naming the crates, the commands, the
dependencies and a model. Recommended models: 15 stories for Haiku, 184
for Sonnet, 29 for Opus.

### Verdict

**Feasible; the markdown half is low-risk.** Every hard part has a
maintained, permissively licensed library. The risk is scope, not
technology. Details in `docs/feasibility.md`.

### Key decisions taken (revisit if you disagree)

The full list with reasons is in `docs/decisions.md`.

1. **Build fresh, not a fork of markless.** Its line model has no
   mapping back to the source and no link columns, which blocks most of
   what is wanted. Upstream has been silent since 2026-05-17.
2. **One command API for everything**: keys, prompt, scripts, tests,
   later clients. JSON-RPC, one object per line, over a Unix socket.
   `codeless ctl` for a running session, `codeless run` for a single
   command with no server.
3. **The core holds a semantic model; each client lays out.** This is
   what makes a web client cheap later, and what makes precise links,
   selection and table reflow possible now.
4. **Directories and result lists are documents**, so history, marks,
   search and selection work in them.
5. **Default keys survive a multiplexer.** Every command in a shipped
   profile is reachable with unmodified keys; a lint enforces it.
6. **No kitty keyboard protocol and no images in the first release.**
7. **Code intelligence in tiers**, never waiting for a language server,
   never downloading one.
8. **A crate of its own for platform differences**
   (`codeless-platform`), so that `codeless ctl` does not pull in the
   terminal stack.

### What needs Andreas

#### Decisions, in `docs/decisions.md`

**D1 is decided: MIT** (Andreas, 2026-09-27).

**D3 is decided: GitLab, public from the start** (Andreas,
2026-09-27). How macOS is tested is open until term 5; there is no Mac
for a runner of our own. The other seven have defaults and come up
later.

#### Actions

| Action | Why |
|---|---|
| Reserve the crate name `codeless` on crates.io | It was free on 2026-09-27 |
| ~~Upgrade zellij to 0.45.1~~ | Done (2026-10-04). Ctrl-_ still fails inside zellij, in a local session too; not caused by et. Outside codeless; the profiles never rely on it |
| Leave `copy_command` unset in the remote zellij configuration | Otherwise copying never reaches the local clipboard |

#### Milestones that wait on Andreas (⚠️)

| Milestone | For |
|---|---|
| core 0 | Creating the GitLab project |
| term 1, term 3, keys 2, tui 1, tui 5 | Acceptance checklists on the real terminal chain |
| term 5 | Hosted CI with macOS and Windows runners |
| code 2 | Grammar set and binary size budget |
| ext 3 | kitty remote control enabled; how Claude Code treats pasted input |
| web 2 | The web shell's runtime API |
| release 2 | Accounts: crates.io, AUR, Homebrew |

### One thing that went wrong

A research agent put Andreas's email address in the User-Agent header
of one batch of requests to the crates.io API. It should not have been
sent to a third party. The agent switched to a generic string for later
requests. The requests already made cannot be recalled.

### State of the repository

Updated 2026-09-29, end of the phase-1 implementation session.

* **Phase 1 is done** (2026-10-03). Andreas ran
  `plan/phase-1-demo.md` on the real chain; every check passed, and
  term 1 and tui 1 are ticked. One bug it found is fixed: blank lines
  between blocks reported the line number of the block below them.
* What exists: `codeless FILE` (the viewer: markless-like layout,
  current line, status line, vi/emacs/less placeholder keys, Ctrl-Z,
  resize), `codeless render FILE` (plain text; also `codeless FILE |
  cat`), `codeless run CMD` (any command, JSON; `--batch`),
  `codeless caps`. Commands: `rpc.*`, `doc.parse|blocks|text|links|
  outline`, `keys.*` incl. `keys.feed`, `term.caps|suspend`,
  `view.render|info|scroll|goto|cursor|redraw`, `session.close`.
* Git: branch `main`, identity `andreas.kalin@gmail.com`. **No remote
  yet** (GitLab project pending); `.gitlab-ci.yml` has never run.
* `cargo xtask ci` passes on glibc and on musl.
* `deny.toml` duplicate exceptions, all approved by Andreas: bitflags 1
  and syn 2 (portable-pty, ratatui), hashbrown 0.16 (ratatui),
  thiserror 1 (filedescriptor). `Unicode-DFS-2016` allowed (comrak).

#### Decisions taken during implementation (all recorded in docs or plan)

* Error kinds `namespace.snake_case`; unknown parameters rejected;
  JSON output escapes C1/bidi; offsets count bytes of decoded text.
* Spans nest (`children`); tables carry `widths`, footnotes a `label`,
  documents `front_matter`.
* Core may not depend on the terminal crate: client-side commands
  (`term.*`, `view.*`) are registered by the client through
  `Session::with_extensions`; view state lives in the client.
* ratatui is used for buffers and diffing only; `codeless-term` writes
  every escape byte (frame API, synchronised output, degradation).
* Themes are foreground-only; `reverse` is an attribute (status line).
* Keys: Ctrl-Z suspends (bound in the profiles, not base); the keys
  milestone-2 lint will count the command prompt as the unmodified
  path. Ctrl-L redraws. Profiles are a placeholder in core until keys
  milestone 2 ships them as data.
* Plan changes: several criteria that needed later work moved (ctl
  checks to core 2, view.render equality to tui 1, `g g` scrolling to
  motions); resize-and-redraw ran inside tui 1.

#### Known wrinkles

* Tables render one cell per line until markdown milestone 3.
* No highlighting in code blocks until markdown milestone 4.
* After a typed count, `q` does not quit until `esc`.
* `xtask/src/licences.rs` has a hand-written JSON parser; replace with
  `serde_json`.
* Some agents skipped TDD's red step on parts of their stories; the
  tests exist and pass.
* Suspend tests use `/bin/sh -i` (verified with dash, not bash).

### How the plan was made, and what that means for trusting it

* The contracts, the phases, the tracks and the list of stories with
  their points were designed in the main session.
* The story files were written by Sonnet agents, one or two per track,
  from outlines, the contracts and the research. Each agent reported
  what it found wrong in its outline; those reports led to about twenty
  corrections, among them the platform crate, link providers, and the
  signature contract.
* The authors worked in parallel and guessed parameter names
  differently. An audit of eight tracks found ten conflicts. They were
  decided in `docs/command-signatures.md`, and the stories were
  corrected against it.
* The three key binding tables (vi, emacs, less) were then read by
  hand. Several bindings would not have worked and were corrected: the
  history view and help bound to commands that only return data, yank
  bound to the clipboard command with no text, percent and line jumps
  with no way to receive the typed number. This is a sign of what a
  by-hand reading finds that the audit did not.
* A script checks the tree: every link resolves, every total is the sum
  of its parts, every story has its sections and a model, phase totals
  match `plan/README.md`. It passes.
* **What was not checked**: that every acceptance criterion is
  achievable as written. Of 228 stories, about a dozen were read in
  full in the main session. The rest were checked for form by the
  script and for command names by the audit, not for sense. Stories far from phase 1 will be stale by the
  time they are reached; the execution guide says to skim them first.

