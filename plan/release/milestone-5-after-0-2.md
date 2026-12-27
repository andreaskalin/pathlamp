# Milestone 5 — After 0.2.0

Goal: the bugs and small findings that were open when 0.2.0 was
published are mended before 0.3.

Phase: 5
Depends on: release/milestone-2.

Demo: none of its own; each story that Andreas should see gets a
section in a demo file.

Moved from milestone 2 on 2026-12-26, when 0.2 was closed. **New
findings go here**, not to a closed milestone; what is open when 0.3 is
published moves on in the same way.

## Stories

* [x] [A red check builds the test programs it runs, and no others](milestone-5-after-0-2/red-builds-what-it-runs.md) — 2 pts (2026-12-27, the orchestrators; early: it saves some 50 GB for each check; split roles)
* [ ] [A record taller than the screen can be scrolled](milestone-5-after-0-2/record-view-scroll.md) — 3 pts (found 2026-12-12 by record-selection's plan; after it)
* [ ] [The hostile tags test holds on a slow CI runner](milestone-5-after-0-2/tags-hostile-on-runners.md) — 2 pts (found 2026-12-21, linux-no-tree-sitter job); merged 2026-12-22, ticked after five CI runs
* [ ] [The long line budgets hold on a slow CI runner](milestone-5-after-0-2/long-line-budgets-on-runners.md) — 3 pts (found 2026-12-19, linux-musl job); merged 2026-12-19, ticked after five CI runs
* [ ] [A cursor on the first letter of a heading stays there over a reload](milestone-5-after-0-2/heading-letter-over-reload.md) — 1 pts (found 2026-12-24 by reload-character-above-top; older; split roles)
* [ ] [A reload of a very long line that changed does not hold the viewer](milestone-5-after-0-2/long-line-reload-cost.md) — 5 pts (found 2026-12-24 by the second review of typed-place-after-resize; partly older; split roles)
* [ ] [Escape after several reloads gives the place the view would have](milestone-5-after-0-2/prompt-over-several-reloads.md) — 2 pts (found 2026-12-24 by the second review of typed-place-after-resize; split roles)
* [ ] [Back goes to the row left also when the file changed above it](milestone-5-after-0-2/back-to-the-row-in-a-changed-file.md) — 3 pts (found 2026-12-24 by the review of resize-keeps-match; partly older; split roles)
* [ ] [A lower screen scrolls instead of moving the cursor](milestone-5-after-0-2/lower-screen-keeps-cursor.md) — 2 pts (found 2026-12-24 by resize-keeps-match; as vim; split roles)
* [ ] [The test with a pipe on standard input does not race on macOS](milestone-5-after-0-2/stdin-pipe-test-macos.md) — 1 pts (found 2026-12-24 by CI on macOS; no behaviour)
* [ ] [The view and the session are on one line when the line left is blank now](milestone-5-after-0-2/blank-last-line-after-reload.md) — 2 pts (found 2026-12-24 by panes-keep-match; older; split roles)
* [ ] [A test program that dies says how, and the one on macOS is explained](milestone-5-after-0-2/test-program-died-on-macos.md) — 3 pts (found 2026-12-24 by CI on macOS; split roles); first criterion done 2026-12-26
* [ ] [A request that searches does not hold the viewer](milestone-5-after-0-2/requests-never-hold-the-viewer.md) — 5 pts (split from search-does-not-freeze, 2026-12-24; after 0.2.0; after keys-never-wait-for-a-search; split roles)
* [ ] [`search.matches` has a limit and says so](milestone-5-after-0-2/search-matches-limit.md) — 2 pts (split from search-does-not-freeze, 2026-12-24; after 0.2.0; split roles)
* [x] [An empty line in a list of results can be opened](milestone-5-after-0-2/empty-entry-opens.md) — 2 pts (found 2026-12-25 by the review of search-finds-empty-lines; older; split roles)
* [x] [The format check does not grow out of a Windows command line](milestone-5-after-0-2/fmt-in-parts.md) — 1 pts (found 2026-12-24; split roles)
* [ ] [Ptyxis, GNOME Terminal and other VTE terminals show what they can](milestone-5-after-0-2/vte-terminals.md) — 2 pts (Andreas, 2026-12-24; split roles)
* [x] [A copy that a VTE terminal drops is not called a copy](milestone-5-after-0-2/copy-refused-in-vte.md) — 2 pts (found 2026-12-24 by vte-terminals; older; after vte-terminals; split roles)
* [ ] [The daily CI run is skipped when nothing has changed](milestone-5-after-0-2/daily-ci-only-after-a-change.md) — 2 pts (Andreas, 2026-12-25, P114; no behaviour); merged 2026-12-26, ticked after two scheduled runs
* [x] [The test of a long ANSI line's cost holds on a busy machine](milestone-5-after-0-2/ansi-ratio-on-runners.md) — 1 pts (found 2026-12-25 in CI; no behaviour)
* [x] [Tests with a time limit measure more than once](milestone-5-after-0-2/ceilings-on-a-busy-machine.md) — 1 pts (found 2026-12-26 in a full run at a load of 107; no behaviour)
* [x] [A link to a named pipe or a device does not hold pathlamp](milestone-5-after-0-2/links-to-a-pipe.md) — 2 pts (found 2026-12-25; split roles)
* [x] [A project's own settings files cannot stop pathlamp](milestone-5-after-0-2/project-files-looked-at-first.md) — 5 pts (found 2026-12-27 by the review of process-substitution-opens; older, 0.2.0 has it; security: first; split roles)
* [x] [Asking git about a file runs nothing of the project's](milestone-5-after-0-2/git-runs-nothing-of-a-project.md) — 3 pts (found 2026-12-27 by the review of the story above; older, 0.2.0 has it; security: first of all; split roles)
* [x] [An `.editorconfig` is matched in a time that its size bounds](milestone-5-after-0-2/editorconfig-in-bounded-time.md) — 3 pts (found 2026-12-27 by the same review; older, 0.2.0 has it; security; split roles)
* [x] [`pathlamp <(command)` shows what the command prints](milestone-5-after-0-2/process-substitution-opens.md) — 5 pts (found 2026-12-26 by links-to-a-pipe; older; split roles)
* [x] [A `tags` file and the ignore files cost what they are worth](milestone-5-after-0-2/tags-and-ignores-in-bounds.md) — 5 pts (found 2026-12-27 by the review of the two before it; mostly older, 0.2.0 has it; security; after editorconfig-in-bounded-time; split roles)
* [x] [A number range with very long numbers costs little](milestone-5-after-0-2/editorconfig-long-numbers.md) — 1 pts (found 2026-12-27 by the same review; security, small; split roles)
* [ ] [A document that another program holds a lease on does not hold the viewer](milestone-5-after-0-2/leased-document-in-time.md) — 2 pts (found 2026-12-27 by the same review; older; split roles)
* [ ] [A line that is not UTF-8 does not end an ignore file](milestone-5-after-0-2/ignore-line-not-utf8.md) — 1 pts (found 2026-12-27 by the same review; older; split roles)
* [ ] [A directory list that honours ignore files does not hold the viewer](milestone-5-after-0-2/list-rules-beside-the-loop.md) — 2 pts (found 2026-12-27 by tags-and-ignores-in-bounds; older; split roles)
* [ ] [An ignore file means to pathlamp what it means to git](milestone-5-after-0-2/ignore-rules-as-git-reads-them.md) — 3 pts (found 2026-12-27 by the second review of tags-and-ignores-in-bounds; older; after it; split roles)
* [ ] [The check `opened-files` sees the rest of the ways to open a file](milestone-5-after-0-2/opened-files-more-forms.md) — 2 pts (found 2026-12-27 by the same review; after tags-and-ignores-in-bounds; split roles)
* [ ] [A batch of `pathlamp run` can wait for a job](milestone-5-after-0-2/batch-waits-for-a-job.md) — 1 pts (found 2026-12-27 by the tests of tags-and-ignores-in-bounds; older; split roles)
* [ ] [A code span over lines that end in CRLF maps back right](milestone-5-after-0-2/code-span-places-crlf.md) — 2 pts (found 2026-12-24 by narrow-quoted-code-cell; older; split roles)
* [ ] [A row scrolled past column 65,535 shows its text](milestone-5-after-0-2/blank-past-column-65535.md) — 2 pts (found 2026-12-24 by marks-of-a-chopped-long-line; older; split roles)
* [x] [The code of an unclosed fence in a list is shown](milestone-5-after-0-2/blocks-end-with-their-line.md) — 3 pts (found 2026-12-26 by the review of the inline places; older; hides text; split roles)
* [x] [The markdown parser is comrak 1](milestone-5-after-0-2/comrak-1.md) — 8 pts (found 2026-12-26 by table-of-missing-cells; security; before it; one agent)
* [x] [The Rust version that pathlamp says it needs is enough](milestone-5-after-0-2/rust-version-is-true.md) — 2 pts (found 2026-12-26 by comrak-1; 0.2.0 has it; split roles)
* [x] [A small file with a wide table does not take gigabytes](milestone-5-after-0-2/table-of-missing-cells.md) — 3 pts (found 2026-12-26 by the review of the inline places; older; security; split roles)
* [x] [A small CSV file with one wide record does not take gigabytes](milestone-5-after-0-2/csv-missing-fields.md) — 2 pts (found 2026-12-26 by table-of-missing-cells; older; security; split roles)
* [x] [The padding of a table with one very wide cell costs little](milestone-5-after-0-2/table-padding-cost.md) — 5 pts (found 2026-12-26 by table-of-missing-cells; older; security; split roles)
* [x] [The further rows of a wrapped table row are the lines they show](milestone-5-after-0-2/further-rows-of-a-record.md) — 5 pts (found 2026-12-26 by the review of csv-breaks-and-quotes; older; split roles)
* [ ] [A change mark in a long record is on the row that changed](milestone-5-after-0-2/record-leftovers.md) — 1 pts (found 2026-12-27 by further-rows-of-a-record; older; split roles)
* [ ] [A row copied by `V` ends with both quotes of its last pair](milestone-5-after-0-2/copy-ends-with-the-whole-pair.md) — 1 pts (found 2026-12-26 by further-rows-of-a-record; split roles)
* [x] [A table is measured without being laid out](milestone-5-after-0-2/table-measured-without-layout.md) — 5 pts (large-tables-open, 1 of 5; after csv-breaks-and-quotes; split roles)
* [x] [The rows of a table are laid out some at a time, and `render` writes them so](milestone-5-after-0-2/table-rows-as-pieces.md) — 5 pts (large-tables-open, 2 of 5; split roles)
* [x] [A CSV file of some megabytes opens at once](milestone-5-after-0-2/large-tables-open.md) — 5 pts (3 of 5, the viewer; found 2026-12-26 after csv-missing-fields; older; holds the main loop; split roles)
* [x] [A table of some hundred columns is drawn within a frame](milestone-5-after-0-2/plain-cell-costs-little.md) — 3 pts (large-tables-open, 4 of 5; split roles)
* [ ] [A wide cell beside very many columns costs in proportion to the file](milestone-5-after-0-2/wide-cell-beside-many-columns.md) — 3 pts (large-tables-open, 5 of 5; from the review of table-padding-cost; split roles)
* [ ] [A hit far to the right is brought into view](milestone-5-after-0-2/search-shows-a-far-hit.md) — 3 pts (found 2026-12-27 by the tests of plain-cell-costs-little; older; as less and vim; split roles)
* [ ] [The lines a window keeps are moved, not copied](milestone-5-after-0-2/kept-lines-are-moved.md) — 2 pts (found 2026-12-27 by plain-cell-costs-little; split roles)
* [ ] [A large file is parsed beside the main loop](milestone-5-after-0-2/large-file-parsed-beside-the-loop.md) — 5 pts (found 2026-12-26 by the study of large-tables-open; older; a contract to settle; split roles)
* [ ] [The view does not copy the document it shows](milestone-5-after-0-2/document-shared-with-the-view.md) — 3 pts (found 2026-12-27 by large-tables-open; older; split roles)
* [x] [`xtask red` runs the tests that the commit changed](milestone-5-after-0-2/red-runs-the-commits-own-tests.md) — 2 pts (found 2026-12-26: 4 to 17 minutes a commit; split roles)
* [x] [A new helper file does not make `xtask red` run the whole package](milestone-5-after-0-2/red-and-a-new-helper-file.md) — 1 pts (found 2026-12-26 by the story above; split roles)
* [ ] [Our own checks leave nothing in the reader's state](milestone-5-after-0-2/scripts-keep-to-themselves.md) — 1 pts (found 2026-12-27; split roles)
* [x] [A test never writes in the reader's own panes](milestone-5-after-0-2/tests-reach-no-real-pane.md) — 2 pts (found 2026-12-27; before other new stories; split roles)
* [x] [Text after an empty task and a definition has its own places](milestone-5-after-0-2/empty-task-then-definition.md) — 1 pts (found 2026-12-26 by the review of the inline places; rare; split roles)
* [x] [`&` asks for the pattern to filter on](milestone-5-after-0-2/filter-key-asks.md) — 2 pts (found 2026-12-26 by empty-entry-opens; older; split roles)
* [x] [`prompt.open` describes the words it takes](milestone-5-after-0-2/prompt-open-says-its-words.md) — 1 pts (found 2026-12-26 by filter-key-asks; older; split roles)
* [x] [The less profile has keys for links and results](milestone-5-after-0-2/less-follows-links.md) — 3 pts (found 2026-12-26 by filter-key-asks; P121; split roles)
* [x] [A list of results can be shown without wrapping](milestone-5-after-0-2/wrap-off-in-results.md) — 2 pts (found 2026-12-26 by empty-entry-opens; older; split roles)
* [ ] [Going to the end of a long list of results does not hold the viewer](milestone-5-after-0-2/long-list-measured.md) — 3 pts (found 2026-12-26 by wrap-off-in-results; older; split roles)
* [ ] [A hint of two letters is shown whole](milestone-5-after-0-2/two-letter-hint-cut.md) — 1 pts (found 2026-12-26 by wrap-off-in-results; older; split roles)
* [ ] [A click in a long line leaves the view where it is](milestone-5-after-0-2/click-keeps-the-view.md) — 3 pts (found 2026-12-26 by the review of table-padding-cost; older; split roles)
* [ ] [A match in a link's address in a tall table row shows the link](milestone-5-after-0-2/undrawn-match-in-a-tall-row.md) — 2 pts (found 2026-12-26 by the second review of table-padding-cost; older; split roles)
* [x] [Places are right in a CSV field with line breaks and quotes](milestone-5-after-0-2/csv-breaks-and-quotes.md) — 3 pts (found 2026-12-26 by the same review; older; split roles)
* [ ] [A name in an empty list is looked up in the list's project](milestone-5-after-0-2/empty-list-asks-its-project.md) — 2 pts (found 2026-12-26 by the second review of callers-list-fills-itself; older; split roles)
* [ ] [The history pane shows the line the reader is on](milestone-5-after-0-2/history-pane-current-line.md) — 1 pts (found 2026-12-26 by the same review; older; split roles)
* [ ] [A command that opens another prompt is in the history of `:`](milestone-5-after-0-2/command-line-history-kept.md) — 1 pts (found 2026-12-26 by send-picks-the-pane; older; split roles)
* [ ] [A send to tmux that is stopped leaves no text in a tmux buffer](milestone-5-after-0-2/tmux-buffer-left-behind.md) — 1 pts (found 2026-12-26 by the same review; older; split roles)
* [ ] [`tab` selects a link that the reader sees](milestone-5-after-0-2/tab-selects-what-is-seen.md) — 2 pts (found 2026-12-26 by the review of less-follows-links; older; split roles)
* [ ] [Escape gives back the place also in the record view and after a resize](milestone-5-after-0-2/prompt-over-a-record.md) — 2 pts (found 2026-12-26 by the review of prompt-keeps-the-selection; low priority; split roles)
* [ ] [The vi profile has a key for the lines that match](milestone-5-after-0-2/filter-key-in-vi.md) — 1 pts (Andreas, 2026-12-26, P121; low priority; split roles)
* [x] [A list made while the index is built fills itself in](milestone-5-after-0-2/callers-list-fills-itself.md) — 3 pts (found 2026-12-26 by code 3's demo; split roles)
* [x] [Pairing and sending say what happened](milestone-5-after-0-2/send-says-what-happened.md) — 2 pts (found 2026-12-26 by ext 3's demo; 0.2.0 has it; split roles)
* [x] [The send key asks which pane, and remembers it](milestone-5-after-0-2/send-picks-the-pane.md) — 5 pts (Andreas, 2026-12-26, ext 3's demo, P119; after send-says-what-happened; split roles)
* [x] [A selection made with the keyboard is there in the `:` prompt](milestone-5-after-0-2/prompt-keeps-the-selection.md) — 3 pts (found 2026-12-26 by the review of send-picks-the-pane; older; before send-key; split roles)
* [x] [One key sends the selection to the agent](milestone-5-after-0-2/send-key.md) — 3 pts (split from the story above, 2026-12-26; P119; split roles)
* [ ] [A continue without a stop leaves the shell's screen as it was](milestone-5-after-0-2/continued-without-a-stop.md) — 3 pts (found 2026-12-26 by the tests of picture-output; older; split roles); merged 2026-12-27, ticked after a look in zellij
* [x] [A panic while a frame is drawn gives the terminal back](milestone-5-after-0-2/panic-in-a-frame.md) — 2 pts (found 2026-12-26 by the review of picture-output; older; split roles)
* [ ] [`=` `=` gives back the screen also after a reload, and for JSON](milestone-5-after-0-2/switch-keeps-the-screen.md) — 2 pts (found 2026-12-26 by the reviews of markdown-as-written; low priority; split roles)
* [ ] [A page down in a large markdown file takes no longer than a frame](milestone-5-after-0-2/page-down-in-a-large-markdown.md) — 3 pts (found 2026-12-26 by the same review; older; split roles)
* [ ] [Code after backticks that are never closed is still code](milestone-5-after-0-2/code-spans-after-an-open-one.md) — 3 pts (found 2026-12-27 by the tests of formulas-in-the-model; older; 0.2.0 has it; split roles)
* [ ] [A pipe in a project does not make git wait for ever](milestone-5-after-0-2/git-waits-on-a-pipe.md) — 3 pts (found 2026-12-27 by git-runs-nothing-of-a-project; older; after it; security; split roles)
* [ ] [A program that git leaves behind does not hold the job](milestone-5-after-0-2/git-child-keeps-the-output.md) — 1 pts (found 2026-12-27 by the tests of git-waits-on-a-pipe; older; split roles)
* [ ] [The viewer says why a git command gave nothing](milestone-5-after-0-2/failed-git-job-says-so.md) — 2 pts (found 2026-12-27 by the review of git-waits-on-a-pipe; older; split roles)
* [ ] [The advice for a dropped copy is right on a Mac over ssh](milestone-5-after-0-2/copy-advice-over-ssh.md) — 1 pts (CI of 12-27: three tests red on a Mac, and wrong advice there)
* [ ] [The whole suite fits on the disk of a hosted runner](milestone-5-after-0-2/suite-fits-the-runners-disk.md) — 1 pts (CI of 12-27: the Linux jobs ran out of disk; waits for pushing)
* [ ] [Git is asked in the directory itself, also when its name is not UTF-8](milestone-5-after-0-2/git-in-a-name-not-utf8.md) — 1 pts (found 2026-12-27 by the same work; older; split roles)
* [ ] [The diff of a renamed file shows that file only](milestone-5-after-0-2/diff-of-a-renamed-file-only.md) — 2 pts (found 2026-12-27 by the same work; older; split roles)
* [x] [No markdown text can end pathlamp](milestone-5-after-0-2/parser-panic-ends-nothing.md) — 3 pts (found 2026-12-27 by the random texts of formulas-in-the-model; security; split roles)
* [x] [A line of very many quote and list marks costs little and loses nothing](milestone-5-after-0-2/deep-line-costs-little.md) — 3 pts (found 2026-12-27 beside the patch 0.2.1; older; security; split roles)
* [ ] [An interrupt from outside gives the terminal back](milestone-5-after-0-2/interrupt-gives-the-terminal-back.md) — 1 pts (found 2026-12-27 by the review of pictures-in-the-viewer; older; split roles)
* [x] [Tags that name one place in many ways are looked at once](milestone-5-after-0-2/tags-that-name-one-place.md) — 1 pts (found 2026-12-27 by the second look at tags-and-ignores-in-bounds; older; security, small; split roles)
* [ ] [Many names on one long line are looked for once](milestone-5-after-0-2/prefix-tags-on-one-line.md) — 1 pts (found 2026-12-27 by the tests of tags-that-name-one-place; older; security, small; split roles)
* [ ] [Code behind a byte order mark keeps its indent](milestone-5-after-0-2/code-behind-a-byte-order-mark.md) — 1 pts (found 2026-12-27 by the review of the markdown mends of 0.2.1; older; split roles)
* [ ] [Code with long lines has its colours soon and holds no key](milestone-5-after-0-2/code-with-long-lines-coloured.md) — 2 pts (found 2026-12-27 by tex-colours; older; split roles)
* [ ] [Rows behind many bars and indents cost little](milestone-5-after-0-2/rows-share-their-prefixes.md) — 3 pts (found 2026-12-27 by the review of deep-line-costs-little; older; split roles)

Total: 242 pts (239 before rows-share-their-prefixes; 238 before suite-fits-the-runners-disk; 237 before copy-advice-over-ssh; 235 before failed-git-job-says-so; 233 before code-with-long-lines-coloured; 232 before git-child-keeps-the-output; 230 before kept-lines-are-moved; 228 before red-builds-what-it-runs; 227 before prefix-tags-on-one-line; 224 before search-shows-a-far-hit; 223 before code-behind-a-byte-order-mark; 222 before tags-that-name-one-place; 205 before tags-and-ignores-in-bounds and the seven found with it; 203 before tests-reach-no-real-pane; 202 before interrupt-gives-the-terminal-back; 199 before deep-line-costs-little; 196 before parser-panic-ends-nothing; 190 before the three found by git-runs-nothing-of-a-project; 189 before scripts-keep-to-themselves; 186 before editorconfig-in-bounded-time; 183 before git-runs-nothing-of-a-project; 180 before document-shared-with-the-view; 177 before code-spans-after-an-open-one; 172 before project-files-looked-at-first; 173 before half of record-leftovers was done; 171 before record-leftovers; 169 before process-substitution-opens grew; 168 before red-and-a-new-helper-file; 163 before the two found by the reviews of markdown-as-written; 162 before copy-ends-with-the-whole-pair; 157 before further-rows-of-a-record; 154 before process-substitution-opens; 153 before continued-without-a-stop grew; 151 before red-runs-the-commits-own-tests; 133 before large-tables-open was split; 132 before ceilings-on-a-busy-machine; 130 before prompt-over-a-record; 128 before panic-in-a-frame; 126 before continued-without-a-stop; 124 before tab-selects-what-is-seen; 120 before the two found by send-picks-the-pane's review; 119 before command-line-history-kept; 116 before the two found by callers-list-fills-itself's second review; 111 before the two found by table-padding-cost's second review; 110 before filter-key-in-vi; 107 before click-keeps-the-view; 99 before large-tables-open; 96 before the split of send-picks-the-pane; 86 before the three of the demos; 84 before csv-missing-fields; 80 before the two found by wrap-off-in-results; 75 before table-padding-cost; 73 before rust-version-is-true; 72 before prompt-open-says-its-words; 69 before less-follows-links; 68 before the new prompt of filter-key-asks; 60 before comrak-1; 57 before the two found by empty-entry-opens; 50 before the review of 2026-12-26)
