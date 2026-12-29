//! `pathlamp render` of images: no picture is drawn, so each says that it
//! is one.

mod common;

#[test]
fn render_says_which_text_is_of_an_image() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("images.md");
    std::fs::write(
        &file,
        "# T ![a](i.png)\n\nx ![](i.png) y\n\n| h |\n|---|\n| [![b c](i.png)](u.md) |\n",
    )
    .unwrap();
    let output = common::pathlamp()
        .arg("render")
        .arg(&file)
        .args(["--width", "40"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let text = String::from_utf8(output.stdout).unwrap();
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    for want in ["# T [image: a]", "x [image] y", "[image: b c]"] {
        assert!(lines.contains(&want), "no {want:?} in:\n{text}");
    }
}
