//! Guard (markdown 6, tex-colours): in a terminal without colours the TeX of
//! formulas has none, and no job is started for them.

mod source_colours_common;

use pathlamp_term::ColorDepth;
use pathlamp_theme::{Style, Underline};
use serde_json::json;
use source_colours_common::*;

const TEXT: &str = "\
start

so $x_1 + \\alpha$ is

> $$
> \\frac{a}{b} = 2
> $$

```math
y^3
```

to [the $z_4$](a.md)

end
";

/// The rows are those of a terminal with colours, and a link is underlined
/// and the cursor's row bold, and that is all.
#[test]
fn without_colours_there_is_no_job_and_nothing_is_painted() {
    let body = |v: &mut Viewer| {
        let rows = v.screen();
        rows[1..rows.len() - 1].to_vec()
    };
    let mut coloured = viewer(TEXT, TALL);
    let mut v = viewer_prepared(&[("doc.md", TEXT)], caps(ColorDepth::None), TALL, |_| {});
    coloured.settle();
    for _ in 0..2 {
        v.settle();
        assert_eq!(body(&mut v), body(&mut coloured));
        let mut linked = 0;
        for drawn in v.cells() {
            let is_linked = drawn.style.underline == Underline::Single;
            linked += usize::from(is_linked);
            let expected = Style {
                bold: drawn.on_cursor,
                underline: drawn.style.underline,
                ..Style::default()
            };
            assert_eq!(drawn.style, expected, "{:?} at {}", drawn.text, drawn.at);
            let link = place_of(TEXT, "[the $z_4$](a.md)");
            assert_eq!(is_linked, link.contains(&drawn.at), "{:?}", drawn.text);
        }
        assert!(linked > 8, "{linked}");
        assert_eq!(v.colourings(), 0, "a job was started");
        for v in [&mut v, &mut coloured] {
            v.ok("view.format", json!({}));
        }
    }
}
