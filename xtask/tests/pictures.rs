//! What the cargo feature `pictures` brings into the program (markdown 6,
//! formula-svg, formula-bitmaps and image-bitmap), from the resolved
//! dependencies of the crate `pathlamp`.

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

/// It paints outlines: no fonts of the system, and by itself no files of
/// other pictures.
#[test]
fn a_build_with_the_default_features_paints_formulas_and_nothing_else() {
    let packages = packages(&[]);
    for name in ["resvg", "usvg"] {
        let features = packages.get(name).expect("resvg is in the program");
        assert!(
            features.iter().all(String::is_empty),
            "{name}: {features:?}"
        );
    }
    for name in ["fontdb", "rustybuzz"] {
        assert!(!packages.contains_key(name), "{name}");
    }
}

/// One library for each kind of image file, and of each no more than it needs:
/// the `unsafe` of zune-jpeg is in the features for SIMD.
#[test]
fn a_build_with_the_default_features_reads_four_kinds_of_images() {
    let packages = packages(&[]);
    for (name, wanted) in [("gif", "std"), ("image-webp", ""), ("zune-jpeg", "std")] {
        let features = packages.get(name).expect(name);
        assert_eq!(features, &[wanted], "{name}");
    }
    assert!(packages.contains_key("png"), "{packages:?}");
    // The crate that has them all, and what it would bring for colours.
    for name in ["image", "moxcms"] {
        assert!(!packages.contains_key(name), "{name}");
    }
}

#[test]
fn a_build_without_them_has_no_library_for_formulas() {
    let packages = packages(&["--no-default-features"]);
    assert!(packages.contains_key("vt-mermaid"), "{packages:?}");
    let formulas = ["mathra", "ttf-parser", "resvg", "usvg", "tiny-skia"];
    let images = ["png", "gif", "image-webp", "zune-jpeg"];
    for name in formulas.into_iter().chain(images) {
        assert!(!packages.contains_key(name), "{name}");
    }
}

#[test]
fn the_feature_alone_brings_mathra_and_resvg_and_no_c() {
    let packages = packages(&["--no-default-features", "--features", "pictures"]);
    for name in ["mathra", "resvg"] {
        assert!(packages.contains_key(name), "{name}: {packages:?}");
    }
    assert!(!packages.contains_key("cc"), "{packages:?}");
}
