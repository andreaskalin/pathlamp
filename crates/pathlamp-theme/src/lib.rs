//! Themes: element and token classes mapped to abstract styles. Pure; no
//! colour is resolved against a terminal here, and nothing is read from
//! disk (built-ins are embedded, user files arrive as `&str`).
//!
//! # Styles
//!
//! A [`Style`] is a foreground [`Color`] (16 named ANSI colours or
//! `Rgb`) plus bold, italic, underline (none, single, curly) and
//! strikethrough and reverse (an attribute: the terminal swaps its own
//! colours, so themes still set no background). There is deliberately no background field: colours
//! exist only as foregrounds, and degradation to the terminal happens
//! later, once, in `pathlamp-term`.
//!
//! # Classes
//!
//! Layout puts a dotted class name on every run ([`ELEMENT_CLASSES`]).
//! [`Theme::resolve`] matches exactly, then drops the last `.segment`
//! repeatedly (`heading.1.prefix` -> `heading.1` -> `heading`), then
//! falls back to `text`.
//!
//! # Overlay classes
//!
//! `cursor.line` is not the class of any run: it is an overlay for the
//! run classes of the current line. A client merges its modifiers on
//! top of the style each run resolves to (bold is added, a colour the
//! overlay sets replaces the run's, nothing is taken away), so the
//! current line keeps every colour and modifier of its runs. The
//! built-in themes make it bold and set no colour.
//!
//! # Theme file schema (TOML)
//!
//! ```toml
//! base = "dark"            # optional: "dark" (default) or "light"
//! name = "mine"            # optional
//!
//! [classes."heading.1"]    # one table per class; replaces that class
//! fg = "bright-blue"       # name, or "#rrggbb"
//! bold = true              # bold / italic / strikethrough / reverse: default false
//! underline = "curly"      # "none" (default) | "single" | "curly"
//! ```
//!
//! Colour names: `black red green yellow blue magenta cyan white` and
//! their `bright-` variants. Unknown keys are errors, so `bg` or
//! `background` is rejected, and errors name the offending key. Classes
//! not named keep the base theme's style; new class names may be added.
//!
//! [`adjust_fg_for_background`] (ported from markless) keeps `Rgb`
//! foregrounds readable on a dark or light background. It is not applied
//! by [`Theme::resolve`]; the consumer that knows the background calls
//! it, on `Rgb` colours only, since named colours pass through.

mod adjust;
mod classes;
mod style;
mod theme;

pub use adjust::{BackgroundMode, adjust_fg_for_background};
pub use classes::{ELEMENT_CLASSES, PLAIN_CLASSES};
pub use style::{Color, Style, Underline};
pub use theme::{BUILTIN_THEMES, Theme, ThemeError};
