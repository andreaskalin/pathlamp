//! Asking the terminal what it can do, and upgrading [`Caps`] with the
//! answers (research `terminal-compatibility.md`, section 0's query
//! strategy).
//!
//! * The first frame renders from the environment and waits for no
//!   reply. The batch goes out once, right before that frame
//!   ([`crate::frame::draw_terminal`] sends it), which erases what a
//!   terminal prints of a query it does not know: Apple's Terminal
//!   prints the `p` of DECRQM, which after a frame, in the bottom right
//!   corner, scrolled the screen by a row. The batch is sent with
//!   every query at once and DA1 last: DA1 is the fence, its reply
//!   says no more replies are coming for the queries before it.
//! * Replies are matched by content, not by the order they were sent
//!   in. A reply nobody asked for, one before the batch went out, and
//!   one after the batch is over are discarded.
//! * Colour queries (OSC 10, 11, 4) are not fenced: through zellij DA1
//!   is answered locally while colour queries go to the host and back
//!   (zellij #5606), so their replies come after DA1's. They stay open
//!   until answered or the deadline.
//! * The deadline (1000 ms by default) ends the batch: whatever did not
//!   reply keeps its value from the environment.
//! * Overrides beat every reply.
//! * What concerns pictures, the graphics query and the cell size, is
//!   not asked in tmux and GNU screen, which take a graphics sequence
//!   for a title. After a resize the cell size alone is asked for again,
//!   before the next frame, where the terminal showed that it has
//!   pictures; that question has a deadline of its own, and says nothing
//!   of the batch. When the terminal is taken over again, after a suspend
//!   or another program, the colours of the text and the background are
//!   asked for with it: they may have been changed meanwhile.
//!
//! What a reply does to [`Caps`] here is only what the reply itself
//! settles: DA1 listing 52 means OSC 52 works, and the DECRQM report
//! for mode 2026 decides synchronised output. An `OK` to the graphics
//! query and the cell size, both before DA1, mean pictures.
//! `VTE(version)` to XTVERSION says what `VTE_VERSION` says to
//! [`crate::detect`], where that variable is missing, as over ssh, and
//! counts only where the variable would: DA1 listing 52 still wins over
//! what it says of OSC 52. A reply naming another terminal takes back
//! what an inherited variable said of OSC 52. Everything else is
//! recorded in the report's [`QueryReport`] for the detections that
//! interpret it (colour depth); the OSC 11 reply decides the
//! background, light or dark. The OSC 10 reply is the colour that
//! formulas are drawn in, so where there are pictures it counts as a
//! change, though no field of `Caps` has it.
//!
//! [`Engine`] is pure: the time is passed in. The process has one
//! engine, behind [`arm`], [`skip`], [`report`], [`answer`] and
//! [`settle`]; the input reader ([`crate::input`]) hands it every reply.

use std::collections::{BTreeMap, VecDeque};
use std::io::{self, Write};
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::caps::{is_capable_vte, vte_number};
use crate::{Background, Caps, CapsReport, CellSize, ColorDepth, Images, Source, UnderlineStyle};

/// The deadline when nothing else is configured.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_millis(1000);

/// How long the colours asked for again are waited for at most, however
/// long the time for answers is: the terminal has pictures and is quick, or
/// it does not tell them.
const COLOUR_PATIENCE: Duration = DEFAULT_TIMEOUT;

/// Which colour a colour query asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorSlot {
    /// The default foreground, OSC 10.
    Foreground,
    /// The default background, OSC 11.
    Background,
    /// A palette entry, OSC 4.
    Palette(u8),
}

/// A colour a terminal reported, scaled to eight bits a channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

/// One query of a batch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Query {
    /// DA1, `CSI c`: always sent, last, as the fence.
    PrimaryAttributes,
    /// DA2, `CSI > c`.
    SecondaryAttributes,
    /// XTVERSION, `CSI > 0 q`.
    Version,
    /// The kitty keyboard flags, `CSI ? u`.
    KittyKeyboard,
    /// DECRQM for a private mode, `CSI ? mode $ p`.
    Mode(u16),
    /// OSC 10, 11 or 4.
    Color(ColorSlot),
    /// The kitty graphics query, `APC G a=q`: whether a picture of one
    /// pixel could be shown. Nothing is.
    Graphics,
    /// The size of a cell in pixels, `CSI 16 t`.
    CellSize,
}

impl Query {
    /// The batch every terminal session sends: DA2, XTVERSION, the
    /// kitty keyboard flags, DECRQM for synchronised output (mode
    /// 2026), the default colours of the background (OSC 11) and of the
    /// text (OSC 10), and for pictures the graphics query and the cell
    /// size. DA1 is added to every batch, so it is not listed.
    pub fn standard() -> Vec<Query> {
        vec![
            Query::SecondaryAttributes,
            Query::Version,
            Query::KittyKeyboard,
            Query::Mode(SYNCHRONIZED_OUTPUT),
            Query::Color(ColorSlot::Background),
            Query::Color(ColorSlot::Foreground),
            Query::Graphics,
            Query::CellSize,
        ]
    }

    fn bytes(self) -> Vec<u8> {
        match self {
            Query::PrimaryAttributes => b"\x1b[c".to_vec(),
            Query::SecondaryAttributes => b"\x1b[>c".to_vec(),
            Query::Version => b"\x1b[>0q".to_vec(),
            Query::KittyKeyboard => b"\x1b[?u".to_vec(),
            Query::Mode(mode) => format!("\x1b[?{mode}$p").into_bytes(),
            Query::Color(ColorSlot::Foreground) => b"\x1b]10;?\x1b\\".to_vec(),
            Query::Color(ColorSlot::Background) => b"\x1b]11;?\x1b\\".to_vec(),
            Query::Color(ColorSlot::Palette(index)) => {
                format!("\x1b]4;{index};?\x1b\\").into_bytes()
            }
            // One pixel of 24 bits: `AAAA` is its three bytes.
            Query::Graphics => {
                format!("\x1b_Gi={GRAPHICS_ID},a=q,t=d,f=24,s=1,v=1;AAAA\x1b\\").into_bytes()
            }
            Query::CellSize => b"\x1b[16t".to_vec(),
        }
    }

    fn is_color(self) -> bool {
        matches!(self, Query::Color(_))
    }

    fn is_about_pictures(self) -> bool {
        matches!(self, Query::Graphics | Query::CellSize)
    }
}

/// A reply from the terminal, as [`crate::input::Decoder`] reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    /// DA1: `CSI ? params c`.
    PrimaryAttributes(Vec<u16>),
    /// DA2: `CSI > params c`.
    SecondaryAttributes(Vec<u16>),
    /// XTVERSION: `DCS > | text ST`, without control characters.
    Version(String),
    /// The kitty keyboard flags: `CSI ? flags u`.
    KittyKeyboard(u16),
    /// DECRPM for a private mode: `CSI ? mode ; setting $ y`. Setting 0
    /// is not recognised, 1 set, 2 reset, 3 permanently set, 4
    /// permanently reset.
    Mode { mode: u16, setting: u16 },
    /// OSC 10, 11 or 4: `OSC slot ; rgb:r/g/b ST`.
    Color { slot: ColorSlot, rgb: Rgb },
    /// A reply to a kitty graphics command, `APC G i=id ; message ST`:
    /// the id the command had, and whether the message is `OK`.
    Graphics { id: u32, ok: bool },
    /// The size of a cell, `CSI 6 ; height ; width t`; `None` for a
    /// size with a zero in it, which is no size.
    CellSize(Option<CellSize>),
}

impl Reply {
    fn answers(&self, query: Query) -> bool {
        match (self, query) {
            (Reply::PrimaryAttributes(_), Query::PrimaryAttributes)
            | (Reply::SecondaryAttributes(_), Query::SecondaryAttributes)
            | (Reply::Version(_), Query::Version)
            | (Reply::KittyKeyboard(_), Query::KittyKeyboard)
            | (Reply::CellSize(_), Query::CellSize) => true,
            (Reply::Mode { mode, .. }, Query::Mode(asked)) => *mode == asked,
            (Reply::Color { slot, .. }, Query::Color(asked)) => *slot == asked,
            (Reply::Graphics { id, .. }, Query::Graphics) => *id == GRAPHICS_ID,
            _ => false,
        }
    }
}

const SYNCHRONIZED_OUTPUT: u16 = 2026;

/// The id of the graphics query: without one there is no reply.
const GRAPHICS_ID: u32 = 31;

/// DA1's attribute for OSC 52 clipboard access.
const DA1_CLIPBOARD: u16 = 52;

/// Where the batch is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum QueryState {
    /// Nothing was asked: there is no terminal to ask.
    None,
    /// Nothing was asked: `--no-query`.
    Skipped,
    /// The batch is out, or about to go out, and not over.
    Pending,
    /// Every query was answered or fenced off by DA1.
    Answered,
    /// The deadline passed with queries unanswered.
    TimedOut,
}

/// What the terminal answered, recorded as it came.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct QueryReport {
    /// Where the batch is: `none`, `skipped`, `pending`, `answered` or
    /// `timed_out`.
    pub state: QueryState,
    /// The DA1 attributes.
    pub primary_attributes: Option<Vec<u16>>,
    /// The DA2 parameters.
    pub secondary_attributes: Option<Vec<u16>>,
    /// The XTVERSION text.
    pub version: Option<String>,
    /// The kitty keyboard flags in effect.
    pub kitty_keyboard: Option<u16>,
    /// The DECRPM setting for each private mode asked about.
    pub modes: BTreeMap<u16, u16>,
    /// The default foreground colour.
    pub foreground: Option<Rgb>,
    /// The default background colour.
    pub background: Option<Rgb>,
    /// Palette entries.
    pub palette: BTreeMap<u8, Rgb>,
}

impl QueryReport {
    /// Nothing asked and nothing answered, for `state`.
    pub fn empty(state: QueryState) -> QueryReport {
        QueryReport {
            state,
            primary_attributes: None,
            secondary_attributes: None,
            version: None,
            kitty_keyboard: None,
            modes: BTreeMap::new(),
            foreground: None,
            background: None,
            palette: BTreeMap::new(),
        }
    }
}

/// One batch and the capabilities it upgrades; see the module
/// documentation.
#[derive(Debug, Clone)]
pub struct Engine {
    report: CapsReport,
    batch: Vec<Query>,
    /// Queries not answered yet; DA1 among them until its reply.
    open: Vec<Query>,
    timeout: Duration,
    sent: Option<Instant>,
    skipped: bool,
    /// The batch's graphics query was answered `OK`.
    graphics_ok: bool,
    /// The batch's cell size came, whether or not an override beats it.
    cell_size_came: bool,
    question: Question,
    colours: Colours,
}

/// The question for the colours when the terminal is taken over again.
#[derive(Debug, Clone, Default)]
struct Colours {
    /// It was, since they were last asked for.
    wanted: bool,
    /// Each that was asked for and has not come, with when it was asked, the
    /// last at the end.
    owed: Vec<(ColorSlot, Instant)>,
}

/// The question for the cell size after a resize.
#[derive(Debug, Clone, Default)]
struct Question {
    /// The terminal was resized since it was last asked.
    wanted: bool,
    /// When it was last asked.
    sent: Option<Instant>,
    /// Whether no reply has come since. The first one ends the waiting,
    /// although it may be to a question before: that one's own may have
    /// been lost, and would be waited for after every question.
    open: bool,
    /// When it was asked each time that no reply has come to: so many may
    /// still come. One that nobody asked for counts for nothing.
    owed: VecDeque<Instant>,
}

impl Colours {
    /// Whether `reply` is for one of those asked for within `timeout`, of
    /// which it takes the first for that colour: of several the last counts.
    fn take(&mut self, reply: &Reply, now: Instant, timeout: Duration) -> bool {
        self.owed.retain(|(_, sent)| now < *sent + timeout);
        let is_for = |(slot, _): &(ColorSlot, Instant)| reply.answers(Query::Color(*slot));
        let asked = self.owed.iter().position(is_for);
        asked.map(|at| self.owed.remove(at)).is_some()
    }
}

impl Engine {
    /// An engine that will ask `queries`, and DA1, once [`send`](Self::send)
    /// is called, and upgrade `report` with the replies that come within
    /// `timeout` of that. The queries about pictures are left out for
    /// tmux and GNU screen.
    pub fn new(report: CapsReport, queries: Vec<Query>, timeout: Duration) -> Engine {
        let mut batch: Vec<Query> = queries
            .into_iter()
            .filter(|query| *query != Query::PrimaryAttributes)
            .filter(|query| report.may_ask_pictures || !query.is_about_pictures())
            .collect();
        batch.push(Query::PrimaryAttributes);
        let mut report = report;
        report.query = QueryReport::empty(QueryState::Pending);
        Engine {
            report,
            open: batch.clone(),
            batch,
            timeout,
            sent: None,
            skipped: false,
            graphics_ok: false,
            cell_size_came: false,
            question: Question::default(),
            colours: Colours::default(),
        }
    }

    /// An engine that asks nothing (`--no-query`): `report` stays as it
    /// is.
    pub fn skipped(report: CapsReport) -> Engine {
        let mut report = report;
        report.query = QueryReport::empty(QueryState::Skipped);
        Engine {
            report,
            batch: Vec::new(),
            open: Vec::new(),
            timeout: Duration::ZERO,
            sent: None,
            skipped: true,
            graphics_ok: false,
            cell_size_came: false,
            question: Question::default(),
            colours: Colours::default(),
        }
    }

    /// What to ask now: the batch, the first time it is called, its
    /// deadline running from `now`; afterwards the cell size, once
    /// after a [resize](Self::resized). `None` when there is nothing to
    /// ask, and always for a skipped engine.
    pub fn send(&mut self, now: Instant) -> Option<Vec<u8>> {
        if self.skipped {
            return None;
        }
        if self.sent.is_some() {
            return self.ask_again(now);
        }
        self.sent = Some(now);
        Some(self.batch.iter().flat_map(|query| query.bytes()).collect())
    }

    /// The query for the cell size, if the terminal was resized since
    /// the last one and has said that it shows pictures, and those for the
    /// colours if it was taken over again; not before the batch's own
    /// replies about pictures have come or can come no more (at DA1 or the
    /// deadline). Not for a cell size that an override beats, nor for a
    /// background that no reply has told.
    fn ask_again(&mut self, now: Instant) -> Option<Vec<u8>> {
        let fenced = !self.open.contains(&Query::PrimaryAttributes);
        if !fenced && self.batch_deadline(now).is_some() {
            return None;
        }
        let wants_size = std::mem::take(&mut self.question.wanted);
        let wants_colours = std::mem::take(&mut self.colours.wanted);
        let sources = &self.report.sources;
        if sources.images != Source::Query {
            return None;
        }
        let mut asked = Vec::new();
        if wants_size && sources.cell_size != Source::Override {
            self.question.sent = Some(now);
            self.question.open = true;
            self.question.owed.push_back(now);
            asked.extend(Query::CellSize.bytes());
        }
        if wants_colours {
            let was_told = sources.background == Source::Query;
            let background = was_told.then_some(ColorSlot::Background);
            for slot in [ColorSlot::Foreground].into_iter().chain(background) {
                self.colours.owed.push((slot, now));
                asked.extend(Query::Color(slot).bytes());
            }
        }
        (!asked.is_empty()).then_some(asked)
    }

    /// The terminal was resized: the next [`send`](Self::send) asks for
    /// the cell size again, where the terminal said that it shows
    /// pictures. A batch still to be sent asks for it anyway.
    pub fn resized(&mut self) {
        self.question.wanted = self.sent.is_some();
    }

    /// The terminal was taken over again, after a suspend or another program:
    /// the next [`send`](Self::send) asks as after a [resize](Self::resized),
    /// and for its colours, which may be others too.
    pub fn resumed(&mut self) {
        self.resized();
        self.colours.wanted = self.sent.is_some();
    }

    /// The deadline, while the batch or a question after it is out and not
    /// over at `now`; the last one when several are. The question for the
    /// cell size is over with the first reply after it, that for the colours
    /// when all have come, or after [`COLOUR_PATIENCE`].
    pub fn deadline(&self, now: Instant) -> Option<Instant> {
        self.batch_deadline(now)
            .max(self.question_deadline(now))
            .max(self.colours_deadline(now))
    }

    /// Until when answers may come that are still owed at `now`: to the
    /// batch while it is not over, to every question after a resize
    /// that was sent within the timeout, also when a reply has closed the
    /// last one, and for the colours ([`Engine::deadline`]). An answer that was lost longer ago
    /// is owed no more.
    pub fn owed_until(&self, now: Instant) -> Option<Instant> {
        let last = self.question.owed.back().map(|sent| *sent + self.timeout);
        self.batch_deadline(now)
            .max(last.filter(|until| now < *until))
            .max(self.colours_deadline(now))
    }

    fn colours_deadline(&self, now: Instant) -> Option<Instant> {
        let (_, sent) = self.colours.owed.last()?;
        let deadline = *sent + self.timeout.min(COLOUR_PATIENCE);
        (now < deadline).then_some(deadline)
    }

    fn batch_deadline(&self, now: Instant) -> Option<Instant> {
        let deadline = self.sent? + self.timeout;
        (!self.open.is_empty() && now < deadline).then_some(deadline)
    }

    fn question_deadline(&self, now: Instant) -> Option<Instant> {
        let deadline = self.question.sent? + self.timeout;
        (self.question.open && now < deadline).then_some(deadline)
    }

    /// Takes `reply` if it answers an open query of a batch that is
    /// not over at `now`, or may answer a question after it: for the cell
    /// size if it comes in the time of the last one, for a colour if it comes
    /// in time. Returns whether that changed the caps, or the colour of the
    /// text where there are pictures, which are drawn in it.
    pub fn answer(&mut self, reply: Reply, now: Instant) -> bool {
        if let Reply::CellSize(size) = reply
            && !self.question.owed.is_empty()
        {
            self.question.open = false;
            let in_time = |sent| now < sent + self.timeout;
            // It is taken for the answer to the first one that is not too
            // old for it: an answer that was lost does not make a later one
            // count as missing.
            let owed = &mut self.question.owed;
            let to = owed.iter().position(|sent| in_time(*sent)).unwrap_or(0);
            owed.remove(to);
            // Of several in time the last one counts.
            if !self.question.sent.is_some_and(in_time) {
                return false;
            }
            let before = self.report.caps.cell_size;
            self.set_cell_size(size);
            return self.report.caps.cell_size != before;
        }
        let is_batch = self.batch_deadline(now).is_some();
        let mut open = self.open.iter();
        let asked = open.position(|query| is_batch && reply.answers(*query));
        if let Some(index) = asked {
            self.open.remove(index);
        } else if !self.colours.take(&reply, now, self.timeout) {
            return false;
        }
        let fence = matches!(reply, Reply::PrimaryAttributes(_));
        let before = self.report.caps.clone();
        let ink = self.report.query.foreground;
        self.record(reply);
        if fence {
            // Nothing asked before DA1 replies after it, except what
            // a multiplexer forwards to the host: the colour queries.
            self.open.retain(|query| query.is_color());
        }
        let caps = &self.report.caps;
        let is_other_ink = self.report.query.foreground != ink;
        *caps != before || (is_other_ink && caps.picture_cell().is_some())
    }

    fn record(&mut self, reply: Reply) {
        let report = &mut self.report;
        let query = &mut report.query;
        match reply {
            Reply::PrimaryAttributes(attributes) => {
                if attributes.contains(&DA1_CLIPBOARD) {
                    set_value(&mut report.caps.osc52, &mut report.sources.osc52, true);
                }
                query.primary_attributes = Some(attributes);
            }
            Reply::SecondaryAttributes(parameters) => query.secondary_attributes = Some(parameters),
            Reply::Version(text) => {
                if implies_truecolor(&text) {
                    upgrade_color(&mut report.caps.color, &mut report.sources.color);
                }
                let vte = vte_version(&text).filter(|_| report.may_be_vte);
                let (caps, sources) = (&mut report.caps, &mut report.sources);
                // VTE of any version drops OSC 52: the default `false` is
                // now known. The environment's word and DA1's stay.
                if vte.and_then(vte_number).is_some() && sources.osc52 == Source::Default {
                    set_value(&mut caps.osc52, &mut sources.osc52, false);
                }
                // A terminal started from a VTE one inherits its
                // variable: a reply naming another takes back what the
                // variable said of OSC 52. Where VTE may be, `env` is
                // only ever that.
                if report.may_be_vte && names_no_vte(&text) && sources.osc52 == Source::Env {
                    (caps.osc52, sources.osc52) = (false, Source::Default);
                }
                if vte.is_some_and(is_capable_vte) {
                    add_value(&mut caps.italic, &mut sources.italic, true);
                    add_value(&mut caps.strikethrough, &mut sources.strikethrough, true);
                    add_value(&mut caps.osc8, &mut sources.osc8, true);
                    add_value(
                        &mut caps.underline,
                        &mut sources.underline,
                        UnderlineStyle::Curly,
                    );
                }
                query.version = Some(text);
            }
            Reply::KittyKeyboard(flags) => query.kitty_keyboard = Some(flags),
            Reply::Mode { mode, setting } => {
                query.modes.insert(mode, setting);
                if mode == SYNCHRONIZED_OUTPUT {
                    let supported = match setting {
                        1..=3 => Some(true),
                        0 | 4 => Some(false),
                        _ => None,
                    };
                    if let Some(supported) = supported {
                        set_value(
                            &mut report.caps.synchronized_output,
                            &mut report.sources.synchronized_output,
                            supported,
                        );
                    }
                }
            }
            Reply::Color { slot, rgb } => match slot {
                ColorSlot::Foreground => query.foreground = Some(rgb),
                ColorSlot::Background => {
                    query.background = Some(rgb);
                    set_value(
                        &mut report.caps.background,
                        &mut report.sources.background,
                        background_of(rgb),
                    );
                }
                ColorSlot::Palette(index) => {
                    query.palette.insert(index, rgb);
                }
            },
            Reply::Graphics { ok, .. } => {
                self.graphics_ok = ok;
                self.show_pictures();
            }
            Reply::CellSize(size) => {
                self.cell_size_came = size.is_some();
                self.set_cell_size(size);
                self.show_pictures();
            }
        }
    }

    /// The cell size of a reply; one that is no size changes nothing.
    fn set_cell_size(&mut self, size: Option<CellSize>) {
        if size.is_some() {
            let report = &mut self.report;
            set_value(
                &mut report.caps.cell_size,
                &mut report.sources.cell_size,
                size,
            );
        }
    }

    /// Pictures are shown once the terminal has said that it can and
    /// how large its cells are.
    fn show_pictures(&mut self) {
        if self.graphics_ok && self.cell_size_came {
            let report = &mut self.report;
            set_value(
                &mut report.caps.images,
                &mut report.sources.images,
                Images::Kitty,
            );
        }
    }

    /// The capabilities, their sources and what was answered, at `now`.
    pub fn report(&self, now: Instant) -> CapsReport {
        let mut report = self.report.clone();
        report.query.state = if self.skipped {
            QueryState::Skipped
        } else if self.open.is_empty() {
            QueryState::Answered
        } else if self.sent.is_some() && self.batch_deadline(now).is_none() {
            QueryState::TimedOut
        } else {
            QueryState::Pending
        };
        report
    }
}

fn set_value<T>(field: &mut T, source: &mut Source, value: T) {
    if *source != Source::Override {
        *field = value;
        *source = Source::Query;
    }
}

/// [`set_value`], where the environment has not said `value` already.
fn add_value<T: PartialEq>(field: &mut T, source: &mut Source, value: T) {
    if *field != value {
        set_value(field, source, value);
    }
}

/// Light or dark, from the background colour a terminal reported. The
/// research does not fix a formula or threshold; this is the choice:
/// the relative luminance with the Rec. 709 weights (0.2126, 0.7152,
/// 0.0722) on the eight-bit values as sent, without linearising them,
/// and a threshold of one half. Below is dark, at or above is light.
/// A mid grey is the boundary either way, and themes are made for
/// clearly light or clearly dark backgrounds.
fn background_of(rgb: Rgb) -> Background {
    let luminance = 2126 * u32::from(rgb.r) + 7152 * u32::from(rgb.g) + 722 * u32::from(rgb.b);
    // Half of 10000 * 255.
    if luminance >= 1_275_000 {
        Background::Light
    } else {
        Background::Dark
    }
}

/// Step 5 of the colour order: a query upgrades a depth that only the
/// `TERM` guess (256 colours, or the 16 default) fixed. `NO_COLOR` and
/// the console and `dumb` classes (`none`), `COLORTERM` and the
/// allow-list (`rgb`) are already final, and an override never moves.
/// A silent or negative answer changes nothing: zellij, for one, answers
/// XTGETTCAP negatively for nearly everything.
fn upgrade_color(color: &mut ColorDepth, source: &mut Source) {
    if matches!(*color, ColorDepth::Ansi16 | ColorDepth::Ansi256) && *source != Source::Override {
        *color = ColorDepth::Rgb;
        *source = Source::Query;
    }
}

/// Whether an XTVERSION answer names a terminal that draws true
/// colour: kitty, WezTerm, foot, ghostty, alacritty, iTerm2, contour
/// and zellij (which passes it through). The name is the text before
/// the first `(` or space, as in `kitty(0.35.2)` and `WezTerm 2024`.
fn implies_truecolor(version: &str) -> bool {
    let name = version.split(['(', ' ']).next().unwrap_or("");
    [
        "kitty",
        "wezterm",
        "foot",
        "ghostty",
        "alacritty",
        "iterm2",
        "contour",
        "zellij",
    ]
    .iter()
    .any(|known| name.eq_ignore_ascii_case(known))
}

/// The version in an XTVERSION answer of the form `VTE(version)`, the
/// same number as `VTE_VERSION`.
fn vte_version(answer: &str) -> Option<&str> {
    answer.strip_prefix("VTE(")?.strip_suffix(')')
}

/// Whether an XTVERSION answer names a terminal, and it is not VTE. One
/// that begins with `VTE` and is malformed is no other terminal.
fn names_no_vte(answer: &str) -> bool {
    let name = answer.split(['(', ' ']).next().unwrap_or("");
    !name.is_empty() && !answer.starts_with("VTE")
}

/// Whether a terminal whose `TERM` is `term` is asked at all. The whole
/// batch is skipped, rather than only DECRQM, for the console class
/// (`linux`, `ansi`, `vt<digit>*`), `dumb` and an unset `TERM`: the
/// Linux console prints the parts of a sequence it does not know (the
/// `p` of `CSI ? 2026 $ p`), DA2, XTVERSION and `CSI ? u` are no better
/// known there than DECRQM, and nothing a reply could upgrade (OSC 52,
/// synchronised output) applies to these terminals.
pub fn asks(term: Option<&str>) -> bool {
    term.is_some_and(|term| {
        !(term == "linux" || term == "ansi" || term == "dumb" || crate::caps::is_vt(term))
    })
}

/// [`asks`] where `vt_console` says whether this process has a console
/// that processes virtual terminal sequences ([`crate::detect_on`]),
/// which is asked although `TERM` is unset.
pub fn asks_on(term: Option<&str>, vt_console: bool) -> bool {
    match term {
        Some(_) => asks(term),
        None => vt_console,
    }
}

static ENGINE: Mutex<Option<Engine>> = Mutex::new(None);

/// Signalled whenever the engine takes a reply.
static ANSWERED: Condvar = Condvar::new();

fn engine() -> MutexGuard<'static, Option<Engine>> {
    ENGINE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Makes `report` the process's capabilities, to be upgraded by
/// `queries` (and DA1): the batch goes out before the next frame drawn
/// on the terminal, and replies are taken for `timeout` from then.
pub fn arm(report: CapsReport, queries: Vec<Query>, timeout: Duration) {
    *engine() = Some(Engine::new(report, queries, timeout));
}

/// Makes `report` the process's capabilities, and asks nothing
/// (`--no-query`).
pub fn skip(report: CapsReport) {
    *engine() = Some(Engine::skipped(report));
}

/// The process's capabilities now, once [`arm`] or [`skip`] has set
/// them up; `None` before.
pub fn report() -> Option<CapsReport> {
    engine()
        .as_ref()
        .map(|engine| engine.report(Instant::now()))
}

/// The colour of text without one, once the terminal has told it.
pub fn foreground() -> Option<Rgb> {
    engine().as_ref()?.report.query.foreground
}

/// The process's [`Caps`] now; see [`report`].
pub fn caps() -> Option<Caps> {
    engine()
        .as_ref()
        .map(|engine| engine.report(Instant::now()).caps)
}

/// When the batch, or the question after a resize, is out and not
/// over: the time it will be over at the latest.
pub fn deadline() -> Option<Instant> {
    engine()
        .as_ref()
        .and_then(|engine| engine.deadline(Instant::now()))
}

/// Hands `reply` to the engine; whether it changed what is drawn
/// ([`Engine::answer`]).
pub fn answer(reply: Reply) -> bool {
    let changed = engine()
        .as_mut()
        .is_some_and(|engine| engine.answer(reply, Instant::now()));
    ANSWERED.notify_all();
    changed
}

/// Waits until all answers have come that are owed
/// ([`Engine::owed_until`]), or can come no more. Returns at once when none
/// is. The replies are read meanwhile by whoever reads the input, which
/// must still be running.
pub fn settle() {
    settle_until(None);
}

/// [`settle`], but not past `limit`.
pub(crate) fn settle_until(limit: Option<Instant>) {
    let mut guard = engine();
    while let Some(deadline) = guard
        .as_ref()
        .and_then(|engine| engine.owed_until(Instant::now()))
    {
        let until = limit.map_or(deadline, |limit| limit.min(deadline));
        let wait = until.saturating_duration_since(Instant::now());
        if wait.is_zero() {
            return;
        }
        guard = ANSWERED
            .wait_timeout(guard, wait)
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .0;
    }
}

/// Whether an answer is owed ([`Engine::owed_until`]).
pub(crate) fn is_owed() -> bool {
    let owed = |engine: &Engine| engine.owed_until(Instant::now());
    engine().as_ref().and_then(owed).is_some()
}

/// The terminal was resized: the cell size is asked for again before the
/// next frame, where the terminal said that it shows pictures.
pub(crate) fn resized() {
    if let Some(engine) = engine().as_mut() {
        engine.resized();
    }
}

/// The terminal was taken over again after another program had it: it may
/// have been resized, and have other colours, which are asked for too.
pub(crate) fn resumed() {
    if let Some(engine) = engine().as_mut() {
        engine.resumed();
    }
}

/// Sends the batch on `out`, if one is armed and not yet sent, or the
/// questions that a resize or a resume calls for. Called before a
/// frame, holding the terminal lock, so it never interleaves with one.
pub(crate) fn send_armed(out: &mut impl Write) -> io::Result<()> {
    let bytes = engine()
        .as_mut()
        .and_then(|engine| engine.send(Instant::now()));
    match bytes {
        Some(bytes) => {
            out.write_all(&bytes)?;
            out.flush()
        }
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Overrides, detect};

    const TIMEOUT: Duration = Duration::from_millis(1000);
    const DARK: Rgb = Rgb { r: 0, g: 0, b: 0 };

    /// The reply of a terminal whose cells are `width` pixels wide.
    fn cells(width: u16) -> Reply {
        Reply::CellSize(Some(CellSize { width, height: 20 }))
    }

    /// What an xterm answers that shows pictures in cells 9 pixels
    /// wide.
    fn answers() -> [Reply; 4] {
        [
            Reply::Graphics {
                id: GRAPHICS_ID,
                ok: true,
            },
            cells(9),
            Reply::PrimaryAttributes(vec![62]),
            Reply::Color {
                slot: ColorSlot::Background,
                rgb: DARK,
            },
        ]
    }

    fn xterm(overrides: &Overrides) -> CapsReport {
        detect(
            &|name| (name == "TERM").then(|| "xterm-256color".to_owned()),
            overrides,
        )
    }

    /// An engine that asks what these replies answer, the batch sent.
    fn asked(overrides: &Overrides, now: Instant) -> Engine {
        let queries = vec![
            Query::Color(ColorSlot::Background),
            Query::Graphics,
            Query::CellSize,
        ];
        let mut engine = Engine::new(xterm(overrides), queries, TIMEOUT);
        assert!(engine.send(now).is_some());
        engine
    }

    /// [`asked`], and answered.
    fn answered(overrides: &Overrides, now: Instant) -> Engine {
        let mut engine = asked(overrides, now);
        for reply in answers() {
            engine.answer(reply, now);
        }
        assert_eq!(engine.report(now).query.state, QueryState::Answered);
        engine
    }

    fn width(engine: &Engine, now: Instant) -> Option<u16> {
        engine.report(now).caps.cell_size.map(|size| size.width)
    }

    #[test]
    fn a_question_after_a_resize_is_given_up_at_the_timeout_from_when_it_was_sent() {
        let start = Instant::now();
        let mut engine = answered(&Overrides::default(), start);
        let sent = start + 100 * TIMEOUT;
        engine.resized();
        assert!(engine.send(sent).is_some());
        let last = sent + TIMEOUT - Duration::from_millis(1);
        assert_eq!(engine.deadline(last), Some(sent + TIMEOUT));
        assert_eq!(engine.deadline(sent + TIMEOUT), None);
        for now in [sent, last, sent + TIMEOUT] {
            let state = engine.report(now).query.state;
            assert_eq!(state, QueryState::Answered, "the batch's state");
        }
        assert!(!engine.answer(cells(12), sent + TIMEOUT));
        assert_eq!(width(&engine, sent + TIMEOUT), Some(9));
        // The control: a reply in time counts, and ends the wait.
        engine.resized();
        assert!(engine.send(sent + TIMEOUT).is_some());
        assert!(engine.answer(cells(13), last + TIMEOUT));
        assert_eq!(width(&engine, last + TIMEOUT), Some(13));
    }

    #[test]
    fn a_resize_while_the_batch_is_out_asks_for_the_cell_size_after_da1() {
        let now = Instant::now();
        let mut engine = asked(&Overrides::default(), now);
        let [graphics, size, attributes, background] = answers();
        engine.answer(graphics, now);
        // The size of before the resize, or not: nobody knows.
        engine.answer(size, now);
        engine.resized();
        assert_eq!(engine.send(now), None, "DA1 has not come");
        engine.answer(attributes, now);
        // The colour is still to come, and has nothing to do with it.
        let sent = now + TIMEOUT / 2;
        assert_eq!(engine.send(sent), Some(Query::CellSize.bytes()));
        assert_eq!(engine.send(sent), None, "once");
        assert_eq!(engine.deadline(sent), Some(sent + TIMEOUT));
        assert_eq!(engine.report(sent).query.state, QueryState::Pending);
        assert!(engine.answer(cells(12), sent));
        assert_eq!(width(&engine, sent), Some(12));
        assert_eq!(engine.deadline(sent), Some(now + TIMEOUT));
        engine.answer(background, sent);
        assert_eq!(engine.report(sent).query.state, QueryState::Answered);
        assert_eq!(engine.deadline(sent), None);
    }

    #[test]
    fn a_resize_while_the_batch_is_out_asks_once_the_batch_has_timed_out() {
        let start = Instant::now();
        let mut engine = asked(&Overrides::default(), start);
        engine.resized();
        // Both about pictures; DA1 never comes.
        for reply in answers().into_iter().take(2) {
            engine.answer(reply, start);
        }
        let over = start + TIMEOUT;
        assert_eq!(engine.send(over - Duration::from_millis(1)), None);
        assert_eq!(engine.send(over), Some(Query::CellSize.bytes()));
        assert!(engine.answer(cells(12), over));
        assert_eq!(engine.report(over).query.state, QueryState::TimedOut);
    }

    #[test]
    fn an_overridden_cell_size_is_not_asked_for_again() {
        let now = Instant::now();
        let size = CellSize {
            width: 5,
            height: 7,
        };
        let overrides = Overrides {
            cell_size: Some(size),
            ..Overrides::default()
        };
        let mut engine = answered(&overrides, now);
        assert_eq!(engine.report(now).caps.images, Images::Kitty);
        engine.resized();
        assert_eq!(engine.send(now), None);
        assert_eq!(engine.deadline(now), None);
        assert_eq!(engine.report(now).caps.cell_size, Some(size));
    }

    #[test]
    fn a_late_reply_to_an_earlier_question_does_not_stand_for_the_last_one() {
        let start = Instant::now();
        let mut engine = answered(&Overrides::default(), start);
        engine.resized();
        assert!(engine.send(start).is_some());
        // The first question is given up; then a second one is asked,
        // and both replies come.
        let later = start + 2 * TIMEOUT;
        engine.resized();
        assert!(engine.send(later).is_some());
        engine.answer(cells(12), later);
        engine.answer(cells(13), later);
        assert_eq!(width(&engine, later), Some(13));
        assert_eq!(engine.deadline(later), None, "both have come");
    }

    /// Quitting waits for the question after a resize, so that its
    /// reply does not come to the shell. The one test that uses the
    /// process's engine.
    #[test]
    fn settling_waits_for_the_question_after_a_resize_until_the_reply_or_the_timeout() {
        let ask = |timeout| {
            arm(
                xterm(&Overrides::default()),
                vec![Query::Graphics, Query::CellSize],
                timeout,
            );
            let mut out = Vec::new();
            send_armed(&mut out).unwrap();
            for reply in answers().into_iter().take(3) {
                answer(reply);
            }
            // The batch is over: nothing to wait for.
            assert_eq!(deadline(), None);
            settle();
            resized();
            out.clear();
            send_armed(&mut out).unwrap();
            assert_eq!(out, Query::CellSize.bytes());
            // The input is read until then, for the reply.
            assert!(deadline().is_some());
        };
        let width = || caps().unwrap().cell_size.unwrap().width;

        ask(Duration::from_secs(60));
        let begun = Instant::now();
        let replying = std::thread::spawn(|| {
            std::thread::sleep(Duration::from_millis(50));
            answer(cells(12))
        });
        settle();
        assert_eq!(width(), 12, "returned before the reply");
        assert!(begun.elapsed() < Duration::from_secs(30));
        assert!(replying.join().unwrap());

        let timeout = Duration::from_millis(100);
        let begun = Instant::now();
        ask(timeout);
        settle();
        assert!(begun.elapsed() >= timeout);
        assert!(!answer(cells(12)), "too late");
        assert_eq!(width(), 9);

        // The colour of text, once the terminal has told it.
        let asked = vec![Query::Color(ColorSlot::Foreground)];
        arm(xterm(&Overrides::default()), asked, Duration::from_secs(60));
        assert_eq!(foreground(), None);
        send_armed(&mut Vec::new()).unwrap();
        answer(Reply::Color {
            slot: ColorSlot::Foreground,
            rgb: DARK,
        });
        assert_eq!(foreground(), Some(DARK));
    }
}
