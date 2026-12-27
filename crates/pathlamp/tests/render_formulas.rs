//! `pathlamp render` of a file with formulas (markdown 6,
//! formulas-in-the-model), as a black box: until they are drawn they are
//! shown as they are written, in a colour of their own.

mod common;

const TEXT: &str = "\
Costs $5 to $10 in `$HOME`.

The *sum* $a_1 + b_1$ and $`c_1`$ of it.

$$
x^2 +
y^2
$$

```math
x_1 * y_1
```

| h | i |
|---|---|
| $x$ | $5 |
";

const SHOWN: &str = "\
Costs $5 to $10 in $HOME.

The sum $a_1 + b_1$ and $`c_1`$ of it.

$$ x^2 + y^2 $$

┌ math ────────────────────────────────┐
│ x_1 * y_1                            │
└──────────────────────────────────────┘

 h   │ i
─────┼────
 $x$ │ $5
";

fn render(args: &[&str]) -> String {
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-render-formulas-")
        .tempdir()
        .unwrap();
    let path = dir.path().join("doc.md");
    std::fs::write(&path, TEXT).unwrap();
    let output = common::pathlamp()
        .args(args)
        .args(["render", "--width", "40"])
        .arg(&path)
        .env("XDG_CONFIG_HOME", dir.path())
        .env("LANG", "C.UTF-8")
        .env_remove("COLUMNS")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn formulas_are_shown_as_they_are_written() {
    assert_eq!(render(&[]), SHOWN);
}

#[test]
fn formulas_have_a_colour_and_prices_have_none() {
    let shown = render(&["--color", "always"]);
    let line = |of: &str| shown.lines().find(|line| line.contains(of)).unwrap();
    assert!(
        line("Costs").starts_with("Costs $5 to $10 in "),
        "{shown:?}"
    );
    // The start of the first row of each, whose TeX may have colours of its
    // own: no price has a colour before it.
    for (of, formula) in [("The ", "$"), ("$$", "$$")] {
        let line = line(of);
        let (before, _) = line.split_once(formula).expect("the formula's start");
        assert!(
            before.ends_with('m') && before.contains('\u{1b}'),
            "{line:?}"
        );
    }
}
