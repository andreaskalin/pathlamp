//! Table cells measured without being laid out.
//!
//! A cell is laid out in a builder of its own, a unit for each grapheme
//! (see the `table` module). How wide it is on one line, how long its
//! longest word is and how many lines it takes in a column are counted
//! here from its text, keeping nothing: runs of printable ASCII from their
//! bytes, other graphemes one by one, across spans of any style.
//!
//! The place of a picture is as many cells of a word.
//!
//! That holds for a cell whose graphemes are all shown as themselves and
//! where none joins the one before it when the texts of its spans, and the
//! space that stands for a line ending, are put together. Of any other, one
//! with a tab, a control character or a mark after markup, nothing is said
//! ([`size`] and [`lines`] give `None`): it is laid out to be measured.
//!
//! Most cells of a table are one text that is so and is in the source as it
//! stands. When such a cell goes on one line it is drawn from its units here
//! too ([`written`]), without a builder of its own.

use crate::Run;
use crate::builder::Builder;
use crate::inline::{Part, Shows, parts};
use crate::map::{self, push_unit};
use crate::wrap::is_space;
use pathlamp_model::Span;
use pathlamp_text::{LineUnit, WidthOptions, joins, line_units};
use std::slice;

/// The size of a cell on one line, a line ending in it a space.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Size {
    /// Its display width.
    pub width: usize,
    /// The display width of its longest word: a run of units that are no
    /// whitespace to the wrapper.
    pub word: usize,
    /// Whether it has a line ending: wrapped, it starts a new line there.
    pub breaks: bool,
    /// The columns of its widest picture, which its column never is
    /// narrower than.
    pub picture: usize,
}

/// The size of the cell `spans`, laid out with the options of `b`.
pub(crate) fn size(b: &Builder<'_>, spans: &[Span]) -> Option<Size> {
    let mut size = Size::default();
    let mut word = 0;
    units(b, spans, &mut |unit| match unit {
        Unit::Plain(run) => {
            size.width += run.len();
            for (i, part) in run.split(' ').enumerate() {
                word = if i > 0 { part.len() } else { word + part.len() };
                size.word = size.word.max(word);
            }
        }
        Unit::Grapheme(g, width) => {
            size.width += width;
            word = if is_space(g) { 0 } else { word + width };
            size.word = size.word.max(word);
        }
        Unit::Picture(cols) => {
            size.width += cols;
            size.picture = size.picture.max(cols);
            word += cols;
            size.word = size.word.max(word);
        }
        Unit::End => {
            size.width += 1;
            size.breaks = true;
            word = 0;
        }
    })
    .then_some(size)
}

/// The lines of the cell `spans` in a column `room` cells wide, which is room
/// for any grapheme.
pub(crate) fn lines(b: &Builder<'_>, spans: &[Span], room: usize) -> Option<usize> {
    let mut lines = Lines {
        room,
        done: 0,
        before: 0,
        has_word: false,
        word: None,
        last: "",
        dropped: false,
        joined: false,
    };
    let whole = units(b, spans, &mut |unit| match unit {
        Unit::Plain(run) => lines.plain(run),
        Unit::Grapheme(g, width) if is_space(g) => lines.space(g, width),
        Unit::Grapheme(g, width) => lines.grapheme(g, width),
        // Nothing joins it.
        Unit::Picture(cols) => lines.grapheme("", cols),
        Unit::End => lines.end(),
    });
    (whole && !lines.joined).then_some(lines.done + 1)
}

/// The lines that the word wrap ([`wrap_items`](crate::wrap::wrap_items))
/// splits a cell into, counted as its units come. A word is placed as far as
/// it is known: when it turns out not to fit, all of it so far goes to the
/// next line, where it fits.
struct Lines<'s> {
    room: usize,
    /// The lines before the current one.
    done: usize,
    /// The cells of the current line before its last word.
    before: usize,
    /// Whether there is a word in them.
    has_word: bool,
    /// The cells that the word which is not ended has on the current line.
    word: Option<usize>,
    /// The last grapheme on the current line.
    last: &'s str,
    /// Whether a space after it was left out.
    dropped: bool,
    /// Whether a grapheme joins the one before a space left out: it is then
    /// not as wide as alone, and the lines are not counted.
    joined: bool,
}

impl<'s> Lines<'s> {
    /// A run of printable ASCII.
    fn plain(&mut self, run: &'s str) {
        for (i, part) in run.split(' ').enumerate() {
            if i > 0 {
                self.space(" ", 1);
            }
            if !part.is_empty() {
                self.make_room(part.len());
                // As many cells to each line as it holds, the last not empty.
                let cells = self.word.unwrap_or(0) + part.len();
                let over = (cells - 1) / self.room;
                self.done += over;
                self.word = Some(cells - over * self.room);
                self.last = &part[part.len() - 1..];
            }
        }
    }

    /// A grapheme of a word.
    fn grapheme(&mut self, g: &'s str, width: usize) {
        self.joined |= self.dropped && joins(self.last, g);
        self.make_room(width);
        self.word = Some(match self.word {
            Some(cells) if cells + width > self.room => {
                self.done += 1;
                width
            }
            cells => cells.unwrap_or(0) + width,
        });
        self.last = g;
    }

    /// Moves the word to the next line when it does not fit with `width`
    /// cells more. At the start of the cell, only the space before it goes.
    fn make_room(&mut self, width: usize) {
        if self.before + self.word.unwrap_or(0) + width > self.room {
            self.done += usize::from(self.has_word);
            self.before = 0;
            self.has_word = false;
            self.dropped = false;
        }
    }

    fn space(&mut self, g: &'s str, width: usize) {
        if let Some(word) = self.word.take() {
            self.before += word;
            self.has_word = true;
        }
        if self.before + width <= self.room {
            self.before += width;
            self.last = g;
        } else {
            self.dropped = true;
        }
    }

    /// A line ending.
    fn end(&mut self) {
        self.done += 1;
        self.before = 0;
        self.has_word = false;
        self.word = None;
        self.last = "";
        self.dropped = false;
    }
}

/// A cell that is empty or one text of one class, which is in the source as
/// it stands and all shown as itself, on one line.
pub(crate) struct Written<'s> {
    /// Its text; `None` for an empty one.
    part: Option<Part<'s>>,
    /// Its display width.
    pub width: usize,
}

/// The cell `spans` of the document text `text`, laid out with the options of
/// `b`, if it is a [`Written`] one.
pub(crate) fn written<'s>(b: &Builder<'_>, text: &str, spans: &'s [Span]) -> Option<Written<'s>> {
    let mut all = 0;
    let mut part = None;
    parts(spans, b.joins_lines(), &b.pictures(), &mut |next| {
        all += 1;
        part = Some(next);
    });
    if all > 1 || part.as_ref().is_some_and(|part| !part.is_written(text)) {
        return None;
    }
    let mut width = 0;
    let mut is_text = true;
    let whole = units(b, spans, &mut |unit| match unit {
        Unit::Plain(run) => width += run.len(),
        Unit::Grapheme(_, cells) => width += cells,
        Unit::Picture(_) | Unit::End => is_text = false,
    });
    (whole && is_text).then_some(Written { part, width })
}

impl Written<'_> {
    /// Adds the cell to the `runs` and the `units` of a line, from column
    /// `col` of it on: what its layout has, without the builder for it.
    pub fn add_to(
        &self,
        b: &Builder<'_>,
        col: usize,
        runs: &mut Vec<Run>,
        units: &mut Vec<map::Unit>,
    ) {
        let Some(part) = self.part.as_ref().filter(|part| !part.span.text.is_empty()) else {
            return;
        };
        runs.push(Run {
            text: part.span.text.clone(),
            class: part.style.class.to_string(),
            link: part.style.link.map(str::to_string),
            style: None,
        });
        let (mut col, mut at) = (col, part.span.source.start.offset);
        self::units(b, slice::from_ref(part.span), &mut |unit| {
            let unit = match unit {
                Unit::Plain(run) => map::Unit::stretch(col, at..at + run.len()),
                Unit::Grapheme(g, width) => map::Unit::single(col, width, Some(at..at + g.len())),
                Unit::Picture(_) | Unit::End => return,
            };
            col += unit.width;
            at = unit.source.as_ref().map_or(at, |source| source.end);
            push_unit(units, unit);
        });
    }
}

/// What a cell is made of.
enum Unit<'s> {
    /// A run of printable ASCII, a unit for each byte.
    Plain(&'s str),
    /// Another grapheme shown as itself, and its width.
    Grapheme(&'s str, usize),
    /// The place of a picture, and its columns.
    Picture(usize),
    /// A line ending.
    End,
}

/// Calls `f` with the units of the cell `spans` in order. Whether that is
/// all of them: it stops before one that is not shown as itself or joins the
/// one before it, a line ending taken as a space.
fn units<'s>(b: &Builder<'_>, spans: &'s [Span], f: &mut dyn FnMut(Unit<'s>)) -> bool {
    let mut units = Units {
        last: "",
        whole: true,
        f,
    };
    parts(
        spans,
        b.joins_lines(),
        &b.pictures(),
        &mut |part| match part.shows {
            Shows::Text => units.text(&part.span.text, b.width_options()),
            Shows::Picture(cols) => units.unit(Unit::Picture(cols), false),
            Shows::Added { text, .. } => units.text(text, b.width_options()),
            Shows::Space => units.unit(Unit::Plain(" "), true),
            Shows::Break => units.unit(Unit::End, true),
        },
    );
    units.whole
}

struct Units<'s, 'f> {
    /// The grapheme before.
    last: &'s str,
    /// Whether all units so far were given to `f`.
    whole: bool,
    f: &'f mut dyn FnMut(Unit<'s>),
}

impl<'s> Units<'s, '_> {
    /// The text of a span. Its own graphemes do not join one another.
    fn text(&mut self, text: &'s str, width: WidthOptions) {
        let mut seam = true;
        line_units(text, width, &mut |unit| {
            let unit = match unit {
                LineUnit::Plain(run) => Unit::Plain(run),
                LineUnit::Grapheme("\n" | "\r\n", _) => Unit::End,
                LineUnit::Grapheme(g, Some(width)) => Unit::Grapheme(g, width),
                LineUnit::Grapheme(_, None) => {
                    self.whole = false;
                    return;
                }
            };
            let ends = matches!(unit, Unit::End);
            self.unit(unit, seam || ends);
            seam = ends;
        });
    }

    /// The next unit; at a `seam` it may join the one before.
    fn unit(&mut self, unit: Unit<'s>, seam: bool) {
        let (first, last) = match unit {
            Unit::Plain(run) => (run, &run[run.len() - 1..]),
            Unit::Grapheme(g, _) => (g, g),
            Unit::Picture(_) => ("", ""),
            Unit::End => (" ", " "),
        };
        self.whole &= !(seam && joins(self.last, first));
        self.last = last;
        if self.whole {
            (self.f)(unit);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::LayoutOptions;
    use crate::table::{laid_out_size, render_cell, wrap_cell};
    use pathlamp_model::SpanKind;
    use pathlamp_text::{AmbiguousWidth, Pos, Range, TextStore};
    use proptest::prelude::*;

    const NOWHERE: Range = {
        let start = Pos {
            offset: 0,
            line: 1,
            col: 1,
        };
        Range { start, end: start }
    };

    fn span(kind: SpanKind, text: &str) -> Span {
        Span::new(kind, NOWHERE, text)
    }

    fn text(text: &str) -> Span {
        span(SpanKind::Text, text)
    }

    /// The size counted and the one laid out.
    fn sizes(spans: &[Span], options: &LayoutOptions) -> (Option<Size>, Size) {
        let store = TextStore::from_bytes(b"");
        let b = Builder::new(&store, options.clone(), 80);
        (size(&b, spans), laid_out_size(&b, "", "b1", spans))
    }

    #[track_caller]
    fn assert_size(spans: &[Span], width: usize, word: usize, breaks: bool) {
        let expected = Size {
            width,
            word,
            breaks,
            picture: 0,
        };
        let (counted, laid_out) = sizes(spans, &LayoutOptions::default());
        assert_eq!(laid_out, expected, "laid out");
        assert_eq!(counted, Some(expected), "counted");
    }

    #[test]
    fn a_cell_without_text_has_no_width() {
        assert_size(&[], 0, 0, false);
        assert_size(&[text("")], 0, 0, false);
    }

    #[test]
    fn printable_ascii_is_a_cell_a_byte() {
        assert_size(&[text("some words here")], 15, 5, false);
        assert_size(&[text("  a  ")], 5, 1, false);
    }

    #[test]
    fn other_letters_are_as_wide_as_they_are_shown() {
        assert_size(&[text("två smörgåsar")], 13, 9, false);
        assert_size(&[text("日本\u{3000}語 a\u{308}b")], 11, 4, false);
    }

    #[test]
    fn a_word_goes_on_across_spans() {
        let link = span(SpanKind::Link, "").with_children(vec![text("cd e")]);
        let spans = [text("x ab"), link, span(SpanKind::Code, "fgh")];
        assert_size(&spans, 11, 4, false);
    }

    #[test]
    fn a_line_ending_is_a_space() {
        assert_size(&[text("ab\ncd\r\nefg")], 9, 3, true);
        let hard = Span::line_break(NOWHERE, true);
        assert_size(&[text("ab"), hard, text("cde")], 6, 3, true);
        let soft = Span::line_break(NOWHERE, false);
        assert_size(&[text("ab"), soft, text("cde")], 6, 3, false);
    }

    #[test]
    fn a_cell_with_what_is_not_shown_as_itself_or_joins_is_not_counted() {
        for spans in [
            vec![text("a\tb")],
            vec![text("a\x1bb")],
            vec![text("a"), span(SpanKind::Code, "\u{301}b")],
            vec![text("\u{1f1f8}"), text("\u{1f1ea}")],
            vec![text("a\n\u{301}")],
            vec![text("\u{600}\na")],
        ] {
            assert_eq!(sizes(&spans, &LayoutOptions::default()).0, None);
        }
    }

    /// The lines counted and those laid out.
    fn both_lines(spans: &[Span], room: usize, options: &LayoutOptions) -> (Option<usize>, usize) {
        let store = TextStore::from_bytes(b"");
        let b = Builder::new(&store, options.clone(), 80);
        let laid_out = wrap_cell(&b, "", "b1", spans, room).len();
        (lines(&b, spans, room), laid_out)
    }

    #[track_caller]
    fn assert_lines(spans: &[Span], room: usize, expected: usize) {
        let (counted, laid_out) = both_lines(spans, room, &LayoutOptions::default());
        assert_eq!(laid_out, expected, "laid out in {room}");
        assert_eq!(counted, Some(expected), "counted in {room}");
    }

    #[test]
    fn words_go_on_a_line_as_long_as_they_fit() {
        assert_lines(&[], 5, 1);
        for (room, expected) in [(15, 1), (14, 2), (10, 2), (9, 3), (8, 3), (5, 3)] {
            assert_lines(&[text("some words here")], room, expected);
        }
        assert_lines(&[text("ab    cd    ")], 3, 2);
    }

    #[test]
    fn a_word_longer_than_a_line_is_broken() {
        assert_lines(&[text("abcdefghijkl")], 4, 3);
        assert_lines(&[text("a bcdefghijkl mn")], 4, 5);
        assert_lines(&[text("日本語日本語 ab")], 5, 4);
        assert_lines(&[text("ab"), span(SpanKind::Strong, "cdefg h")], 4, 3);
    }

    #[test]
    fn space_before_the_first_word_is_kept_if_the_word_fits() {
        assert_lines(&[text("   abc de")], 5, 2);
        assert_lines(&[text("  abc de")], 5, 2);
        assert_lines(&[text("      abc de")], 6, 1);
    }

    #[test]
    fn a_line_ending_starts_a_line() {
        assert_lines(&[text("ab\n\ncd ef\n")], 4, 5);
        let hard = Span::line_break(NOWHERE, true);
        assert_lines(&[text("ab"), hard, text("cd")], 10, 2);
    }

    #[test]
    fn what_joins_the_line_it_goes_on_past_a_dropped_space_is_not_counted() {
        let spans = [text("abc\u{1f469}\u{200d}\u{3000}\u{1f469}")];
        assert_eq!(both_lines(&spans, 5, &LayoutOptions::default()), (None, 1));
    }

    /// The runs and the units of a cell, and its width.
    type Drawn = (Vec<Run>, Vec<map::Unit>, usize);

    /// The cell `spans` of the document `source` from column 3 on, drawn as it
    /// is written and as it is laid out.
    fn both_drawn(source: &str, spans: &[Span], options: &LayoutOptions) -> (Option<Drawn>, Drawn) {
        let store = TextStore::from_bytes(source.as_bytes());
        let b = Builder::new(&store, options.clone(), 80);
        let written = written(&b, source, spans).map(|cell| {
            let (mut runs, mut units) = (Vec::new(), Vec::new());
            cell.add_to(&b, 3, &mut runs, &mut units);
            (runs, units, cell.width)
        });
        let mut laid_out = render_cell(&b, source, "b1", spans);
        laid_out.units.iter_mut().for_each(|unit| unit.col += 3);
        (written, (laid_out.runs, laid_out.units, laid_out.width))
    }

    /// The text `shown` of all of a source of `bytes` bytes.
    fn shown_for(shown: &str, bytes: usize) -> Span {
        let mut span = placed(text(shown), 0);
        span.source.end.offset = bytes;
        span
    }

    /// `span` for the source from offset `at` on, as long as its text.
    fn placed(mut span: Span, at: usize) -> Span {
        span.source.start.offset = at;
        span.source.end.offset = at + span.text.len();
        span
    }

    #[test]
    fn a_text_as_it_is_in_the_source_is_drawn_as_it_is_laid_out() {
        for cell in [
            "some words",
            "x",
            "  spaced  ",
            "två smörgåsar",
            "日本\u{3000}語 a\u{308}b x\u{1100}yz",
            "\u{200b}",
        ] {
            let source = format!("ab{cell}");
            for kind in [SpanKind::Text, SpanKind::Link] {
                let spans = [placed(span(kind, cell), 2)];
                let (written, laid_out) = both_drawn(&source, &spans, &LayoutOptions::default());
                assert_eq!(written, Some(laid_out), "{cell:?}");
            }
        }
        let (written, laid_out) = both_drawn("", &[], &LayoutOptions::default());
        assert_eq!(written, Some(laid_out));
    }

    #[test]
    fn what_is_not_one_text_as_it_is_in_the_source_is_not_drawn_as_written() {
        let hard = Span::line_break(NOWHERE, true);
        for (source, spans) in [
            ("a\tb", vec![placed(text("a\tb"), 0)]),
            ("a\x1bb", vec![placed(text("a\x1bb"), 0)]),
            ("a\nb", vec![placed(text("a\nb"), 0)]),
            ("&amp;", vec![shown_for("&", 5)]),
            ("\\*", vec![shown_for("*", 2)]),
            ("ab", vec![placed(text("a"), 0), placed(text("b"), 1)]),
            ("  ", vec![hard]),
        ] {
            let (written, _) = both_drawn(source, &spans, &LayoutOptions::default());
            assert_eq!(written, None, "{source:?}");
        }
    }

    /// Text of which some joins what is before or after it, some is not
    /// shown as itself, and most neither.
    fn atoms() -> impl Strategy<Value = String> {
        let atom = prop::sample::select(
            &[
                "a",
                "word",
                " ",
                " ",
                "  ",
                "two words",
                "a-long-word",
                "å",
                "日",
                "\u{3000}",
                "e\u{301}",
                "±",
                "\u{a0}",
                "\u{1f469}\u{200d}",
                "\u{1f469}",
                "\u{1f1f8}",
                "\u{1100}",
                "\u{1161}",
                "\u{200b}",
                "\u{2028}",
                "\n",
                "\r\n",
                "\u{301}",
                "\u{600}",
                "\u{9cb}",
                "\t",
                "\x07",
            ][..],
        );
        prop::collection::vec(atom, 0..8).prop_map(|atoms| atoms.concat())
    }

    fn any_spans() -> impl Strategy<Value = Vec<Span>> {
        let leaf = prop_oneof![
            4 => atoms().prop_map(|s| text(&s)),
            1 => atoms().prop_map(|s| span(SpanKind::Code, &s)),
            1 => any::<bool>().prop_map(|hard| Span::line_break(NOWHERE, hard)),
        ];
        let kinds = [SpanKind::Emphasis, SpanKind::Link, SpanKind::Image];
        let any = leaf.prop_recursive(2, 8, 3, move |inner| {
            (
                prop::sample::select(kinds.to_vec()),
                prop::collection::vec(inner, 0..3),
            )
                .prop_map(|(kind, children)| span(kind, "").with_children(children))
        });
        prop::collection::vec(any, 0..4)
    }

    fn any_options() -> impl Strategy<Value = LayoutOptions> {
        (any::<bool>(), any::<bool>()).prop_map(|(wide, join_lines)| {
            let mut options = LayoutOptions {
                join_lines,
                ..LayoutOptions::default()
            };
            if wide {
                options.width = WidthOptions {
                    ambiguous: AmbiguousWidth::Wide,
                };
            }
            options
        })
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(2048))]

        #[test]
        fn a_size_that_is_counted_is_the_one_laid_out(
            spans in any_spans(),
            options in any_options(),
        ) {
            let (counted, laid_out) = sizes(&spans, &options);
            prop_assert_eq!(counted.unwrap_or(laid_out), laid_out);
        }

        #[test]
        fn lines_that_are_counted_are_those_laid_out(
            spans in any_spans(),
            room in 2usize..12,
            options in any_options(),
        ) {
            let (counted, laid_out) = both_lines(&spans, room, &options);
            prop_assert_eq!(counted.unwrap_or(laid_out), laid_out);
        }

        #[test]
        fn a_cell_drawn_as_written_is_the_one_laid_out(
            cell in atoms(),
            options in any_options(),
        ) {
            let spans = [placed(text(&cell), 1)];
            let (written, laid_out) = both_drawn(&format!("-{cell}"), &spans, &options);
            prop_assert_eq!(written.as_ref().unwrap_or(&laid_out), &laid_out);
        }
    }
}
