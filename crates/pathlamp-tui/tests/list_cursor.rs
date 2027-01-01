//! In a list, a step of the cursor is an entry (P105): `j` and `k`
//! (`view.scroll unit=line`) in a results document and in a directory
//! whose entries wrap.
//!
//! The lists here are a results document of `search.filter_lines` (one
//! entry to a line of the filtered file) and a directory of files. The
//! text of entry `n` (from 1) is words `NNwKKK`, so that every row on
//! the screen says which entry it is of, and an entry shows whole when
//! all its words are on the screen. At width 20 three words go on a row.

mod mouse_common;

use std::collections::BTreeSet;
use std::sync::mpsc::Receiver;

use mouse_common::*;
use pathlamp_core::Session;
use pathlamp_core::command::Event as Published;
use pathlamp_layout::Glyphs;
use pathlamp_tui::{Client, EventLoop, Size, Viewing};
use proptest::prelude::*;
use serde_json::json;
use tempfile::TempDir;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Results,
    Directory,
}

/// A word on the screen: the entry's number and the word's in it.
type Word = (usize, usize);

/// Entries of one to six rows at width 20.
const MIXED: [usize; 9] = [2, 9, 4, 18, 6, 3, 18, 5, 9];

/// The height [`MIXED`] is shown at: seven document rows.
const HEIGHT: u16 = 9;

fn entry_text(entry: usize, words: usize) -> String {
    (0..words)
        .map(|k| format!("{entry:02}w{k:03}"))
        .collect::<Vec<_>>()
        .join(" ")
}

struct List {
    view: EventLoop,
    /// The words of each entry.
    words: Vec<usize>,
    finished: Receiver<Published>,
    dir: TempDir,
}

impl List {
    fn new(kind: Kind, words: &[usize], width: u16, height: u16) -> Self {
        let dir = tempfile::Builder::new()
            .prefix("pathlamp-tui-list-cursor-")
            .tempdir()
            .unwrap();
        let texts: Vec<String> = words
            .iter()
            .enumerate()
            .map(|(i, &n)| entry_text(i + 1, n))
            .collect();
        let path = match kind {
            Kind::Results => {
                let path = dir.path().join("lines.txt");
                std::fs::write(&path, texts.join("\n") + "\n").unwrap();
                path
            }
            Kind::Directory => {
                for text in &texts {
                    std::fs::write(dir.path().join(text), "text\n").unwrap();
                }
                dir.path().to_path_buf()
            }
        };
        let mut session = Session::with_extensions(&[pathlamp_tui::register]);
        no_watch::unwatched(&mut session);
        let finished = session
            .registry()
            .bus()
            .subscribe_in_process("dir.finished");
        let size = Size { width, height };
        let mut view = EventLoop::new(session, Client::new_virtual(caps(true)), size);
        view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
        view.draw().unwrap();
        match kind {
            Kind::Results => {
                ok(&mut view, "search.filter_lines", json!({"pattern": "w"}));
            }
            Kind::Directory => {
                // A directory starts cut; its names are wrapped here.
                let wrapped = ok(&mut view, "view.wrap", json!({}));
                assert_eq!(wrapped["enabled"], true, "{wrapped}");
            }
        }
        view.draw().unwrap();
        Self {
            view,
            words: words.to_vec(),
            finished,
            dir,
        }
    }

    fn len(&self) -> usize {
        self.words.len()
    }

    /// The entry the cursor is on, from 1.
    fn entry(&mut self) -> usize {
        usize::try_from(cursor(&mut self.view)).unwrap()
    }

    /// The layout line of the cursor.
    fn index(&mut self) -> u64 {
        ok(&mut self.view, "view.cursor", json!({}))["index"]
            .as_u64()
            .unwrap()
    }

    /// Where the view and the cursor are.
    fn place(&mut self) -> (usize, u64, u64) {
        (self.entry(), self.index(), top(&mut self.view))
    }

    fn step(&mut self, count: i64) {
        ok(
            &mut self.view,
            "view.scroll",
            json!({"unit": "line", "count": count}),
        );
    }

    fn goto_entry(&mut self, entry: usize) {
        ok(&mut self.view, "view.cursor", json!({"line": entry}));
    }

    /// The rows of the document: the screen but for the breadcrumbs
    /// and the status line.
    fn body(&mut self) -> Vec<String> {
        let mut rows = screen(&mut self.view);
        rows.pop();
        rows.remove(0);
        rows
    }

    fn shown(&mut self) -> BTreeSet<Word> {
        self.body().iter().flat_map(|row| words_of(row)).collect()
    }

    fn all_words(&self, entry: usize) -> BTreeSet<Word> {
        (0..self.words[entry - 1]).map(|k| (entry, k)).collect()
    }

    /// The entries of the rows drawn with the cursor's overlay.
    fn highlighted(&mut self) -> BTreeSet<usize> {
        let body = self.body();
        self.view.draw().unwrap();
        (0..body.len())
            .filter(|&y| {
                let y = u16::try_from(y + 1).unwrap();
                self.view
                    .front_end()
                    .style_at(0, y)
                    // Bold in results; reversed in a directory listing.
                    .is_some_and(|style| style.bold || style.reverse)
            })
            .flat_map(|y| words_of(&body[y]).into_iter().map(|word| word.0))
            .collect()
    }

    /// The layout line each entry starts on; the view is left at the top.
    fn starts(&mut self) -> Vec<u64> {
        let starts = (1..=self.len())
            .map(|entry| {
                self.goto_entry(entry);
                self.index()
            })
            .collect();
        ok(&mut self.view, "view.goto", json!({"target": "top"}));
        starts
    }

    /// Pages down by half screens until the cursor is on a row after
    /// the first of an entry that has entries before and after it.
    fn page_to_a_later_row(&mut self) -> usize {
        let starts = self.starts();
        for _ in 0..40 {
            ok(
                &mut self.view,
                "view.scroll",
                json!({"unit": "half_page", "count": 1}),
            );
            let (entry, index) = (self.entry(), self.index());
            if entry > 1 && entry < self.len() && index > starts[entry - 1] {
                return entry;
            }
        }
        panic!("paging never put the cursor on a later row of an entry");
    }
}

fn words_of(row: &str) -> Vec<Word> {
    row.split_whitespace()
        .filter_map(|token| {
            let (entry, rest) = token.split_once('w')?;
            Some((entry.parse().ok()?, rest.get(..3)?.parse().ok()?))
        })
        .collect()
}

/// The entry the cursor is on is `want`, and every word of it shows.
#[track_caller]
fn assert_whole(list: &mut List, want: usize, after: &str) {
    assert_eq!(list.entry(), want, "the entry after {after}");
    let missing: Vec<Word> = list
        .all_words(want)
        .difference(&list.shown())
        .copied()
        .collect();
    assert!(
        missing.is_empty(),
        "after {after}, words of entry {want} are off the screen: {missing:?}\n{:#?}",
        list.body()
    );
}

// ----- AC1: one entry a step, and the whole entry shown

fn one_entry_a_step_down_and_up(kind: Kind) {
    let mut list = List::new(kind, &MIXED, 20, HEIGHT);
    assert_whole(&mut list, 1, "opening");
    for want in 2..=list.len() {
        list.step(1);
        assert_whole(&mut list, want, "j");
    }
    let last = list.len();
    list.step(1);
    assert_whole(&mut list, last, "j on the last entry");
    for want in (1..last).rev() {
        list.step(-1);
        assert_whole(&mut list, want, "k");
    }
    list.step(-1);
    assert_whole(&mut list, 1, "k on the first entry");
}

#[test]
fn j_and_k_step_one_entry_of_a_wrapped_results_list_and_show_it_whole() {
    one_entry_a_step_down_and_up(Kind::Results);
}

#[test]
fn j_and_k_step_one_entry_of_a_wrapped_directory_and_show_it_whole() {
    one_entry_a_step_down_and_up(Kind::Directory);
}

fn a_count_is_that_many_entries(kind: Kind) {
    let mut list = List::new(kind, &MIXED, 20, HEIGHT);
    for (count, want) in [
        (3, 4),
        (3, 7),
        (-2, 5),
        (100, 9),
        (-3, 6),
        (-100, 1),
        (6, 7),
    ] {
        list.step(count);
        assert_whole(&mut list, want, &format!("count {count}"));
    }
}

#[test]
fn a_count_moves_that_many_entries_of_a_results_list() {
    a_count_is_that_many_entries(Kind::Results);
}

#[test]
fn a_count_moves_that_many_entries_of_a_directory() {
    a_count_is_that_many_entries(Kind::Directory);
}

#[test]
fn the_keys_j_and_k_step_one_entry_of_a_results_list_with_and_without_a_count() {
    let mut list = List::new(Kind::Results, &MIXED, 20, HEIGHT);
    for (keys, want) in [("j", 2), ("j", 3), ("4 j", 7), ("k", 6), ("3 k", 3)] {
        ok(&mut list.view, "keys.feed", json!({ "keys": keys }));
        assert_whole(&mut list, want, keys);
    }
}

#[test]
fn in_a_wrapped_directory_pane_a_step_shows_the_whole_entry() {
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-tui-list-cursor-pane-")
        .tempdir()
        .unwrap();
    // In the pane's 28 columns of name, four words to a row: eight rows.
    for entry in 1..=4 {
        std::fs::write(dir.path().join(entry_text(entry, 32)), "text\n").unwrap();
    }
    let start = dir.path().join(entry_text(1, 32));
    let mut view = viewing_path(
        &start,
        Size {
            width: 80,
            height: 12,
        },
        true,
    );
    ok(&mut view, "pane.toggle", json!({"name": "dir"}));
    ok(&mut view, "view.wrap", json!({}));
    for (count, want) in [(1, 2), (1, 3), (1, 4), (-1, 3), (-1, 2), (-1, 1), (2, 3)] {
        ok(
            &mut view,
            "view.scroll",
            json!({"unit": "line", "count": count}),
        );
        assert_eq!(cursor(&mut view), want, "count {count}");
        let shown: BTreeSet<Word> = screen(&mut view)
            .iter()
            .flat_map(|row| {
                let pane: String = row.chars().take(31).collect();
                words_of(&pane)
            })
            .collect();
        let entry = usize::try_from(want).unwrap();
        let missing: Vec<usize> = (0..32).filter(|&k| !shown.contains(&(entry, k))).collect();
        assert!(
            missing.is_empty(),
            "count {count}: words of entry {want} are off the pane: {missing:?}"
        );
    }
}

// ----- AC2: the cursor on a later row of an entry

fn from_a_later_row_j_is_the_next_entry_and_k_the_previous(kind: Kind) {
    for (count, by) in [(1_i64, 1_isize), (-1, -1)] {
        let mut list = List::new(kind, &[8; 9], 20, HEIGHT);
        let entry = list.page_to_a_later_row();
        list.step(count);
        let want = entry.checked_add_signed(by).unwrap();
        assert_whole(&mut list, want, &format!("count {count} from a later row"));
    }
}

#[test]
fn j_and_k_from_a_later_row_of_a_results_entry_go_to_its_neighbours() {
    from_a_later_row_j_is_the_next_entry_and_k_the_previous(Kind::Results);
}

#[test]
fn j_and_k_from_a_later_row_of_a_directory_entry_go_to_its_neighbours() {
    from_a_later_row_j_is_the_next_entry_and_k_the_previous(Kind::Directory);
}

fn the_highlight_is_of_the_entry_the_cursor_is_on(kind: Kind) {
    let mut list = List::new(kind, &[8; 9], 20, HEIGHT);
    let entry = list.page_to_a_later_row();
    assert_eq!(list.highlighted(), BTreeSet::from([entry]));
}

#[test]
fn a_later_row_of_a_results_entry_is_highlighted_as_that_entry() {
    the_highlight_is_of_the_entry_the_cursor_is_on(Kind::Results);
}

#[test]
fn a_later_row_of_a_directory_entry_is_highlighted_as_that_entry() {
    the_highlight_is_of_the_entry_the_cursor_is_on(Kind::Directory);
}

#[test]
fn enter_on_a_later_row_of_a_results_entry_follows_that_entry() {
    let mut list = List::new(Kind::Results, &[8; 9], 20, HEIGHT);
    let entry = list.page_to_a_later_row();
    ok(&mut list.view, "keys.feed", json!({"keys": "enter"}));
    assert_eq!(current(&mut list.view), "lines.txt");
    assert_eq!(list.entry(), entry);
}

#[test]
fn enter_on_a_later_row_of_a_directory_entry_opens_that_entry() {
    let mut list = List::new(Kind::Directory, &[8; 9], 20, HEIGHT);
    let entry = list.page_to_a_later_row();
    ok(&mut list.view, "keys.feed", json!({"keys": "enter"}));
    assert_eq!(current(&mut list.view), entry_text(entry, 8));
}

#[test]
fn a_click_on_a_later_row_of_a_results_entry_follows_that_entry() {
    let mut list = List::new(Kind::Results, &[8; 9], 20, HEIGHT);
    // The last of the first entry's three rows holds words 6 and 7.
    let (col, row) = cell_of(&mut list.view, "01w006", 1);
    click(&mut list.view, col, row);
    assert_eq!(current(&mut list.view), "lines.txt");
    assert_eq!(list.entry(), 1);
}

#[test]
fn the_preview_from_a_later_row_of_a_directory_entry_is_of_that_entry() {
    let mut list = List::new(Kind::Directory, &[8; 9], 20, HEIGHT);
    ok(
        &mut list.view,
        "config.set",
        json!({"name": "dir.preview_delay", "value": 0}),
    );
    let entry = list.page_to_a_later_row();
    ok(&mut list.view, "dir.preview", json!({}));
    let result = loop {
        if let Ok(event) = list.finished.try_recv() {
            break event.data;
        }
        list.view.turn().unwrap();
    };
    let path = std::fs::canonicalize(list.dir.path())
        .unwrap()
        .join(entry_text(entry, 8));
    assert_eq!(result["result"]["path"], json!(path), "{result}");
}

// ----- an entry taller than the screen

/// Three entries, the second of ten rows on a screen of six.
const TALL: [usize; 3] = [6, 30, 6];

fn tall(kind: Kind) -> List {
    List::new(kind, &TALL, 20, 8)
}

/// `j` from the first entry: one press is on the tall one, showing its
/// start; `j` goes on until every row of it has shown, and then is the
/// third.
fn a_tall_entry_is_read_to_its_end_by_j(kind: Kind) {
    let mut list = tall(kind);
    list.step(1);
    assert_eq!(list.entry(), 2, "one j from a short entry");
    assert!(
        list.shown().contains(&(2, 0)),
        "its start: {:#?}",
        list.body()
    );
    let mut seen = list.shown();
    for _ in 0..20 {
        list.step(1);
        if list.entry() != 2 {
            break;
        }
        seen.extend(list.shown());
    }
    assert_whole(&mut list, 3, "j past the tall entry's end");
    let missing: Vec<Word> = list.all_words(2).difference(&seen).copied().collect();
    assert!(missing.is_empty(), "never shown by j: {missing:?}");
}

#[test]
fn j_reads_a_tall_results_entry_to_its_end_and_then_steps() {
    a_tall_entry_is_read_to_its_end_by_j(Kind::Results);
}

#[test]
fn j_reads_a_tall_directory_entry_to_its_end_and_then_steps() {
    a_tall_entry_is_read_to_its_end_by_j(Kind::Directory);
}

/// `k` from the third entry: one press is on the tall one, showing its
/// end; `k` goes on until every row of it has shown, and then is the
/// first.
fn a_tall_entry_is_read_to_its_start_by_k(kind: Kind) {
    let mut list = tall(kind);
    list.goto_entry(3);
    list.step(-1);
    assert_eq!(list.entry(), 2, "one k from a short entry");
    assert!(
        list.shown().contains(&(2, 29)),
        "its end: {:#?}",
        list.body()
    );
    let mut seen = list.shown();
    for _ in 0..20 {
        list.step(-1);
        if list.entry() != 2 {
            break;
        }
        seen.extend(list.shown());
    }
    assert_whole(&mut list, 1, "k past the tall entry's start");
    let missing: Vec<Word> = list.all_words(2).difference(&seen).copied().collect();
    assert!(missing.is_empty(), "never shown by k: {missing:?}");
}

#[test]
fn k_reads_a_tall_results_entry_to_its_start_and_then_steps() {
    a_tall_entry_is_read_to_its_start_by_k(Kind::Results);
}

#[test]
fn k_reads_a_tall_directory_entry_to_its_start_and_then_steps() {
    a_tall_entry_is_read_to_its_start_by_k(Kind::Directory);
}

/// A count is that many presses, also through a tall entry.
fn a_count_through_a_tall_entry_is_that_many_presses(kind: Kind) {
    for count in [1, 2, 5, 9, 14, 30] {
        let (mut counted, mut pressed) = (tall(kind), tall(kind));
        counted.step(count);
        for _ in 0..count {
            pressed.step(1);
        }
        assert_eq!(counted.place(), pressed.place(), "count {count}");
    }
}

#[test]
fn a_count_through_a_tall_results_entry_is_that_many_presses() {
    a_count_through_a_tall_entry_is_that_many_presses(Kind::Results);
}

#[test]
fn a_count_through_a_tall_directory_entry_is_that_many_presses() {
    a_count_through_a_tall_entry_is_that_many_presses(Kind::Directory);
}

// ----- random lists

/// Walks a list whose entries all fit its screen: every entry once in
/// each direction, whole; `n` presses as a count of `n`; `k` undoing
/// `j`.
fn walk(kind: Kind, words: &[usize], width: u16, height: u16, from: usize, n: i64) {
    let mut list = List::new(kind, words, width, height);
    let last = list.len();
    for want in 2..=last {
        list.step(1);
        assert_whole(&mut list, want, "j");
    }
    list.step(1);
    assert_whole(&mut list, last, "j on the last entry");
    for want in (1..last).rev() {
        list.step(-1);
        assert_whole(&mut list, want, "k");
    }
    list.step(-1);
    assert_whole(&mut list, 1, "k on the first entry");

    for count in [n, -n] {
        let mut counted = List::new(kind, words, width, height);
        let mut pressed = List::new(kind, words, width, height);
        counted.goto_entry(from);
        pressed.goto_entry(from);
        counted.step(count);
        for _ in 0..n {
            pressed.step(count.signum());
        }
        assert_eq!(
            counted.place(),
            pressed.place(),
            "count {count} from {from}"
        );
    }

    if from < last {
        list.goto_entry(from);
        list.step(1);
        assert_whole(&mut list, from + 1, "j");
        list.step(-1);
        assert_whole(&mut list, from, "k after j");
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    /// At most fifteen words, five rows at the narrowest, on at least
    /// six document rows: every entry fits the screen.
    #[test]
    fn a_random_results_list_is_walked_an_entry_a_step(
        words in prop::collection::vec(1_usize..=15, 2..10),
        width in 20_u16..60,
        height in 8_u16..16,
        from in any::<prop::sample::Index>(),
        n in 1_i64..12,
    ) {
        let from = from.index(words.len()) + 1;
        walk(Kind::Results, &words, width, height, from, n);
    }

    #[test]
    fn a_random_directory_is_walked_an_entry_a_step(
        words in prop::collection::vec(1_usize..=15, 2..10),
        width in 20_u16..60,
        height in 8_u16..16,
        from in any::<prop::sample::Index>(),
        n in 1_i64..12,
    ) {
        let from = from.index(words.len()) + 1;
        walk(Kind::Directory, &words, width, height, from, n);
    }
}

// ----- the lines of a project search

/// A project search with a match in each of two files of a long name:
/// lines 1 and 3 name a file, 2 and 4 are its match, and all wrap.
fn searched(width: u16) -> (EventLoop, TempDir) {
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-tui-list-cursor-search-")
        .tempdir()
        .unwrap();
    std::fs::create_dir_all(dir.path().join(".git")).unwrap();
    for name in ["a-rather-long-file-name-one", "a-rather-long-file-name-two"] {
        std::fs::write(
            dir.path().join(format!("{name}.rs")),
            "fn needle() { one(); two(); three(); four(); }\n",
        )
        .unwrap();
    }
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let size = Size { width, height: 16 };
    let mut view = EventLoop::new(session, Client::new_virtual(caps(true)), size);
    let root = std::fs::canonicalize(dir.path()).unwrap();
    ok(
        &mut view,
        "search.tree",
        json!({"pattern": "needle", "path": root, "scope": "subtree"}),
    );
    // `doc.info` turns the loop itself. A turn of its own would wait
    // for an event, and a search that has ended sends no more.
    loop {
        let info = ok(&mut view, "doc.info", json!({}));
        if info["path"] == "results:search.tree" && info["blocks"] == 4 {
            break;
        }
    }
    view.draw().unwrap();
    (view, dir)
}

fn visited(view: &mut EventLoop, count: i64, steps: usize) -> Vec<u64> {
    (0..steps)
        .map(|_| {
            ok(view, "view.scroll", json!({"unit": "line", "count": count}));
            cursor(view)
        })
        .collect()
}

#[test]
fn a_file_name_line_of_a_wrapped_project_search_is_a_step_of_its_own() {
    let (mut view, _dir) = searched(20);
    assert_eq!(visited(&mut view, 1, 4), [2, 3, 4, 4]);
    assert_eq!(visited(&mut view, -1, 4), [3, 2, 1, 1]);
}

#[test]
fn a_file_name_line_of_an_unwrapped_project_search_is_a_step_of_its_own() {
    let (mut view, _dir) = searched(100);
    assert_eq!(visited(&mut view, 1, 4), [2, 3, 4, 4]);
    assert_eq!(visited(&mut view, -1, 4), [3, 2, 1, 1]);
}

// ----- as before: text is read by row

fn moves_by_row(name: &str, text: &str) {
    let (mut view, _dir) = viewing_file(
        name,
        text,
        Size {
            width: 20,
            height: HEIGHT,
        },
        true,
    );
    let index = |view: &mut EventLoop| ok(view, "view.cursor", json!({}))["index"].clone();
    for (count, want) in [(1, 1), (1, 2), (1, 3), (4, 7), (-1, 6), (-3, 3)] {
        ok(
            &mut view,
            "view.scroll",
            json!({"unit": "line", "count": count}),
        );
        assert_eq!(index(&mut view), json!(want), "{name}: count {count}");
    }
}

#[test]
fn markdown_source_and_text_move_by_row() {
    let long = entry_text(1, 40);
    moves_by_row("doc.md", &format!("{long}\n\n{long}\n"));
    moves_by_row("code.rs", &format!("// {long}\nfn main() {{}}\n"));
    moves_by_row("plain.txt", &format!("{long}\n{long}\n"));
}

#[test]
fn the_help_moves_by_row() {
    let (mut view, _dir) = viewing_file(
        "doc.md",
        "text\n",
        Size {
            width: 20,
            height: HEIGHT,
        },
        true,
    );
    ok(&mut view, "help.open", json!({}));
    for want in 1..30 {
        ok(&mut view, "view.scroll", json!({"unit": "line"}));
        let index = ok(&mut view, "view.cursor", json!({}))["index"].clone();
        assert_eq!(index, json!(want));
    }
}

#[test]
fn an_unwrapped_results_list_moves_by_line() {
    let mut list = List::new(Kind::Results, &MIXED, 200, HEIGHT);
    for want in 2..=list.len() {
        list.step(1);
        assert_eq!((list.entry(), list.index()), (want, want as u64 - 1));
    }
}

// ----- as before: paging, the ends and search in a wrapped list

#[test]
fn paging_and_the_ends_of_a_results_list_go_by_rows() {
    let mut list = List::new(Kind::Results, &MIXED, 20, HEIGHT);
    // 26 rows of entries, seven of document.
    ok(&mut list.view, "keys.feed", json!({"keys": "space"}));
    assert_eq!(top(&mut list.view), 7);
    ok(&mut list.view, "keys.feed", json!({"keys": "G"}));
    let end = list.place();
    assert!(list.shown().contains(&(9, 8)), "{:#?}", list.body());
    ok(&mut list.view, "keys.feed", json!({"keys": "j"}));
    assert_eq!(list.place(), end, "j at the bottom leaves the screen");
    ok(&mut list.view, "keys.feed", json!({"keys": "g g"}));
    assert_eq!(list.place(), (1, 0, 0));
}

#[test]
fn a_search_in_a_results_list_stops_on_the_row_of_the_match() {
    let mut list = List::new(Kind::Results, &MIXED, 20, HEIGHT);
    let starts = list.starts();
    ok(&mut list.view, "search.start", json!({"pattern": "04w009"}));
    ok(&mut list.view, "search.accept", json!({}));
    // Word 9 is on the fourth row of entry 4.
    assert_eq!((list.entry(), list.index()), (4, starts[3] + 3));
}
