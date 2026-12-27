//! An `.editorconfig` full of ranges of numbers costs little more than one
//! full of anything else: what a range costs does not grow with the digits
//! of its numbers for every place of a long path (story
//! editorconfig-long-numbers).
//!
//! A timing test, so its file name ends in `_budget` and it runs alone
//! (`cargo xtask ci`). The files are at the limit of size, and what is
//! compared is measured in turns, as the CPU time of the thread.
#![cfg(target_os = "linux")]

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;
#[path = "../../../test-support/thread_time.rs"]
mod thread_time;

mod editorconfig_common;

use std::path::{Path, PathBuf};
use std::time::Duration;

use editorconfig_common::{Rng, Tree};
use in_turns::in_turns;
use pathlamp_fs::editorconfig;
use thread_time::thread_time;

/// The largest `.editorconfig` that is read, in bytes.
const LARGEST_FILE: usize = 128 << 10;
/// About the longest path that Linux opens.
const LONG_PATH: usize = 4090;

/// A file of ranges may take 7/2 times the time of one full of classes of
/// one digit, one after the other, which is about the most that any other
/// part takes. That is 4 to 5 ms in a release build, so this is within about
/// a frame.
const MOST: (u32, u32) = (7, 2);

/// Paths of numbers, signs and both; of the second and third a number can
/// begin at every other place.
const UNITS: [&str; 4] = [
    "31415926535897932384626433832795028841971-",
    "10",
    "-1",
    "-5000000000000000000",
];

/// How a file has the parts: `next` is what is before each but the first,
/// and `begin` and `end` are around all of a section.
struct Shape {
    begin: &'static str,
    next: &'static str,
    end: &'static str,
    /// The most bytes of the name of a section.
    most: usize,
}

/// A file as large as one may be, of the parts that `part` gives.
fn full_file(shape: &Shape, mut part: impl FnMut() -> String) -> String {
    let mut text = "root = true\n".to_owned();
    loop {
        let mut name = shape.begin.to_owned() + &part();
        loop {
            let next = shape.next.to_owned() + &part();
            if name.len() + next.len() + shape.end.len() > shape.most {
                break;
            }
            name += &next;
        }
        let section = format!("[{name}{}]\ntab_width=7\n", shape.end);
        if text.len() + section.len() > LARGEST_FILE {
            return text;
        }
        text += &section;
    }
}

/// A path of [`LONG_PATH`] bytes below `dir`, of `unit` over and over.
fn long_path(dir: &Path, unit: &str) -> PathBuf {
    let mut path = dir.to_str().unwrap().to_owned();
    let mut units = unit.chars().cycle();
    while path.len() + 1 < LONG_PATH {
        path.push('/');
        let long = (LONG_PATH - path.len()).min(250);
        path.extend(units.by_ref().take(long));
    }
    path.into()
}

/// The ranges that are looked at, each time with other numbers of as many
/// digits as there are, and a short one, of which a file has more.
fn ranges(rng: &mut Rng) -> [String; 4] {
    let mut long = || 1_000_000_000_000_000_000 + rng.next() % 8_000_000_000_000_000_000;
    [
        format!("{{-{}..{}}}", long(), long()),
        format!("{{1..{}}}", long()),
        format!("{{{}..{}}}", long(), long()),
        "{0..5555}".to_owned(),
    ]
}

/// Parts one after the other, as many as a name holds.
const IN_A_ROW: Shape = Shape {
    begin: "",
    next: "",
    end: "",
    most: 4096,
};

#[track_caller]
fn assert_ranges_cost_little(shape: &Shape) {
    let tree = Tree::new();
    let classes = full_file(&IN_A_ROW, || "[1-9]".to_owned());
    tree.write("0/.editorconfig", classes);
    for i in 0..4 {
        let mut rng = Rng(7);
        let text = full_file(shape, || ranges(&mut rng)[i].clone());
        tree.write(&format!("{}/.editorconfig", i + 1), text);
    }
    for unit in UNITS {
        let paths = [0, 1, 2, 3, 4].map(|i| long_path(&tree.root.join(i.to_string()), unit));
        let times = in_turns(
            2,
            || {
                paths
                    .each_ref()
                    .map(|path| thread_time(|| editorconfig(path)).1)
            },
            |[classes, ranges @ ..]: &[Duration; 5]| {
                let slowest = *ranges.iter().max().unwrap();
                slowest * MOST.1 < *classes * MOST.0
            },
        );
        let [classes, ranges @ ..] = times.unwrap_or_else(|[classes, ranges @ ..]| {
            panic!("{unit}: {ranges:?} for ranges, {classes:?} for classes")
        });
        println!("{unit}: {ranges:?} for ranges, {classes:?} for classes");
    }
}

#[test]
fn ranges_as_alternatives_cost_little_more_than_classes() {
    assert_ranges_cost_little(&Shape {
        begin: "**{",
        next: ",",
        end: ",}",
        most: 4096,
    });
}

#[test]
fn ranges_one_after_the_other_cost_little_more_than_classes() {
    assert_ranges_cost_little(&IN_A_ROW);
}

#[test]
fn a_range_in_each_of_many_sections_costs_little_more_than_a_class() {
    assert_ranges_cost_little(&Shape {
        begin: "**",
        next: "",
        end: "",
        most: 0,
    });
}
