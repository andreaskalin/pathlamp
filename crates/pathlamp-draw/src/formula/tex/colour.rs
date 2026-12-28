//! Colours of TeX, and how they are written anew: a name, `#rrggbb`, or
//! names that are mixed.

use std::collections::BTreeMap;

use super::number;

/// The ink of the formula, whatever it is: for a colour that nobody knows.
pub(super) const INK: &str = "currentColor";

/// The colours that have a name, which are those of CSS as the library that
/// paints knows them: it paints another name black, and with it no line.
#[rustfmt::skip]
const NAMES: [&str; 147] = [
    "aliceblue", "antiquewhite", "aqua", "aquamarine", "azure", "beige", "bisque", "black",
    "blanchedalmond", "blue", "blueviolet", "brown", "burlywood", "cadetblue", "chartreuse",
    "chocolate", "coral", "cornflowerblue", "cornsilk", "crimson", "cyan", "darkblue",
    "darkcyan", "darkgoldenrod", "darkgray", "darkgreen", "darkgrey", "darkkhaki",
    "darkmagenta", "darkolivegreen", "darkorange", "darkorchid", "darkred", "darksalmon",
    "darkseagreen", "darkslateblue", "darkslategray", "darkslategrey", "darkturquoise",
    "darkviolet", "deeppink", "deepskyblue", "dimgray", "dimgrey", "dodgerblue",
    "firebrick", "floralwhite", "forestgreen", "fuchsia", "gainsboro", "ghostwhite", "gold",
    "goldenrod", "gray", "green", "greenyellow", "grey", "honeydew", "hotpink", "indianred",
    "indigo", "ivory", "khaki", "lavender", "lavenderblush", "lawngreen", "lemonchiffon",
    "lightblue", "lightcoral", "lightcyan", "lightgoldenrodyellow", "lightgray",
    "lightgreen", "lightgrey", "lightpink", "lightsalmon", "lightseagreen", "lightskyblue",
    "lightslategray", "lightslategrey", "lightsteelblue", "lightyellow", "lime",
    "limegreen", "linen", "magenta", "maroon", "mediumaquamarine", "mediumblue",
    "mediumorchid", "mediumpurple", "mediumseagreen", "mediumslateblue",
    "mediumspringgreen", "mediumturquoise", "mediumvioletred", "midnightblue", "mintcream",
    "mistyrose", "moccasin", "navajowhite", "navy", "oldlace", "olive", "olivedrab",
    "orange", "orangered", "orchid", "palegoldenrod", "palegreen", "paleturquoise",
    "palevioletred", "papayawhip", "peachpuff", "peru", "pink", "plum", "powderblue",
    "purple", "red", "rosybrown", "royalblue", "saddlebrown", "salmon", "sandybrown",
    "seagreen", "seashell", "sienna", "silver", "skyblue", "slateblue", "slategray",
    "slategrey", "snow", "springgreen", "steelblue", "tan", "teal", "thistle", "tomato",
    "turquoise", "violet", "wheat", "white", "whitesmoke", "yellow", "yellowgreen",
];

/// The names that can be in a mix: the base colours of xcolor, as the library
/// that sets formulas has them.
const MIXED: [&str; 19] = [
    "red",
    "green",
    "blue",
    "cyan",
    "magenta",
    "yellow",
    "black",
    "white",
    "gray",
    "darkgray",
    "lightgray",
    "brown",
    "lime",
    "olive",
    "orange",
    "pink",
    "purple",
    "teal",
    "violet",
];

/// The colour `value` of `model`, if it is written as one: [`INK`] when nobody
/// knows it. `defined` are those of the formula itself.
pub(super) fn read(
    model: Option<&str>,
    value: &str,
    defined: &BTreeMap<String, String>,
) -> Option<String> {
    match model {
        None | Some("named") => {}
        Some(model) => return numbers(model, value),
    }
    if let Some(defined) = defined.get(value) {
        return Some(defined.clone());
    }
    if let Some(digits) = value.strip_prefix('#') {
        let right = matches!(digits.len(), 3 | 6) && digits.bytes().all(|b| b.is_ascii_hexdigit());
        return right.then(|| value.to_owned());
    }
    let mut parts = value.split('!').enumerate();
    let right = parts.all(|(at, part)| {
        if at % 2 == 0 {
            is_name(part) && (value == part || !defined.contains_key(part))
        } else {
            number::read(part).is_some_and(|share| (0.0..=100.0).contains(&share))
        }
    });
    let known = match value.split_once('!') {
        None => NAMES.iter().any(|name| name.eq_ignore_ascii_case(value)),
        Some(_) => value
            .split('!')
            .step_by(2)
            .all(|part| MIXED.contains(&part)),
    };
    right.then(|| if known { value } else { INK }.to_owned())
}

fn is_name(text: &str) -> bool {
    text.len() < 40
        && text.starts_with(|c: char| c.is_ascii_alphabetic())
        && text.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// The colour that is `value` in numbers, in one of the models of xcolor.
pub(super) fn numbers(model: &str, value: &str) -> Option<String> {
    if model == "HTML" {
        let right = value.len() == 6 && value.bytes().all(|b| b.is_ascii_hexdigit());
        return right.then(|| format!("#{value}"));
    }
    let (count, most) = match model {
        "rgb" => (3, 1.0),
        "RGB" => (3, 255.0),
        "gray" => (1, 1.0),
        "cmyk" => (4, 1.0),
        _ => return None,
    };
    let parts: Option<Vec<f64>> = value
        .split(',')
        .map(|part| number::read(part).filter(|n| (0.0..=most).contains(n)))
        .collect();
    let parts = parts.filter(|parts| parts.len() == count)?;
    let part = |at: usize| match model {
        "gray" => parts[0],
        "cmyk" => 1.0 - (parts[at] + parts[3]).min(1.0),
        _ => parts[at] / most,
    };
    let [red, green, blue] = [0, 1, 2].map(|at| (part(at) * 255.0).round() as u8);
    Some(format!("#{red:02x}{green:02x}{blue:02x}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CellPixels, Ink, PictureLook, formula_bitmap, formula_svg};

    /// The library is asked: one it does not know is black, or as the ink.
    #[test]
    fn every_name_is_painted_in_a_colour_of_its_own() {
        let look = PictureLook {
            cell: CellPixels {
                width: 9,
                height: 17,
            },
            ink: Ink {
                red: 1,
                green: 2,
                blue: 3,
            },
        };
        let square = |colour: &str| {
            let tex = format!(r"\textcolor{{{colour}}}{{\rule{{1em}}{{1em}}}}");
            formula_bitmap(&formula_svg(&tex, true).unwrap(), look, 80).unwrap()
        };
        let (ink, black) = (square(INK), square("#000000"));
        for name in NAMES {
            let painted = square(name);
            assert!(painted != ink, "{name}");
            assert_eq!(painted == black, name == "black", "{name}");
        }
    }

    #[test]
    fn a_mix_is_known_when_the_library_can_mix_all_its_names() {
        let read = |value: &str| read(None, value, &BTreeMap::new());
        for name in MIXED {
            for mix in [format!("{name}!40"), format!("red!40!{name}!5")] {
                assert_eq!(read(&mix), Some(mix.clone()));
                assert!(formula_svg(&format!(r"\color{{{mix}}}x"), true).is_ok());
            }
        }
        for mix in ["navy!40", "red!40!navy", "Red!40", "red!40!blue!5!navy"] {
            assert_eq!(read(mix).as_deref(), Some(INK), "{mix}");
        }
        for wrong in ["red!x", "red!101", "!40", "red!!blue"] {
            assert_eq!(read(wrong), None, "{wrong}");
        }
    }
}
