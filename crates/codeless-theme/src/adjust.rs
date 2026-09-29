//! Foreground readability adjustment, ported from markless.

use crate::{Color, Style};

/// Whether the terminal's background is dark or light.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BackgroundMode {
    Dark,
    Light,
}

/// Adjusts a true-colour foreground so it stays readable on `mode`.
///
/// Only `Color::Rgb` is changed; named colours are roles the terminal's
/// palette already keeps readable and pass through. On a dark background
/// the luma is compressed toward 175 at ratio 0.45, so dim colours are
/// boosted and glaring ones tamed; on a light background colours with
/// luma of 155 or more are scaled by 0.42.
///
/// The theme does not apply this itself: a consumer that knows the
/// background (the token themes, `codeless-term`'s degradation) calls it
/// on colours that did not come from the named palette.
// Ported from markless 0.9.29 (`src/highlight/mod.rs`,
// `adjust_fg_for_background`), https://github.com/jvanderberg/markless
//
// MIT License
// Copyright (c) 2026 Josh V
//
// Permission is hereby granted, free of charge, to any person obtaining a
// copy of this software and associated documentation files (the
// "Software"), to deal in the Software without restriction, including
// without limitation the rights to use, copy, modify, merge, publish,
// distribute, sublicense, and/or sell copies of the Software, and to
// permit persons to whom the Software is furnished to do so, subject to
// the following conditions:
//
// The above copyright notice and this permission notice shall be included
// in all copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS
// OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
// MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.
// IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
// CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT,
// TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE
// SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
//
// Changes: operates on `Color` (only `Rgb` is adjusted) instead of
// markless's `InlineColor`.
#[must_use]
pub fn adjust_fg_for_background(color: Color, mode: BackgroundMode) -> Color {
    let Color::Rgb(r, g, b) = color else {
        return color;
    };
    let luma = 0.2126f32.mul_add(
        f32::from(r),
        0.7152f32.mul_add(f32::from(g), 0.0722 * f32::from(b)),
    );
    let scale = match mode {
        BackgroundMode::Dark => {
            if luma < 1.0 {
                return color;
            }
            let center = 175.0;
            let ratio = 0.45;
            (luma - center).mul_add(ratio, center) / luma
        }
        BackgroundMode::Light => {
            if luma < 155.0 {
                return color;
            }
            0.42
        }
    };
    let scaled = |c: u8| (f32::from(c) * scale).round().clamp(0.0, 255.0) as u8;
    Color::Rgb(scaled(r), scaled(g), scaled(b))
}

impl Style {
    /// This style with its foreground passed through
    /// [`adjust_fg_for_background`]; modifiers are untouched.
    #[must_use]
    pub fn adjusted_for(self, mode: BackgroundMode) -> Style {
        Style {
            fg: self.fg.map(|c| adjust_fg_for_background(c, mode)),
            ..self
        }
    }
}
