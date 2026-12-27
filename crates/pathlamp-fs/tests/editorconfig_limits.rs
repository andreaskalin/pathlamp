//! How much of the `.editorconfig` files is read: 128 KiB of one,
//! 256 KiB of those of one look-up together, and sections with names of up
//! to 4,096 characters.

mod editorconfig_common;

use std::path::PathBuf;

use editorconfig_common::Tree;
use pathlamp_fs::{LeftOut, Untold};

const LARGEST_FILE: usize = 128 << 10;
/// So many files at the limit are as much as is read of all of them.
const FULL_FILES: usize = 2;

/// `text` made `size` bytes long by a comment after it.
fn padded(text: &str, size: usize) -> String {
    let comment = size - text.len();
    let long = text.to_owned() + "#" + &"x".repeat(comment - 1);
    assert_eq!(long.len(), size);
    long
}

/// The files of `tree` that `untold` tells of: a test beside this one
/// leaves out its own.
fn left_out(untold: &mut Untold, tree: &Tree) -> Vec<LeftOut> {
    let mut files = untold.take();
    files.retain(|file| file.path.starts_with(&tree.root));
    files
}

#[test]
fn a_file_of_one_byte_more_than_128_kib_is_left_out_with_a_message() {
    let tree = Tree::with("[*]\ntab_width = 3\n");
    let near = tree.write(
        "d/.editorconfig",
        padded("root = true\n[*]\ntab_width = 7\n", LARGEST_FILE + 1),
    );
    let mut untold = Untold::new();
    assert_eq!(tree.look_up("d/a.rs").tab_width, Some(3));
    let messages: Vec<String> = left_out(&mut untold, &tree)
        .iter()
        .map(LeftOut::to_string)
        .collect();
    let message = format!(
        "{} is left out: it is larger than 131072 bytes",
        near.display()
    );
    assert_eq!(messages, [message]);
}

#[test]
fn guard_a_file_of_128_kib_is_read_to_its_end() {
    let tree = Tree::with("[*]\ntab_width = 3\n");
    let setting = "\n[*]\ntab_width = 7";
    let text = padded("", LARGEST_FILE - setting.len()) + setting;
    tree.write("d/.editorconfig", text);
    let mut untold = Untold::new();
    assert_eq!(tree.look_up("d/a.rs").tab_width, Some(7));
    assert_eq!(left_out(&mut untold, &tree), []);
}

/// The path of a file with `sizes.len()` directories above it. The
/// `.editorconfig` in the one at `i`, 0 for the nearest, has `sizes[i]`
/// bytes, and the farthest alone gives a width, 7.
fn chain(tree: &Tree, sizes: &[usize]) -> (String, Vec<PathBuf>) {
    let dirs = |count: usize| "d/".repeat(count);
    let settings = sizes.iter().enumerate().map(|(i, size)| {
        let text = if i + 1 == sizes.len() {
            "root = true\n[*]\ntab_width = 7\n"
        } else {
            ""
        };
        let dir = dirs(sizes.len() - 1 - i);
        tree.write(&format!("{dir}.editorconfig"), padded(text, *size))
    });
    let settings = settings.collect();
    (dirs(sizes.len() - 1) + "a.rs", settings)
}

/// What the farthest file, above so many that are at the limit but for
/// the last, may have for 256 KiB in all.
const SMALL: usize = 100;

#[test]
fn guard_files_of_256_kib_together_are_all_read() {
    let mut last = [LARGEST_FILE; FULL_FILES + 1];
    last[FULL_FILES - 1] -= SMALL;
    last[FULL_FILES] = SMALL;
    for sizes in [&[LARGEST_FILE; FULL_FILES][..], &last] {
        assert_eq!(sizes.iter().sum::<usize>(), 256 << 10);
        let tree = Tree::new();
        let (name, _) = chain(&tree, sizes);
        let mut untold = Untold::new();
        assert_eq!(tree.look_up(&name).tab_width, Some(7));
        assert_eq!(left_out(&mut untold, &tree), []);
    }
}

#[test]
fn only_the_first_file_that_makes_them_more_than_256_kib_is_named() {
    let mut one_more = [LARGEST_FILE; FULL_FILES + 1];
    one_more[FULL_FILES - 1] -= SMALL;
    one_more[FULL_FILES] = SMALL + 1;
    // Farther ones are not read either, and not named.
    let many = [LARGEST_FILE; FULL_FILES + 4];
    for sizes in [&one_more[..], &many[..=FULL_FILES], &many] {
        let tree = Tree::new();
        // The files that are nearer still hold.
        let (name, settings) = chain(&tree, sizes);
        let near = padded("[*]\ncharset = latin1\n", LARGEST_FILE);
        std::fs::write(&settings[0], near).unwrap();
        let mut untold = Untold::new();
        let found = tree.look_up(&name);
        assert_eq!((found.tab_width, found.latin1), (None, true));
        let named: Vec<PathBuf> = left_out(&mut untold, &tree)
            .into_iter()
            .map(|file| file.path)
            .collect();
        assert_eq!(named, [settings[FULL_FILES].clone()]);
    }
}

#[test]
fn a_file_that_is_left_out_does_not_count() {
    let mut sizes = vec![LARGEST_FILE; FULL_FILES];
    sizes.insert(1, LARGEST_FILE + 1);
    let tree = Tree::new();
    let (name, settings) = chain(&tree, &sizes);
    let mut untold = Untold::new();
    assert_eq!(tree.look_up(&name).tab_width, Some(7));
    let named = left_out(&mut untold, &tree);
    assert_eq!(named.len(), 1, "{named:?}");
    assert_eq!(named[0].path, settings[1]);
}

/// What applies to `name` with a section `[pattern]` between two others.
fn widths(pattern: &str, name: &str) -> (Option<u8>, bool) {
    let tree = Tree::with(&format!(
        "[*]\ntab_width = 3\n[{pattern}]\ntab_width = 7\n[*]\ncharset = latin1\n"
    ));
    let mut untold = Untold::new();
    let found = tree.look_up(name);
    assert_eq!(left_out(&mut untold, &tree), []);
    (found.tab_width, found.latin1)
}

/// The section alone is passed over: not the file, and what it says is
/// not given to the section before it.
#[test]
fn a_section_with_a_name_of_more_than_4096_characters_is_for_nothing() {
    let stars = |count: usize| "*".repeat(count - 1) + "s";
    assert_eq!(widths(&stars(4097), "a.rs"), (Some(3), true));
    let wide = "é".repeat(4090) + ",*.rs}";
    assert_eq!(widths(&format!("{{{wide}"), "a.rs"), (Some(3), true));
}

/// Characters are counted, not bytes, and without the brackets.
#[test]
fn guard_a_section_with_a_name_of_4096_characters_is_read() {
    let ascii = "x".repeat(4089) + ",*.rs}";
    assert_eq!(ascii.len() + 1, 4096);
    assert_eq!(widths(&format!("{{{ascii}"), "a.rs"), (Some(7), true));
    let wide = "é".repeat(4089) + ",*.rs}";
    assert_eq!(widths(&format!("{{{wide}"), "a.rs"), (Some(7), true));
}
