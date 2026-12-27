//! What the cargo feature `pictures` brings into the program (markdown 6,
//! formula-svg), from the resolved dependencies of the crate `pathlamp`.

use std::collections::BTreeMap;
use std::process::Command;

/// The packages in a build of the program with `args`, for every target, each
/// with its features.
fn packages(args: &[&str]) -> BTreeMap<String, Vec<String>> {
    let output = Command::new(env!("CARGO"))
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
        .args(["tree", "--package", "pathlamp", "--locked", "--offline"])
        .args(["--edges", "normal,build", "--target", "all"])
        .args(["--prefix", "none", "--no-dedupe", "--format", "{p}|{f}"])
        .args(args)
        .output()
        .unwrap();
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{errors}");
    let text = String::from_utf8(output.stdout).unwrap();
    let lines = text.lines().filter_map(|line| line.split_once('|'));
    let named = lines.map(|(package, features)| {
        let name = package.split(' ').next().unwrap().to_owned();
        let features = features.trim_end_matches(" (*)").split(',');
        (name, features.map(str::to_owned).collect())
    });
    named.collect()
}

#[test]
fn a_build_with_the_default_features_sets_formulas() {
    let packages = packages(&[]);
    let features = packages.get("mathra").expect("mathra is in the program");
    let has = |name: &str| features.iter().any(|f| f == name);
    assert!(has("chem"), "{features:?}");
    // Fonts under other licences, and a rasteriser of its own.
    for name in ["latin-modern", "emoji", "png"] {
        assert!(!has(name), "{features:?}");
    }
}

#[test]
fn a_build_without_them_has_no_library_for_formulas() {
    let packages = packages(&["--no-default-features"]);
    assert!(packages.contains_key("vt-mermaid"), "{packages:?}");
    for name in ["mathra", "ttf-parser"] {
        assert!(!packages.contains_key(name), "{name}");
    }
}

#[test]
fn the_feature_alone_brings_mathra_and_no_c() {
    let packages = packages(&["--no-default-features", "--features", "pictures"]);
    assert!(packages.contains_key("mathra"), "{packages:?}");
    assert!(!packages.contains_key("cc"), "{packages:?}");
}
