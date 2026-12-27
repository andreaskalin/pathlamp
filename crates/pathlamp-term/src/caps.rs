//! What the terminal can do, worked out from the environment and from
//! user overrides. Pure: the caller reads the environment and passes a
//! lookup function in, so nothing here touches `std::env`.
//!
//! Fill order (research `terminal-compatibility.md`, section 5): user
//! override, then environment, then a conservative default. Terminal
//! queries ([`crate::query`]) upgrade the same [`Caps`] later; nothing
//! here assumes they exist.

use std::str::FromStr;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::query::{QueryReport, QueryState};

/// How many colours the terminal shows. There is no separate mono
/// level: a terminal with no colour, and one whose colour we cannot
/// vouch for, both resolve to `none` or `16` and degradation treats
/// `none` as mono.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum ColorDepth {
    #[serde(rename = "none")]
    None,
    #[serde(rename = "16")]
    Ansi16,
    #[serde(rename = "256")]
    Ansi256,
    #[serde(rename = "rgb")]
    Rgb,
}

impl FromStr for ColorDepth {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        match text {
            "none" => Ok(ColorDepth::None),
            "16" => Ok(ColorDepth::Ansi16),
            "256" => Ok(ColorDepth::Ansi256),
            "rgb" => Ok(ColorDepth::Rgb),
            other => Err(format!(
                "`{other}` is not a colour depth: use none, 16, 256 or rgb"
            )),
        }
    }
}

/// When output is coloured, and at what depth: the global `--color`
/// flag (decision P41).
///
/// * `auto`: colour only when the output is a terminal, at the detected
///   depth.
/// * `always`: colour even when the output is not a terminal, at the
///   detected depth but at least `16`, so it beats `NO_COLOR` and a
///   monochrome `TERM`.
/// * `never`: no escape sequences at all.
/// * a depth (`none`, `16`, `256`, `rgb`): `always` at that depth;
///   `none` keeps bold, underline and the other attributes.
///
/// In the viewer `always` is the detected depth and `never` is `none`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ColorMode {
    #[default]
    Auto,
    Always,
    Never,
    Depth(ColorDepth),
}

impl FromStr for ColorMode {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        match text {
            "auto" => Ok(ColorMode::Auto),
            "always" => Ok(ColorMode::Always),
            "never" => Ok(ColorMode::Never),
            other => other.parse().map(ColorMode::Depth).map_err(|_| {
                format!(
                    "`{other}` is not a colour mode: use auto, always, never, none, 16, 256 or rgb"
                )
            }),
        }
    }
}

impl ColorMode {
    /// The colour depth this mode overrides in [`Caps`]: the depth of a
    /// depth value, `none` for `never`, nothing for `auto` and `always`.
    pub fn depth_override(self) -> Option<ColorDepth> {
        match self {
            ColorMode::Auto | ColorMode::Always => None,
            ColorMode::Never => Some(ColorDepth::None),
            ColorMode::Depth(depth) => Some(depth),
        }
    }

    /// The depth output is coloured at, given the `detected` depth and
    /// whether the output is a `terminal`; `None` when it gets no escape
    /// sequences at all.
    pub fn output_depth(self, detected: ColorDepth, terminal: bool) -> Option<ColorDepth> {
        match self {
            ColorMode::Auto => terminal.then_some(detected),
            ColorMode::Always if detected == ColorDepth::None => Some(ColorDepth::Ansi16),
            ColorMode::Always => Some(detected),
            ColorMode::Never => None,
            ColorMode::Depth(depth) => Some(depth),
        }
    }
}

/// The best underline the terminal draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum UnderlineStyle {
    None,
    Single,
    Curly,
}

/// How much Unicode the terminal is trusted with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Unicode {
    /// Stay within ASCII.
    Ascii,
    /// UTF-8 text, one cell per scalar value as `unicode-width` says.
    Utf8,
}

/// Which characters frames, rules and markers are drawn with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum GlyphSet {
    /// Full box-drawing and decorative characters.
    Unicode,
    /// A reduced set that terminals outside the console and DEC family
    /// draw. Never chosen automatically.
    Basic,
    /// 7-bit characters only: `-`, `|`, `+`, `*`.
    Ascii,
}

impl FromStr for GlyphSet {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        match text {
            "unicode" => Ok(GlyphSet::Unicode),
            "basic" => Ok(GlyphSet::Basic),
            "ascii" => Ok(GlyphSet::Ascii),
            other => Err(format!(
                "`{other}` is not a glyph set: use unicode, basic or ascii"
            )),
        }
    }
}

/// Whether the terminal's default background is light or dark.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Background {
    Dark,
    Light,
}

impl FromStr for Background {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        match text {
            "dark" => Ok(Background::Dark),
            "light" => Ok(Background::Light),
            other => Err(format!("`{other}` is not a background: use light or dark")),
        }
    }
}

/// The keyboard protocol in use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum KeyboardProtocol {
    Legacy,
    Kitty,
}

/// A terminal multiplexer between pathlamp and the real terminal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Multiplexer {
    None,
    Tmux,
    Zellij,
}

/// The protocol pictures are shown with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Images {
    /// No pictures.
    None,
    /// The kitty graphics protocol.
    Kitty,
}

/// The size of a cell in pixels; neither side is zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CellSize {
    pub width: u16,
    pub height: u16,
}

impl CellSize {
    /// This size, unless a side is zero: it is none then.
    pub(crate) fn checked(self) -> Option<CellSize> {
        (self.width > 0 && self.height > 0).then_some(self)
    }
}

/// What the terminal can do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Caps {
    /// Colour depth: `none`, `16`, `256` or `rgb`.
    pub color: ColorDepth,
    /// Italic text.
    pub italic: bool,
    /// The best underline: `none`, `single` or `curly`.
    pub underline: UnderlineStyle,
    /// Strikethrough text.
    pub strikethrough: bool,
    /// Mouse reporting.
    pub mouse: bool,
    /// The alternate screen.
    pub alternate_screen: bool,
    /// Bracketed paste.
    pub bracketed_paste: bool,
    /// Writing the clipboard with OSC 52.
    pub osc52: bool,
    /// Hyperlinks with OSC 8.
    pub osc8: bool,
    /// How much Unicode to use: `ascii` or `utf8`.
    pub unicode: Unicode,
    /// The keyboard protocol: `legacy` or `kitty`.
    pub keyboard: KeyboardProtocol,
    /// Synchronised output (mode 2026).
    pub synchronized_output: bool,
    /// The multiplexer detected in the environment.
    pub multiplexer: Multiplexer,
    /// The raw locale string: `LC_ALL`, else `LC_CTYPE`, else `LANG`;
    /// empty when none is set.
    pub locale: String,
    /// The glyph set: `unicode`, `basic` or `ascii`.
    pub glyphs: GlyphSet,
    /// The terminal's default background: `dark` or `light`. Only a
    /// query (OSC 11) or an override shows `light`; its source is
    /// `default` when nothing did, and the background is taken as dark.
    pub background: Background,
    /// The window title (OSC 2) and xterm's title stack.
    pub title: bool,
    /// Pictures: `none` or `kitty`. Only the terminal's replies or an
    /// override show `kitty`.
    pub images: Images,
    /// The size of a cell in pixels, from the terminal's reply or an
    /// override; null when it is not known.
    pub cell_size: Option<CellSize>,
}

impl Caps {
    /// The size of a cell in a terminal that shows pictures; `None` in one
    /// that does not, or that has not said how large a cell is.
    pub fn picture_cell(&self) -> Option<CellSize> {
        let shows_pictures = self.images == Images::Kitty;
        self.cell_size
            .filter(|_| shows_pictures)
            .and_then(CellSize::checked)
    }
}

/// Where a field's value came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    /// The user asked for it (CLI flag or config).
    Override,
    /// An environment variable decided it.
    Env,
    /// The terminal's reply to a query decided it.
    Query,
    /// Nothing decided it; the conservative default.
    Default,
}

/// The [`Source`] of every [`Caps`] field, under the same names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Sources {
    pub color: Source,
    pub italic: Source,
    pub underline: Source,
    pub strikethrough: Source,
    pub mouse: Source,
    pub alternate_screen: Source,
    pub bracketed_paste: Source,
    pub osc52: Source,
    pub osc8: Source,
    pub unicode: Source,
    pub keyboard: Source,
    pub synchronized_output: Source,
    pub multiplexer: Source,
    pub locale: Source,
    pub glyphs: Source,
    pub background: Source,
    pub title: Source,
    pub images: Source,
    pub cell_size: Source,
}

/// The capabilities, where each value came from, and what the
/// terminal answered to the queries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CapsReport {
    pub caps: Caps,
    pub sources: Sources,
    pub query: QueryReport,
    /// Whether the environment leaves room for a VTE terminal: a plain
    /// xterm outside a multiplexer. Only there does the reply to
    /// XTVERSION count as VTE's. Not part of what is reported.
    #[serde(skip)]
    pub(crate) may_be_vte: bool,
    /// Whether the terminal may be asked about pictures: not tmux or GNU
    /// screen, which take a graphics sequence for a title. Not part of
    /// what is reported.
    #[serde(skip)]
    pub(crate) may_ask_pictures: bool,
}

impl CapsReport {
    /// Whether `osc52` is false because the terminal is VTE, which reads
    /// the sequence and drops it, as `VTE_VERSION` or its reply told. A
    /// plain xterm has no other ground for such a `false`.
    pub fn vte_drops_osc52(&self) -> bool {
        !self.caps.osc52
            && match self.sources.osc52 {
                Source::Query => true,
                Source::Env => self.may_be_vte,
                Source::Override | Source::Default => false,
            }
    }
}

/// User overrides, one optional value per field.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Overrides {
    pub color: Option<ColorDepth>,
    pub italic: Option<bool>,
    pub underline: Option<UnderlineStyle>,
    pub strikethrough: Option<bool>,
    pub mouse: Option<bool>,
    pub alternate_screen: Option<bool>,
    pub bracketed_paste: Option<bool>,
    pub osc52: Option<bool>,
    pub osc8: Option<bool>,
    pub unicode: Option<Unicode>,
    pub keyboard: Option<KeyboardProtocol>,
    pub synchronized_output: Option<bool>,
    pub multiplexer: Option<Multiplexer>,
    pub locale: Option<String>,
    pub glyphs: Option<GlyphSet>,
    pub background: Option<Background>,
    pub title: Option<bool>,
    pub images: Option<Images>,
    pub cell_size: Option<CellSize>,
}

/// Works out the capabilities. `env` looks a variable up; an empty
/// value counts as unset, except that `NO_COLOR` is what
/// <https://no-color.org> says: present and non-empty.
///
/// Rules, each field: an override wins; else what the environment
/// decides (source `env`); else a conservative default (`false`,
/// `none`, `legacy`, `ascii`; colour `16`).
///
/// * Colour: research section 5, steps 1-4 and 6-8 (5 is the queries).
///   `NO_COLOR` -> none; `COLORTERM` `truecolor`/`24bit` -> rgb; the
///   `TERM` allow-list (`xterm-kitty`, `*-direct`, `alacritty*`,
///   `wezterm*`, `foot*`, `xterm-ghostty`) -> rgb, so a missing
///   `COLORTERM` (et and ssh do not forward it, section 0) still gives
///   rgb; `*256color` -> 256; `linux` and `ansi` -> 16; `vt<digit>*`
///   (monochrome) and `dumb` -> none. The order is the research's, so
///   `COLORTERM=truecolor` beats `TERM=dumb` for colour only.
/// * Everything else comes from a class of `TERM`. `dumb`: nothing is
///   supported. The console (`linux`, `ansi`, `vt<digit>*`): no mouse,
///   alternate screen, bracketed paste, OSC 52 or OSC 8 (so a copy can
///   tell a terminal known to lack OSC 52 from one nobody vouched for,
///   whose `false` is the default). Modern (the allow-list without
///   `*-direct`): italic, strikethrough, curly underline, OSC 8, OSC 52,
///   synchronised output and the xterm trio (section 0: what kitty
///   passes end to end). Any other set `TERM` is xterm-like: mouse,
///   alternate screen, bracketed paste and single underline, and no
///   more until a query says so. `TERM` unset: nothing is assumed.
/// * VTE (Ptyxis, GNOME Terminal and others) calls itself a plain xterm:
///   `VTE_VERSION` from 5200 (0.52.0) on adds italic, strikethrough,
///   curly underline and OSC 8 to a `TERM` of `xterm` or `xterm-*` that
///   is not in the allow-list. The variable leaks into what a shell there
///   starts, so it does not count under a multiplexer, screen (`STY`)
///   among them.
/// * VTE of any version reads OSC 52 and does nothing with it: where the
///   variable counts, `osc52` is `false` from `env`, a known lack and not
///   the default. A reply that names another terminal takes that back
///   ([`crate::query`]).
/// * Title: the window title (OSC 2) and xterm's title stack; claimed by
///   xterm-like and modern terminals and by the multiplexers, not by the
///   console class (`linux`, `ansi`, `vt*`) or `dumb`, nor assumed
///   without `TERM`.
/// * Multiplexer: `TMUX` or `ZELLIJ` set. Under tmux, curly underline
///   (needs `Smulx`), OSC 8 (tmux >= 3.2), OSC 52 (needs
///   `set-clipboard`) and synchronised output are held back (section 5).
/// * Unicode: the locale (`LC_ALL`, `LC_CTYPE`, `LANG`, first non-empty)
///   with a `UTF-8` or `utf8` charset gives `utf8`, any other locale
///   `ascii`.
/// * Glyphs: `TERM` `linux`, `dumb` or `vt<digit>*` gives `ascii`, and
///   so does a locale without a UTF-8 charset; any other locale gives
///   `unicode`; with neither, `ascii`. `basic` only by override.
/// * Background: the override, else `dark` (source `default`); only the
///   OSC 11 reply ([`crate::query`]) can show a light one.
/// * Pictures and the size of a cell: the override, else none; only the
///   replies to the queries can show them, and tmux and GNU screen
///   (`TMUX` or `STY` set, or a `TERM` of `tmux*` or `screen*`) are
///   not asked.
/// * Keyboard: always `legacy` from the environment; only a query can
///   show the kitty protocol works (zellij offers flag 1 only, tmux
///   none).
///
/// `vt_console` says whether this process has a console that processes
/// virtual terminal sequences, which is asked of the platform
/// (`pathlamp_platform::tty::vt_console`): a Windows console, which says
/// nothing of itself in the environment. It counts only while `TERM` is
/// unset, and then gives what an xterm-like `TERM` gives, `rgb` unless
/// `NO_COLOR` or `COLORTERM` decides the colour, and `utf8` and
/// `unicode` unless a locale decides them. `WT_SESSION`, Windows
/// Terminal's own variable, adds what every version of the last years
/// draws: italic, strikethrough and OSC 8. The variable leaks into WSL,
/// where there is no such console, so it does not count alone.
pub fn detect_on(
    env: &impl Fn(&str) -> Option<String>,
    overrides: &Overrides,
    vt_console: bool,
) -> CapsReport {
    let var = |name: &str| env(name).filter(|value| !value.is_empty());
    let term = var("TERM");
    let term = term.as_deref();
    let multiplexer = if var("TMUX").is_some() {
        Some(Multiplexer::Tmux)
    } else if var("ZELLIJ").is_some() {
        Some(Multiplexer::Zellij)
    } else {
        None
    };
    let locale = ["LC_ALL", "LC_CTYPE", "LANG"].into_iter().find_map(var);
    let may_be_vte =
        multiplexer.is_none() && var("STY").is_none() && term.is_some_and(is_plain_xterm);
    let may_ask_pictures = multiplexer != Some(Multiplexer::Tmux)
        && var("STY").is_none()
        && !term.is_some_and(is_tmux_or_screen);
    let vte = may_be_vte && var("VTE_VERSION").is_some_and(|version| is_capable_vte(&version));
    let vt_console = vt_console && term.is_none();
    let mut rules = if vt_console {
        Rules::for_vt_console(var("WT_SESSION").is_some())
    } else {
        Rules::for_term(term, multiplexer == Some(Multiplexer::Tmux), vte)
    };
    // VTE of any version reads OSC 52 and drops it.
    if may_be_vte && var("VTE_VERSION").is_some_and(|version| vte_number(&version).is_some()) {
        rules.osc52 = Some(false);
    }

    let (color, color_source) = pick(
        overrides.color,
        color_from_env(&var, term).or(vt_console.then_some(ColorDepth::Rgb)),
        ColorDepth::Ansi16,
    );
    let (italic, italic_source) = pick(overrides.italic, rules.italic, false);
    let (underline, underline_source) =
        pick(overrides.underline, rules.underline, UnderlineStyle::None);
    let (strikethrough, strikethrough_source) =
        pick(overrides.strikethrough, rules.strikethrough, false);
    let (mouse, mouse_source) = pick(overrides.mouse, rules.mouse, false);
    let (alternate_screen, alternate_screen_source) =
        pick(overrides.alternate_screen, rules.alternate_screen, false);
    let (bracketed_paste, bracketed_paste_source) =
        pick(overrides.bracketed_paste, rules.bracketed_paste, false);
    let (osc52, osc52_source) = pick(overrides.osc52, rules.osc52, false);
    let (osc8, osc8_source) = pick(overrides.osc8, rules.osc8, false);
    let utf8 = locale
        .as_deref()
        .map(is_utf8)
        .or(vt_console.then_some(true));
    let (unicode, unicode_source) = pick(
        overrides.unicode,
        utf8.map(|utf8| if utf8 { Unicode::Utf8 } else { Unicode::Ascii }),
        Unicode::Ascii,
    );
    let console = term.is_some_and(|t| t == "linux" || t == "dumb" || is_vt(t));
    let (glyphs, glyphs_source) = pick(
        overrides.glyphs,
        if console {
            Some(GlyphSet::Ascii)
        } else {
            utf8.map(|utf8| {
                if utf8 {
                    GlyphSet::Unicode
                } else {
                    GlyphSet::Ascii
                }
            })
        },
        GlyphSet::Ascii,
    );
    let (keyboard, keyboard_source) = pick(overrides.keyboard, None, KeyboardProtocol::Legacy);
    let (synchronized_output, synchronized_output_source) = pick(
        overrides.synchronized_output,
        rules.synchronized_output,
        false,
    );
    let (multiplexer, multiplexer_source) =
        pick(overrides.multiplexer, multiplexer, Multiplexer::None);
    let (locale, locale_source) = pick(overrides.locale.clone(), locale, String::new());
    let (background, background_source) = pick(overrides.background, None, Background::Dark);
    let (title, title_source) = pick(overrides.title, rules.title, false);
    let (images, images_source) = pick(overrides.images, None, Images::None);
    let (cell_size, cell_size_source) = pick(
        overrides.cell_size.and_then(CellSize::checked).map(Some),
        None,
        None,
    );

    CapsReport {
        caps: Caps {
            color,
            italic,
            underline,
            strikethrough,
            mouse,
            alternate_screen,
            bracketed_paste,
            osc52,
            osc8,
            unicode,
            keyboard,
            synchronized_output,
            multiplexer,
            locale,
            glyphs,
            background,
            title,
            images,
            cell_size,
        },
        sources: Sources {
            color: color_source,
            italic: italic_source,
            underline: underline_source,
            strikethrough: strikethrough_source,
            mouse: mouse_source,
            alternate_screen: alternate_screen_source,
            bracketed_paste: bracketed_paste_source,
            osc52: osc52_source,
            osc8: osc8_source,
            unicode: unicode_source,
            keyboard: keyboard_source,
            synchronized_output: synchronized_output_source,
            multiplexer: multiplexer_source,
            locale: locale_source,
            glyphs: glyphs_source,
            background: background_source,
            title: title_source,
            images: images_source,
            cell_size: cell_size_source,
        },
        query: QueryReport::empty(QueryState::None),
        may_be_vte,
        may_ask_pictures,
    }
}

/// [`detect_on`] without such a console.
pub fn detect(env: &impl Fn(&str) -> Option<String>, overrides: &Overrides) -> CapsReport {
    detect_on(env, overrides, false)
}

/// Override, else environment, else default, with the source.
fn pick<T>(over: Option<T>, env: Option<T>, default: T) -> (T, Source) {
    match (over, env) {
        (Some(value), _) => (value, Source::Override),
        (None, Some(value)) => (value, Source::Env),
        (None, None) => (default, Source::Default),
    }
}

fn color_from_env(var: &impl Fn(&str) -> Option<String>, term: Option<&str>) -> Option<ColorDepth> {
    if var("NO_COLOR").is_some() {
        return Some(ColorDepth::None);
    }
    if var("COLORTERM").is_some_and(|c| c.contains("truecolor") || c.contains("24bit")) {
        return Some(ColorDepth::Rgb);
    }
    let term = term?;
    if is_rgb_term(term) {
        Some(ColorDepth::Rgb)
    } else if term.contains("256color") {
        Some(ColorDepth::Ansi256)
    } else if term == "linux" || term == "ansi" {
        Some(ColorDepth::Ansi16)
    } else if is_vt(term) || term == "dumb" {
        Some(ColorDepth::None)
    } else {
        None
    }
}

fn is_modern(term: &str) -> bool {
    term == "xterm-kitty"
        || term == "xterm-ghostty"
        || ["alacritty", "wezterm", "foot"]
            .iter()
            .any(|prefix| term.starts_with(prefix))
}

/// `xterm` or `xterm-*`, and not a terminal known by its own name.
fn is_plain_xterm(term: &str) -> bool {
    (term == "xterm" || term.starts_with("xterm-")) && !is_modern(term)
}

/// `tmux*` or `screen*`: the names tmux and GNU screen go by, over ssh
/// as well, where `TMUX` is not passed on.
fn is_tmux_or_screen(term: &str) -> bool {
    term.starts_with("tmux") || term.starts_with("screen")
}

/// The version of VTE that `version` names, as `VTE_VERSION` and the
/// reply to XTVERSION have it (major times 10000, minor times 100 and
/// micro). Anything but digits is no version, and neither is 0.
pub(crate) fn vte_number(version: &str) -> Option<u32> {
    let digits = version.bytes().all(|byte| byte.is_ascii_digit());
    version.parse().ok().filter(|number| digits && *number > 0)
}

/// Whether `version` is VTE 0.52.0 or later: from there on VTE draws
/// italics, strikethrough, curly underlines and OSC 8 links.
pub(crate) fn is_capable_vte(version: &str) -> bool {
    vte_number(version).is_some_and(|number| number >= 5200)
}

fn is_rgb_term(term: &str) -> bool {
    is_modern(term) || term.ends_with("-direct")
}

/// `vt100`, `vt220`, ...: monochrome DEC terminals.
pub(crate) fn is_vt(term: &str) -> bool {
    term.strip_prefix("vt")
        .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
}

/// A UTF-8 charset in a locale such as `en_US.UTF-8@euro`.
fn is_utf8(locale: &str) -> bool {
    let charset = locale.split_once('.').map_or("", |(_, rest)| rest);
    let charset = charset.split('@').next().unwrap_or("").to_ascii_lowercase();
    charset == "utf-8" || charset == "utf8"
}

/// What the class of `TERM` decides for the non-colour fields; `None`
/// leaves a field to the default.
#[derive(Default)]
struct Rules {
    italic: Option<bool>,
    underline: Option<UnderlineStyle>,
    strikethrough: Option<bool>,
    mouse: Option<bool>,
    alternate_screen: Option<bool>,
    bracketed_paste: Option<bool>,
    osc52: Option<bool>,
    osc8: Option<bool>,
    synchronized_output: Option<bool>,
    title: Option<bool>,
}

impl Rules {
    /// What every xterm-like terminal has.
    fn xterm() -> Rules {
        Rules {
            underline: Some(UnderlineStyle::Single),
            mouse: Some(true),
            alternate_screen: Some(true),
            bracketed_paste: Some(true),
            title: Some(true),
            ..Rules::default()
        }
    }

    /// A Windows console that processes virtual terminal sequences;
    /// `windows_terminal` when it is known to be Windows Terminal's.
    fn for_vt_console(windows_terminal: bool) -> Rules {
        let known = windows_terminal.then_some(true);
        Rules {
            italic: known,
            strikethrough: known,
            osc8: known,
            ..Rules::xterm()
        }
    }

    fn for_term(term: Option<&str>, tmux: bool, vte: bool) -> Rules {
        let Some(term) = term else {
            return Rules::default();
        };
        if term == "dumb" {
            return Rules {
                italic: Some(false),
                underline: Some(UnderlineStyle::None),
                strikethrough: Some(false),
                mouse: Some(false),
                alternate_screen: Some(false),
                bracketed_paste: Some(false),
                osc52: Some(false),
                osc8: Some(false),
                synchronized_output: Some(false),
                title: Some(false),
            };
        }
        if term == "linux" || term == "ansi" || is_vt(term) {
            return Rules {
                mouse: Some(false),
                alternate_screen: Some(false),
                bracketed_paste: Some(false),
                osc52: Some(false),
                osc8: Some(false),
                title: Some(false),
                ..Rules::default()
            };
        }
        let xterm = Rules::xterm();
        if vte {
            return Rules {
                italic: Some(true),
                underline: Some(UnderlineStyle::Curly),
                strikethrough: Some(true),
                osc8: Some(true),
                ..xterm
            };
        }
        if !is_modern(term) {
            return xterm;
        }
        let modern = Rules {
            italic: Some(true),
            underline: Some(UnderlineStyle::Curly),
            strikethrough: Some(true),
            osc52: Some(true),
            osc8: Some(true),
            synchronized_output: Some(true),
            ..xterm
        };
        if tmux {
            Rules {
                underline: Some(UnderlineStyle::Single),
                osc52: None,
                osc8: None,
                synchronized_output: None,
                ..modern
            }
        } else {
            modern
        }
    }
}
