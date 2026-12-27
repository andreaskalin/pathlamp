//! Guard: a document is drawn as it was before text had a room of its own
//! (`nesting_room.rs`) where that room is there: at every width from 20 up
//! within at most 6 blocks that draw two columns each, and in general where what is
//! drawn before the text leaves 8 columns.

mod common;

use common::{doc, texts};
use pathlamp_layout::{Glyphs, LayoutOptions, layout};

/// Numbers from a seed, the same on every machine.
struct Numbers(u64);

impl Numbers {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from((self.0 >> 16) % n as u64).unwrap()
    }

    fn pick<'a>(&mut self, of: &[&'a str]) -> &'a str {
        of[self.below(of.len())]
    }
}

const LEAVES: [&str; 9] = [
    "some words of a longer text that goes *on over* some rows of the window",
    "```rust\nfn main() {}\n    let a_long_name = 1 + 2;\n```",
    "| head | other |\n|---|---:|\n| some words in a cell | 12 |\n| c | 3 |",
    "$$\nx_1 + y_2\n$$",
    "```math\nx_1 + y_2\n```",
    "## A heading of some words",
    "***",
    "<div>\nsome text\n</div>",
    "short",
];

/// A few blocks, each within some others: `cells` is what those draw at the
/// most.
fn document(numbers: &mut Numbers, cells: usize) -> String {
    let mut md = String::new();
    for _ in 0..1 + numbers.below(3) {
        let (mut first, mut next, mut left) = (String::new(), String::new(), cells);
        loop {
            // What is written on the first line, on the others, and is drawn.
            let (mark, more, drawn) = [
                ("> ", "> ", 2),
                ("> ", "> ", 2),
                ("- ", "  ", 2),
                ("1. ", "   ", 3),
                ("- [x] ", "  ", 4),
                ("> [!NOTE]\n> ", "> ", 2),
            ][numbers.below(6)];
            // Only the text of an item is a task's, and an alert starts its line.
            let is_alone = mark.contains('[') && !first.is_empty();
            if drawn > left || is_alone || numbers.below(12) == 0 {
                break;
            }
            first += mark;
            next += more;
            left -= drawn;
            if mark.contains('x') {
                break;
            }
        }
        for i in 0..1 + numbers.below(2) {
            let leaf = numbers.pick(&LEAVES);
            for (at, line) in leaf.lines().enumerate() {
                md += if i + at == 0 { &first } else { &next };
                md += line;
                md.push('\n');
            }
            md += next.trim_end();
            md.push('\n');
        }
        md.push('\n');
    }
    md
}

/// FNV-1a.
fn digest(digest: u64, text: &str) -> u64 {
    text.bytes().fold(digest, |digest, byte| {
        (digest ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// The rows, classes and places of random documents have the digests they had
/// before. To see what one has become, print it here and on the commit before.
#[test]
fn documents_with_room_are_drawn_as_they_were() {
    let found: Vec<u64> = WIDTHS
        .iter()
        .map(|&width| {
            let mut numbers = Numbers(0x2545_f491_4f6c_dd1d);
            (0..150).fold(0xcbf2_9ce4_8422_2325, |sum, i| {
                let glyphs = [Glyphs::Unicode, Glyphs::Ascii][i % 2];
                let doc = doc(&document(&mut numbers, 12));
                let laid = layout(&doc, width, &LayoutOptions::default(), glyphs);
                digest(sum, &format!("{:?}{:?}", laid.lines, laid.tables))
            })
        })
        .collect();
    assert_eq!(found, PINNED);
}

/// Six blocks at 20 columns leave 8.
#[test]
fn six_blocks_are_all_drawn_at_20_columns() {
    let quotes = format!("{}eightchr words\n", "> ".repeat(6));
    let laid = layout(
        &doc(&quotes),
        20,
        &LayoutOptions::default(),
        Glyphs::Unicode,
    );
    let bars = "│ ".repeat(6);
    assert_eq!(
        texts(&laid),
        [format!("{bars}eightchr"), format!("{bars}words")]
    );
    let items = format!("{}eightchr words\n", "- ".repeat(6));
    let laid = layout(&doc(&items), 20, &LayoutOptions::default(), Glyphs::Unicode);
    let rows = [
        "• ◦ ▪ • ◦ ▪ eightchr".to_string(),
        format!("{}words", " ".repeat(12)),
    ];
    assert_eq!(texts(&laid), rows);
}

const WIDTHS: [usize; 7] = [20, 21, 24, 30, 47, 80, 120];

const PINNED: [u64; 7] = [
    0x18ea_adbc_c30c_1451,
    0xa94e_8a49_59a3_5f8c,
    0xa43d_0a3a_8fe2_12a3,
    0x736d_19f9_2aef_01dc,
    0xa6c6_8a52_0172_3190,
    0xd568_77f4_f36b_37fc,
    0xda51_fcf3_20be_e374,
];
