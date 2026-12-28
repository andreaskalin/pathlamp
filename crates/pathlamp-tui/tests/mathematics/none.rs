//! Where no formula is a picture: its source is shown as ever, no job draws
//! one in vain, and not a byte of the graphics protocol is written.

use pathlamp_term::{Caps, Images};

use crate::common::plain_caps;
use crate::viewer::{SMALL, Setup, TOLD, Viewer, caps};

const TEXT: &str = "\
above

$$
\\frac{a}{b}
$$

> ```math
> \\sqrt{x}
> ```

below $x$ it
";

fn setups() -> Vec<(&'static str, Setup)> {
    let with = |caps: Caps| Setup {
        caps,
        ..Setup::default()
    };
    let mut setups = vec![
        ("no capability", with(plain_caps())),
        (
            "no capability, but a cell size",
            with(Caps {
                images: Images::None,
                ..caps(SMALL)
            }),
        ),
        (
            "no cell size",
            with(Caps {
                cell_size: None,
                ..caps(SMALL)
            }),
        ),
        (
            "view.draw is false",
            Setup {
                draw: false,
                ..Setup::default()
            },
        ),
    ];
    if cfg!(not(feature = "pictures")) {
        setups.push(("a build without pictures", Setup::default()));
    }
    setups
}

#[test]
fn a_formula_that_is_no_picture_is_its_source_and_nothing_is_drawn_or_sent() {
    let expected = [
        "above",
        "",
        "$$ \\frac{a}{b} $$",
        "",
        "│ ┌ math ",
        "│ │ \\sqrt{x}",
        "│ └",
        "",
        "below $x$ it",
    ];
    for (what, setup) in setups() {
        let mut viewer = Viewer::drawn(TEXT, setup.clone());
        // The answers come again, as after a resize.
        viewer.answer(&setup.caps, None);
        viewer.answer(&setup.caps, Some(TOLD));
        viewer.settle();
        let body = viewer.body();
        for (row, begins) in body.iter().zip(expected) {
            assert!(row.starts_with(begins), "{what}: {body:#?}");
        }
        assert_eq!(viewer.drawings(), [], "{what}");
        assert_eq!(viewer.shown(), [], "{what}");
        for redraw in viewer.view.front_end().redraws() {
            let written = [&*redraw.bytes, &*redraw.sent].concat();
            let graphics = written.windows(3).any(|bytes| bytes == b"\x1b_G");
            assert!(!graphics, "{what}");
        }
    }
}
