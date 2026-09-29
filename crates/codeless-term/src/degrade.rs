//! Style degradation: the one place an abstract [`Style`] is reduced to
//! what the terminal can show.
//!
//! [`degrade`] is pure and deterministic, and nothing else in the
//! program turns a theme style into colours or attributes for the
//! screen. It only reads [`Caps`]; when a later capability query
//! upgrades `Caps`, `degrade` is called with the new value and does not
//! change.
//!
//! # Colour cascade
//!
//! `Rgb` -> `Indexed` (256) -> named (16) -> none, stopping at
//! `caps.color`:
//!
//! * `rgb`: nothing changes.
//! * `256`: `Rgb` becomes `Indexed(n)` with `n` in 16..=255; `Indexed`
//!   and named colours pass.
//! * `16`: `Rgb` and `Indexed` become the nearest named colour; named
//!   colours pass.
//! * `none`: the foreground is dropped. Mono keeps bold, reverse and
//!   underline (and italic and strikethrough where `Caps` allows them).
//!
//! # Palettes and metric
//!
//! The metric is the squared Euclidean distance in RGB; ties go to the
//! lower index. Candidates for 256 are the xterm colour cube, indices
//! 16..=231, whose channel levels are 0, 95, 135, 175, 215, 255 (index
//! `16 + 36r + 6g + b`), and the greyscale ramp, indices 232..=255, with
//! value `8 + 10 * (n - 232)`. Indices 0..=15 are never chosen for
//! `Rgb`, since terminals let users remap them.
//!
//! Candidates for 16 use the xterm default palette (also the value of
//! `Indexed(0..=15)` when degrading further):
//!
//! | index | colour | rgb | index | colour | rgb |
//! |---|---|---|---|---|---|
//! | 0 | black | 0,0,0 | 8 | bright-black | 127,127,127 |
//! | 1 | red | 205,0,0 | 9 | bright-red | 255,0,0 |
//! | 2 | green | 0,205,0 | 10 | bright-green | 0,255,0 |
//! | 3 | yellow | 205,205,0 | 11 | bright-yellow | 255,255,0 |
//! | 4 | blue | 0,0,238 | 12 | bright-blue | 92,92,255 |
//! | 5 | magenta | 205,0,205 | 13 | bright-magenta | 255,0,255 |
//! | 6 | cyan | 0,205,205 | 14 | bright-cyan | 0,255,255 |
//! | 7 | white | 229,229,229 | 15 | bright-white | 255,255,255 |
//!
//! Worked example, `#fa820a` = `Rgb(250, 130, 10)`. The nearest cube
//! level per channel is 255, 135 and 0, so the cube candidate is index
//! `16 + 36*5 + 6*2 + 0 = 208` = (255, 135, 0), distance
//! `25 + 25 + 100 = 150`; no grey is closer. So it degrades to
//! `Indexed(208)` at depth 256. At depth 16, yellow (205, 205, 0) is at
//! `2025 + 5625 + 100 = 7750`, bright-yellow at 15750 and red at 17025,
//! so it degrades to `Yellow`.
//!
//! # Attributes
//!
//! * Underline: `Curly` becomes `Single` when `caps.underline` is
//!   `single`, and `None` when it is `none`; `Single` becomes `None`
//!   when it is `none`.
//! * Strikethrough: when `caps.strikethrough` is false the style's flag
//!   is cleared and [`Decoration::Tilde`] is returned; the renderer
//!   wraps the run's text in `~...~`. Those two tilde characters belong
//!   to no source position: they are unmapped cells for the position
//!   map.
//! * Italic: dropped when `caps.italic` is false. The text stays plain;
//!   there is no underline substitute.
//! * Bold and reverse are always kept.
//!
//! # Idempotence
//!
//! `degrade(&degrade(s, c).style, c)` has the same style as
//! `degrade(s, c)` and decoration [`Decoration::None`]: the decoration
//! belongs to the strikethrough that was removed, so a style that has
//! already been degraded has nothing left to decorate.

use codeless_theme::{Color, Style, Underline};

use crate::{Caps, ColorDepth, UnderlineStyle};

/// Text the renderer adds around a run because an attribute could not
/// be drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decoration {
    /// Nothing to add.
    None,
    /// Wrap the run's text in `~...~` (strikethrough fallback). The tildes
    /// are unmapped cells for the position map.
    Tilde,
}

/// A style the terminal can show, and the decoration that stands in for
/// what it cannot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Degraded {
    pub style: Style,
    pub decoration: Decoration,
}

/// Reduces `style` to what `caps` allows. Pure and deterministic; see the
/// module documentation for the rules.
pub fn degrade(style: &Style, caps: &Caps) -> Degraded {
    let underline = match (style.underline, caps.underline) {
        (Underline::Curly, UnderlineStyle::Curly) => Underline::Curly,
        (Underline::Curly | Underline::Single, UnderlineStyle::Curly | UnderlineStyle::Single) => {
            Underline::Single
        }
        _ => Underline::None,
    };
    let tilde = style.strikethrough && !caps.strikethrough;
    Degraded {
        style: Style {
            fg: style.fg.and_then(|c| degrade_color(c, caps.color)),
            bold: style.bold,
            italic: style.italic && caps.italic,
            underline,
            strikethrough: style.strikethrough && caps.strikethrough,
            reverse: style.reverse,
        },
        decoration: if tilde {
            Decoration::Tilde
        } else {
            Decoration::None
        },
    }
}

const NAMED: [Color; 16] = [
    Color::Black,
    Color::Red,
    Color::Green,
    Color::Yellow,
    Color::Blue,
    Color::Magenta,
    Color::Cyan,
    Color::White,
    Color::BrightBlack,
    Color::BrightRed,
    Color::BrightGreen,
    Color::BrightYellow,
    Color::BrightBlue,
    Color::BrightMagenta,
    Color::BrightCyan,
    Color::BrightWhite,
];

const ANSI16_RGB: [(u8, u8, u8); 16] = [
    (0, 0, 0),
    (205, 0, 0),
    (0, 205, 0),
    (205, 205, 0),
    (0, 0, 238),
    (205, 0, 205),
    (0, 205, 205),
    (229, 229, 229),
    (127, 127, 127),
    (255, 0, 0),
    (0, 255, 0),
    (255, 255, 0),
    (92, 92, 255),
    (255, 0, 255),
    (0, 255, 255),
    (255, 255, 255),
];

const CUBE_LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];

fn degrade_color(color: Color, depth: ColorDepth) -> Option<Color> {
    match depth {
        ColorDepth::None => None,
        ColorDepth::Rgb => Some(color),
        ColorDepth::Ansi256 => Some(match color {
            Color::Rgb(r, g, b) => Color::Indexed(nearest_256(r, g, b)),
            other => other,
        }),
        ColorDepth::Ansi16 => Some(match color {
            Color::Rgb(r, g, b) => nearest_16(r, g, b),
            Color::Indexed(n) => {
                let (r, g, b) = indexed_rgb(n);
                nearest_16(r, g, b)
            }
            named => named,
        }),
    }
}

/// The xterm palette value of index `n`.
fn indexed_rgb(n: u8) -> (u8, u8, u8) {
    match n {
        0..=15 => ANSI16_RGB[usize::from(n)],
        16..=231 => {
            let i = usize::from(n - 16);
            (
                CUBE_LEVELS[i / 36],
                CUBE_LEVELS[i / 6 % 6],
                CUBE_LEVELS[i % 6],
            )
        }
        232..=255 => {
            let v = 8 + 10 * (n - 232);
            (v, v, v)
        }
    }
}

fn distance((r1, g1, b1): (u8, u8, u8), (r2, g2, b2): (u8, u8, u8)) -> u32 {
    let d = |a: u8, b: u8| u32::from(a.abs_diff(b)).pow(2);
    d(r1, r2) + d(g1, g2) + d(b1, b2)
}

fn nearest_256(r: u8, g: u8, b: u8) -> u8 {
    (16..=255u8)
        .min_by_key(|&n| (distance((r, g, b), indexed_rgb(n)), n))
        .unwrap_or(16)
}

fn nearest_16(r: u8, g: u8, b: u8) -> Color {
    let i = (0..16)
        .min_by_key(|&i| (distance((r, g, b), ANSI16_RGB[i]), i))
        .unwrap_or(0);
    NAMED[i]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ColorDepth, UnderlineStyle, detect};
    use codeless_theme::{Color, Underline};
    use proptest::prelude::*;

    fn caps(color: ColorDepth, italic: bool, underline: UnderlineStyle, strike: bool) -> Caps {
        let mut c = detect(&|_| None, &Default::default());
        c.caps.color = color;
        c.caps.italic = italic;
        c.caps.underline = underline;
        c.caps.strikethrough = strike;
        c.caps
    }

    fn fg(c: Color) -> Style {
        Style {
            fg: Some(c),
            ..Style::default()
        }
    }

    fn full(color: ColorDepth) -> Caps {
        caps(color, true, UnderlineStyle::Curly, true)
    }

    #[test]
    fn rgb_degrades_to_the_exact_256_index() {
        let d = degrade(&fg(Color::Rgb(250, 130, 10)), &full(ColorDepth::Ansi256));
        assert_eq!(d.style.fg, Some(Color::Indexed(208)));
        assert_eq!(d.decoration, Decoration::None);
    }

    #[test]
    fn same_rgb_degrades_to_the_exact_16_colour() {
        let d = degrade(&fg(Color::Rgb(250, 130, 10)), &full(ColorDepth::Ansi16));
        assert_eq!(d.style.fg, Some(Color::Yellow));
    }

    #[test]
    fn rgb_passes_at_rgb_depth() {
        let s = fg(Color::Rgb(250, 130, 10));
        assert_eq!(degrade(&s, &full(ColorDepth::Rgb)).style, s);
    }

    #[test]
    fn cube_and_grey_endpoints() {
        let c = full(ColorDepth::Ansi256);
        let idx = |r, g, b| degrade(&fg(Color::Rgb(r, g, b)), &c).style.fg;
        assert_eq!(idx(0, 0, 0), Some(Color::Indexed(16)));
        assert_eq!(idx(255, 255, 255), Some(Color::Indexed(231)));
        assert_eq!(idx(95, 135, 175), Some(Color::Indexed(67)));
        assert_eq!(idx(128, 128, 128), Some(Color::Indexed(244)));
        assert_eq!(idx(238, 238, 238), Some(Color::Indexed(255)));
    }

    #[test]
    fn indexed_degrades_to_16_via_its_palette_value() {
        let c = full(ColorDepth::Ansi16);
        let f = |n| degrade(&fg(Color::Indexed(n)), &c).style.fg;
        assert_eq!(f(9), Some(Color::BrightRed));
        assert_eq!(f(196), Some(Color::BrightRed));
        assert_eq!(f(21), Some(Color::Blue));
        assert_eq!(f(232), Some(Color::Black));
        assert_eq!(f(255), Some(Color::White));
    }

    #[test]
    fn indexed_passes_at_256() {
        let s = fg(Color::Indexed(33));
        assert_eq!(degrade(&s, &full(ColorDepth::Ansi256)).style, s);
    }

    #[test]
    fn named_colours_pass_unchanged_down_to_16() {
        let s = fg(Color::BrightMagenta);
        for d in [ColorDepth::Rgb, ColorDepth::Ansi256, ColorDepth::Ansi16] {
            assert_eq!(degrade(&s, &full(d)).style, s);
        }
    }

    #[test]
    fn colour_none_drops_fg_and_keeps_bold_and_underline() {
        let s = Style {
            fg: Some(Color::Red),
            bold: true,
            underline: Underline::Single,
            ..Style::default()
        };
        let d = degrade(&s, &full(ColorDepth::None));
        assert_eq!(d.style.fg, None);
        assert!(d.style.bold);
        assert_eq!(d.style.underline, Underline::Single);
    }

    #[test]
    fn undercurl_degrades_to_underline() {
        let s = Style {
            underline: Underline::Curly,
            ..Style::default()
        };
        let c = caps(ColorDepth::Rgb, true, UnderlineStyle::Single, true);
        assert_eq!(degrade(&s, &c).style.underline, Underline::Single);
        let c = caps(ColorDepth::Rgb, true, UnderlineStyle::None, true);
        assert_eq!(degrade(&s, &c).style.underline, Underline::None);
        assert_eq!(
            degrade(&s, &full(ColorDepth::Rgb)).style.underline,
            Underline::Curly
        );
    }

    #[test]
    fn single_underline_is_kept_when_caps_have_curly_and_dropped_at_none() {
        let s = Style {
            underline: Underline::Single,
            ..Style::default()
        };
        assert_eq!(
            degrade(&s, &full(ColorDepth::Rgb)).style.underline,
            Underline::Single
        );
        let c = caps(ColorDepth::Rgb, true, UnderlineStyle::None, true);
        assert_eq!(degrade(&s, &c).style.underline, Underline::None);
    }

    #[test]
    fn strikethrough_degrades_to_tilde_decoration() {
        let s = Style {
            strikethrough: true,
            ..Style::default()
        };
        let c = caps(ColorDepth::Rgb, true, UnderlineStyle::Curly, false);
        let d = degrade(&s, &c);
        assert!(!d.style.strikethrough);
        assert_eq!(d.decoration, Decoration::Tilde);
        let d = degrade(&s, &full(ColorDepth::Rgb));
        assert!(d.style.strikethrough);
        assert_eq!(d.decoration, Decoration::None);
    }

    #[test]
    fn italic_is_dropped_when_caps_lack_it() {
        let s = Style {
            italic: true,
            ..Style::default()
        };
        let c = caps(ColorDepth::Rgb, false, UnderlineStyle::Curly, true);
        assert!(!degrade(&s, &c).style.italic);
        assert!(degrade(&s, &full(ColorDepth::Rgb)).style.italic);
    }

    #[test]
    fn reverse_is_kept_at_every_capability_level_mono_included() {
        let s = Style {
            reverse: true,
            ..Style::default()
        };
        for depth in [
            ColorDepth::None,
            ColorDepth::Ansi16,
            ColorDepth::Ansi256,
            ColorDepth::Rgb,
        ] {
            let c = caps(depth, false, UnderlineStyle::None, false);
            assert!(degrade(&s, &c).style.reverse, "{depth:?}");
        }
    }

    #[test]
    fn a_second_pass_finds_nothing_left_to_decorate() {
        let s = Style {
            strikethrough: true,
            ..Style::default()
        };
        let c = caps(ColorDepth::Rgb, true, UnderlineStyle::Curly, false);
        let once = degrade(&s, &c);
        let twice = degrade(&once.style, &c);
        assert_eq!(twice.style, once.style);
        assert_eq!(twice.decoration, Decoration::None);
    }

    fn any_color() -> impl Strategy<Value = Option<Color>> {
        prop_oneof![
            Just(None),
            (0usize..16).prop_map(|i| Some(NAMED[i])),
            any::<u8>().prop_map(|n| Some(Color::Indexed(n))),
            (any::<u8>(), any::<u8>(), any::<u8>()).prop_map(|(r, g, b)| Some(Color::Rgb(r, g, b))),
        ]
    }

    fn any_style() -> impl Strategy<Value = Style> {
        (
            any_color(),
            any::<bool>(),
            any::<bool>(),
            prop_oneof![
                Just(Underline::None),
                Just(Underline::Single),
                Just(Underline::Curly)
            ],
            any::<bool>(),
            any::<bool>(),
        )
            .prop_map(
                |(fg, bold, italic, underline, strikethrough, reverse)| Style {
                    fg,
                    bold,
                    italic,
                    underline,
                    strikethrough,
                    reverse,
                },
            )
    }

    fn any_caps() -> impl Strategy<Value = Caps> {
        (
            prop_oneof![
                Just(ColorDepth::None),
                Just(ColorDepth::Ansi16),
                Just(ColorDepth::Ansi256),
                Just(ColorDepth::Rgb)
            ],
            any::<bool>(),
            prop_oneof![
                Just(UnderlineStyle::None),
                Just(UnderlineStyle::Single),
                Just(UnderlineStyle::Curly)
            ],
            any::<bool>(),
        )
            .prop_map(|(c, i, u, s)| caps(c, i, u, s))
    }

    proptest! {
        #[test]
        fn degrading_is_idempotent(s in any_style(), c in any_caps()) {
            let once = degrade(&s, &c);
            let twice = degrade(&once.style, &c);
            prop_assert_eq!(twice.style, once.style);
            prop_assert_eq!(twice.decoration, Decoration::None);
        }

        #[test]
        fn degraded_style_never_exceeds_caps(s in any_style(), c in any_caps()) {
            let d = degrade(&s, &c);
            match d.style.fg {
                None => {}
                Some(Color::Rgb(..)) => prop_assert_eq!(c.color, ColorDepth::Rgb),
                Some(Color::Indexed(_)) => {
                    prop_assert!(matches!(c.color, ColorDepth::Rgb | ColorDepth::Ansi256));
                }
                Some(_) => prop_assert_ne!(c.color, ColorDepth::None),
            }
            if c.color == ColorDepth::None {
                prop_assert_eq!(d.style.fg, None);
            }
            prop_assert!(!d.style.italic || c.italic);
            prop_assert!(!d.style.strikethrough || c.strikethrough);
            prop_assert_eq!(d.decoration == Decoration::Tilde, s.strikethrough && !c.strikethrough);
            match d.style.underline {
                Underline::None => {}
                Underline::Single => prop_assert_ne!(c.underline, UnderlineStyle::None),
                Underline::Curly => prop_assert_eq!(c.underline, UnderlineStyle::Curly),
            }
            prop_assert_eq!(d.style.bold, s.bold);
        }
    }
}
