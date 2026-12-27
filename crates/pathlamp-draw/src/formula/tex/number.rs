//! Numbers and lengths of TeX, and how they are written anew.

use crate::NotDrawn;

/// The units, each in em, as the library has them.
const UNITS: [(&str, f64); 9] = [
    ("em", 1.0),
    ("ex", 0.45),
    ("pt", 0.1),
    ("mu", 1.0 / 18.0),
    ("cm", 2.845),
    ("mm", 0.2845),
    ("in", 7.227),
    ("pc", 1.2),
    ("px", 0.075),
];

/// The longest length, in em. More cannot be drawn, and may cost much.
const MAX_LENGTH: f64 = 1000.0;

/// The number `text` is: a sign, digits, and a point or a comma among them.
pub(super) fn read(text: &str) -> Option<f64> {
    let digits = text.trim().replace(',', ".");
    let unsigned = digits.trim_start_matches(['+', '-']);
    let right = unsigned.bytes().all(|b| b.is_ascii_digit() || b == b'.')
        && digits.len() <= unsigned.len() + 1;
    digits.parse().ok().filter(|n: &f64| right && n.is_finite())
}

/// `number` in one form, with at most five decimals.
pub(super) fn written(number: f64) -> String {
    let text = format!("{number:.5}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    (if text == "-0" { "0" } else { text }).to_owned()
}

/// How many em the length `text` is.
pub(super) fn em(text: &str) -> Result<f64, NotDrawn> {
    let text = text.trim();
    let unit = UNITS.iter().find(|(unit, _)| text.ends_with(unit));
    let (unit, em) = unit.ok_or(NotDrawn::Invalid)?;
    let number = read(&text[..text.len() - unit.len()]).ok_or(NotDrawn::Invalid)?;
    within(number * em)
}

/// `em`, if it is not too long.
pub(super) fn within(em: f64) -> Result<f64, NotDrawn> {
    if em.abs() > MAX_LENGTH {
        return Err(NotDrawn::TooLarge);
    }
    Ok(em)
}

/// The length `text` is, written in em.
pub(super) fn length(text: &str) -> Result<String, NotDrawn> {
    Ok(written(em(text)?) + "em")
}
