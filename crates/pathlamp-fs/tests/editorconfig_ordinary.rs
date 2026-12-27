//! Ordinary `.editorconfig` files give what they gave when `ec4rs` read
//! and matched them. Where a pattern is one that `ec4rs` has otherwise
//! than the specification, see `editorconfig_specification.rs`.

mod editorconfig_common;

use std::io::Cursor;
use std::path::Path;

use ec4rs::property::{Charset, IndentSize, TabWidth};
use ec4rs::{ConfigParser, Properties, PropertiesSource};
use editorconfig_common::{Rng, Tree, ec4rs_applies, settled_pattern_for, some_path};
use pathlamp_fs::EditorConfig;
use proptest::prelude::*;

/// What `ec4rs` finds for the absolute `path` in the files up to `top`.
fn by_ec4rs(path: &Path, top: &Path) -> EditorConfig {
    let mut files = Vec::new();
    for dir in path.ancestors().skip(1) {
        if let Ok(text) = std::fs::read(dir.join(".editorconfig"))
            && let Ok(file) = ConfigParser::new(Cursor::new(text))
        {
            let is_root = file.is_root;
            files.push((dir, file));
            if is_root {
                break;
            }
        }
        if dir == top {
            break;
        }
    }
    let mut properties = Properties::new();
    for (dir, mut file) in files.into_iter().rev() {
        let mut with_file = properties.clone();
        if file
            .apply_to(&mut with_file, path.strip_prefix(dir).unwrap())
            .is_ok()
        {
            properties = with_file;
        }
    }
    let width = |width: usize| u8::try_from(width).ok().filter(|w| (1..=16).contains(w));
    let tab_width = match properties.get::<TabWidth>() {
        Ok(TabWidth::Value(value)) => width(value),
        Err(_) => None,
    };
    let indent_size = match properties.get::<IndentSize>() {
        Ok(IndentSize::Value(value)) => width(value),
        _ => None,
    };
    EditorConfig {
        tab_width: tab_width.or(indent_size),
        latin1: properties.get::<Charset>() == Ok(Charset::Latin1),
    }
}

const PAIRS: &[(&str, &[&str])] = &[
    (
        "tab_width",
        &["1", "3", "8", "16", "17", "0", "04", "unset", "tab", "-2"],
    ),
    (
        "tab_width",
        &["2", "5", "6", "7", "9", "4 # four", "4;", "2.5"],
    ),
    (
        "indent_size",
        &["2", "4", "tab", "Tab", "unset", "UNSET", "0", "12", "x"],
    ),
    (
        "charset",
        &["latin1", "Latin1", "LATIN1", "utf-8", "unset", "latin 1"],
    ),
    ("indent_style", &["tab", "space"]),
    ("root", &["true", "false"]),
    ("tab width", &["11"]),
    ("max_line_length", &["off", "a = b", "[x]"]),
];

fn capitals(word: &str, rng: &mut Rng) -> String {
    match rng.below(4) {
        0 => word.to_uppercase(),
        1 => word
            .chars()
            .map(|c| {
                if rng.percent(50) {
                    c.to_ascii_uppercase()
                } else {
                    c
                }
            })
            .collect(),
        _ => word.to_owned(),
    }
}

/// An `.editorconfig` for the directory above the path `name`.
fn some_file(name: &str, rng: &mut Rng) -> Vec<u8> {
    let mut lines = Vec::new();
    let space = |rng: &mut Rng| rng.pick(&["", "", " ", "  ", "\t", " \t "]);
    let comment = |rng: &mut Rng| rng.pick(&["", "# x = y", "; [*]", "  #", "#[", "\t"]);
    let mut root = false;
    for _ in 0..rng.below(3) {
        lines.push(match rng.below(5) {
            0 | 1 => comment(rng).to_owned(),
            2 => "tab_width = 13".to_owned(),
            _ => {
                root = true;
                let value = rng.pick(&["true", "false", "TRUE", "yes", "1"]);
                format!("{}{}={value}", capitals("root", rng), space(rng))
            }
        });
    }
    for _ in 0..1 + rng.below(6) {
        let pattern = loop {
            let (pattern, means) = settled_pattern_for(name, rng);
            let text = pattern.text();
            if ec4rs_applies(&text, name) == means {
                break text;
            }
        };
        let after = rng.pick(&["", "", " ", " # a comment", "\t; [x"]);
        lines.push(format!("{}[{pattern}]{after}", space(rng)));
        for _ in 0..1 + rng.below(4) {
            let (key, values) = rng.pick(PAIRS);
            lines.push(format!(
                "{}{}{}={}{}{}",
                space(rng),
                capitals(key, rng),
                space(rng),
                space(rng),
                rng.pick(values),
                space(rng)
            ));
            if rng.percent(20) {
                lines.push(comment(rng).to_owned());
            }
        }
    }
    // `ec4rs` does not read a file whose first section has a byte order
    // mark before it.
    let section_first = lines.first().is_some_and(|line| line.contains('['));
    let mut bytes = if !section_first && rng.percent(20) {
        "\u{feff}".as_bytes().to_vec()
    } else {
        Vec::new()
    };
    // What cannot be read is as no file; whether it is then a root too
    // is not said anywhere.
    let broken = !root && rng.percent(12);
    let wrong = rng.below(lines.len() + 1);
    let end = rng.pick(&["\n", "\n", "\r\n"]);
    for (i, line) in lines.iter().enumerate() {
        bytes.extend_from_slice(line.as_bytes());
        bytes.extend_from_slice(end.as_bytes());
        if broken && i == wrong {
            bytes.extend_from_slice(rng.pick(&[
                b"caf\xe9 = 1\n".as_slice(),
                b"# caf\xe9\n",
                b"nothing\n",
                b"[]\n",
                b"[a\n",
                b"= 3\n",
                b"\xff\xfe\n",
            ]));
        }
    }
    if rng.percent(30) {
        while bytes.last().is_some_and(|b| b"\r\n".contains(b)) {
            bytes.pop();
        }
    }
    bytes
}

/// A tree for a path with files in some of the directories above it, and
/// the path.
fn some_tree(seed: u64) -> (Tree, String) {
    let mut rng = Rng(seed);
    let name = some_path(&mut rng);
    let tree = Tree::new();
    let mut dir = String::new();
    let mut rest = name.as_str();
    loop {
        if rng.percent(75) {
            tree.write(&format!("{dir}.editorconfig"), some_file(rest, &mut rng));
        }
        let Some((first, below)) = rest.split_once('/') else {
            break;
        };
        dir.push_str(first);
        dir.push('/');
        rest = below;
    }
    (tree, name)
}

/// The files of `tree` for a message.
fn shown(tree: &Tree, name: &str) -> String {
    let path = tree.root.join(name);
    let mut text = format!("for {name:?}:\n");
    for dir in path.ancestors().skip(1) {
        if let Ok(bytes) = std::fs::read(dir.join(".editorconfig")) {
            let content = bytes.escape_ascii().to_string().replace("\\n", "\n");
            text += &format!("--- {}\n{content}\n", dir.display());
        }
        if dir == tree.root {
            break;
        }
    }
    text
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 3000,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn guard_ordinary_files_give_what_ec4rs_gives(seed in any::<u64>()) {
        let (tree, name) = some_tree(seed);
        prop_assert_eq!(
            tree.look_up(&name),
            by_ec4rs(&tree.root.join(&name), &tree.root),
            "{}",
            shown(&tree, &name)
        );
    }
}

#[test]
fn guard_the_generated_files_give_something_and_not_always() {
    let (mut widths, mut latin1) = (0, 0);
    let all = 1000;
    for seed in 0..all {
        let (tree, name) = some_tree(seed);
        let found = by_ec4rs(&tree.root.join(&name), &tree.root);
        widths += u64::from(found.tab_width.is_some());
        latin1 += u64::from(found.latin1);
    }
    assert!(
        (25..=75).contains(&(widths * 100 / all)),
        "{widths} of {all}"
    );
    assert!(
        (8..=60).contains(&(latin1 * 100 / all)),
        "{latin1} of {all}"
    );
}

/// The width that `text` and one of 3 above it give.
fn width_of(text: impl AsRef<[u8]>) -> Option<u8> {
    let tree = Tree::with("[*]\ntab_width = 3\n");
    tree.write("d/.editorconfig", text);
    tree.look_up("d/a.rs").tab_width
}

#[test]
fn guard_a_line_that_is_none_makes_the_file_as_if_absent() {
    let good = "[*]\ntab_width = 7\n";
    assert_eq!(width_of(good), Some(7));
    for bad in ["x\n", "[]\n", "[x\n", "= 3\n", " = 3\n", "x]\n"] {
        assert_eq!(width_of(format!("{good}{bad}")), Some(3), "{bad:?}");
        assert_eq!(width_of(format!("{bad}{good}")), Some(3), "{bad:?}");
    }
    let mut not_text = good.as_bytes().to_vec();
    not_text.extend(b"# caf\xe9\n");
    assert_eq!(width_of(not_text), Some(3));
}

#[test]
fn guard_the_ends_of_lines_and_a_byte_order_mark_mean_nothing() {
    assert_eq!(width_of("[*]\r\nTAB_Width=7\r\n"), Some(7));
    assert_eq!(width_of("\u{feff}# x\n[*]\ntab_width\t=\t7"), Some(7));
    assert_eq!(width_of("[*] # for all\ntab_width = 7"), Some(7));
    assert_eq!(width_of("[*]\ntab_width = 7 # wide\n"), None);
    assert_eq!(width_of("[a.rs]\n[*.rs]\ntab_width = 7\n[b.rs]\n"), Some(7));
}

#[test]
fn guard_unset_takes_away_what_was_set() {
    assert_eq!(width_of("[*]\ntab_width = unset\n"), None);
    assert_eq!(
        width_of("[*]\ntab_width = UNSET\nindent_size = 5\n"),
        Some(5)
    );
    assert_eq!(width_of("[*]\nindent_size = 5\n"), Some(3));
}

#[cfg(target_os = "linux")]
#[test]
fn guard_a_name_that_is_not_utf_8_is_matched() {
    use std::os::unix::ffi::OsStrExt;
    let tree = Tree::with("[*.rs]\ntab_width = 7\n");
    let name = std::ffi::OsStr::from_bytes(b"caf\xe9.rs");
    let found = pathlamp_fs::editorconfig(&tree.root.join(name));
    assert_eq!(found.tab_width, Some(7));
}
