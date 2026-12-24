//! The translation of console input records into the bytes a terminal
//! sends, and resizes (`pathlamp_platform::console`). Platform-free.

use pathlamp_platform::console::{Key, Output, Record, Translator, VK_MENU};
use proptest::prelude::*;

const VK_SHIFT: u16 = 0x10;
const VK_CONTROL: u16 = 0x11;
const VK_UP: u16 = 0x26;
const VK_NUMPAD1: u16 = 0x61;
const VK_F1: u16 = 0x70;

const REPLACEMENT: &str = "\u{fffd}";

fn record(down: bool, repeat: u16, unit: u16, virtual_key: u16) -> Record {
    Record::Key(Key {
        down,
        repeat,
        unit,
        virtual_key,
    })
}

/// A key going down with `unit`, as virtual terminal input delivers it.
fn down(unit: u16) -> Record {
    record(true, 1, unit, 0)
}

fn up(unit: u16) -> Record {
    record(false, 1, unit, 0)
}

/// Every unit of `text` going down and up.
fn typed(text: &str) -> Vec<Record> {
    text.encode_utf16()
        .flat_map(|unit| [down(unit), up(unit)])
        .collect()
}

/// `outputs` with the runs of bytes joined, and none empty: how the
/// bytes are cut into pieces is not part of the contract.
fn joined(outputs: Vec<Output>) -> Vec<Output> {
    let mut joined: Vec<Output> = Vec::new();
    for output in outputs {
        match (joined.last_mut(), output) {
            (_, Output::Bytes(bytes)) if bytes.is_empty() => {}
            (Some(Output::Bytes(last)), Output::Bytes(bytes)) => last.extend(bytes),
            (_, output) => joined.push(output),
        }
    }
    joined
}

fn translate(records: &[Record]) -> Vec<Output> {
    joined(Translator::default().feed(records))
}

fn bytes(text: &str) -> Output {
    Output::Bytes(text.as_bytes().to_vec())
}

/// What `records` give, which must be only bytes, as text.
#[track_caller]
fn assert_gives(records: &[Record], text: &str) {
    let expected: Vec<Output> = joined(vec![bytes(text)]);
    assert_eq!(translate(records), expected, "from {records:?}");
}

#[test]
fn a_key_going_down_gives_its_character() {
    assert_gives(&[down(u16::from(b'a'))], "a");
    assert_gives(&typed("Hello, world"), "Hello, world");
}

#[test]
fn letters_beyond_ascii_are_utf_8() {
    assert_gives(&typed("åäöÅÄÖ€語"), "åäöÅÄÖ€語");
}

#[test]
fn control_characters_are_their_bytes() {
    assert_gives(&typed("\x03\r\t\x08\x7f\x1a"), "\x03\r\t\x08\x7f\x1a");
}

#[test]
fn a_repeat_count_repeats_the_character() {
    assert_gives(
        &[record(true, 3, u16::from(b'j'), 0), down(u16::from(b'k'))],
        "jjjk",
    );
}

#[test]
fn a_key_coming_up_gives_nothing() {
    assert_gives(
        &[
            up(u16::from(b'x')),
            down(u16::from(b'a')),
            up(u16::from(b'a')),
            record(false, 5, u16::from(b'b'), 0),
        ],
        "a",
    );
}

#[test]
fn the_release_of_alt_carries_the_character_typed_on_the_keypad() {
    assert_gives(
        &[
            record(true, 1, 0, VK_MENU),
            record(true, 1, 0, VK_NUMPAD1),
            record(false, 1, 0, VK_NUMPAD1),
            record(false, 1, u16::from(b'a'), VK_NUMPAD1),
            record(false, 1, 0x00e9, VK_MENU),
            down(u16::from(b'!')),
        ],
        "é!",
    );
}

#[test]
fn the_release_of_alt_alone_gives_nothing() {
    assert_gives(
        &[
            record(true, 1, 0, VK_MENU),
            record(false, 1, 0, VK_MENU),
            down(u16::from(b'a')),
        ],
        "a",
    );
}

#[test]
fn a_key_without_a_character_gives_nothing() {
    assert_gives(
        &[
            record(true, 1, 0, VK_SHIFT),
            record(true, 4, 0, VK_CONTROL),
            record(true, 1, 0, VK_UP),
            record(true, 1, 0, VK_F1),
            down(u16::from(b'a')),
        ],
        "a",
    );
}

#[test]
fn a_character_of_two_halves_is_one_character() {
    assert_gives(&[down(0xd83d), down(0xde00)], "😀");
    assert_gives(&typed("a😀b𝄞"), "a😀b𝄞");
}

#[test]
fn halves_carried_by_releases_of_alt_are_one_character() {
    assert_gives(
        &[
            record(false, 1, 0xd83d, VK_MENU),
            record(false, 1, 0xde00, VK_MENU),
        ],
        "😀",
    );
}

#[test]
fn records_that_give_nothing_do_not_part_the_halves() {
    assert_gives(
        &[
            down(0xd83d),
            up(0xd83d),
            record(true, 1, 0, VK_SHIFT),
            Record::Other,
            down(0xde00),
            up(0xde00),
        ],
        "😀",
    );
}

#[test]
fn a_character_split_over_two_calls_is_one_character() {
    let mut translator = Translator::default();
    let first = joined(translator.feed(&[down(u16::from(b'a')), down(0xd83d)]));
    assert_eq!(first, [bytes("a")], "the first half is kept, not given");
    let between = joined(translator.feed(&[up(0xd83d)]));
    assert_eq!(between, []);
    let second = joined(translator.feed(&[down(0xde00), down(u16::from(b'b'))]));
    assert_eq!(second, [bytes("😀b")]);
}

#[test]
fn a_first_half_without_a_second_is_replaced_and_what_follows_is_kept() {
    assert_gives(&[down(0xd83d), down(u16::from(b'a'))], "\u{fffd}a");
    assert_gives(&[down(0xd83d), down(0xd83d), down(0xde00)], "\u{fffd}😀");
}

#[test]
fn a_second_half_without_a_first_is_replaced_and_what_follows_is_kept() {
    assert_gives(
        &[down(0xde00), down(u16::from(b'a'))],
        &format!("{REPLACEMENT}a"),
    );
    assert_gives(
        &[down(0xde00), down(0xd83d), down(0xde00)],
        &format!("{REPLACEMENT}😀"),
    );
}

#[test]
fn a_resize_keeps_its_place_between_the_keys() {
    let records = [
        down(u16::from(b'a')),
        Record::Resize,
        Record::Other,
        Record::Resize,
        down(u16::from(b'b')),
    ];
    assert_eq!(
        translate(&records),
        [bytes("a"), Output::Resize, Output::Resize, bytes("b")]
    );
}

#[test]
fn escape_sequences_pass_as_they_are() {
    for sequence in [
        "\x1b",
        "\x1b[A",
        "\x1bOP",
        "\x1b[1;5C",
        "\x1b[<0;9;4M",
        "\x1b[?62;4c",
        "\x1b[200~two\rlines å 😀\x1b[201~",
    ] {
        assert_gives(&typed(sequence), sequence);
    }
}

/// What may stand between two units of a text without being part of it.
fn noise() -> impl Strategy<Value = Record> {
    prop_oneof![
        Just(Record::Other),
        any::<u16>().prop_map(|vk| record(true, 1, 0, vk)),
        (any::<u16>(), any::<u16>())
            .prop_filter("the release of Alt gives its character", |(_, vk)| {
                *vk != VK_MENU
            })
            .prop_map(|(unit, vk)| record(false, 1, unit, vk)),
        Just(record(false, 1, 0, VK_MENU)),
    ]
}

proptest! {
    /// Text encoded as records comes back as it was, whatever gives
    /// nothing stands between, and however the records are split.
    #[test]
    fn text_encoded_as_records_comes_back_as_it_was(
        chars in prop::collection::vec(any::<char>().prop_filter("unit 0 is no character", |c| *c != '\0'), 1..40),
        between in prop::collection::vec(noise(), 0..40),
        cut in any::<prop::sample::Index>(),
    ) {
        let text: String = chars.into_iter().collect();
        let mut between = between.into_iter();
        let mut records = Vec::new();
        for unit in text.encode_utf16() {
            records.push(down(unit));
            records.extend(between.next());
        }
        let (first, second) = records.split_at(cut.index(records.len() + 1));
        let mut translator = Translator::default();
        let mut outputs = translator.feed(first);
        outputs.extend(translator.feed(second));
        prop_assert_eq!(joined(outputs), [bytes(&text)]);
    }
}

/// Records of every kind, with halves of pairs and the Alt key often.
fn any_record() -> impl Strategy<Value = Record> {
    let unit = prop_oneof![any::<u16>(), 0xd800u16..=0xdfff, Just(0)];
    let virtual_key = prop_oneof![any::<u16>(), Just(VK_MENU)];
    prop_oneof![
        8 => (any::<bool>(), 0u16..5, unit, virtual_key)
            .prop_map(|(down, repeat, unit, vk)| record(down, repeat, unit, vk)),
        1 => Just(Record::Resize),
        1 => Just(Record::Other),
    ]
}

proptest! {
    /// Whatever the console says, however the records are split: no
    /// panic, UTF-8, the same as in one call, and a resize for a resize.
    #[test]
    fn any_records_give_utf_8_and_a_resize_each_however_split(
        records in prop::collection::vec(any_record(), 0..64),
        cut in any::<prop::sample::Index>(),
    ) {
        let (first, second) = records.split_at(cut.index(records.len() + 1));
        let mut translator = Translator::default();
        let mut outputs = translator.feed(first);
        outputs.extend(translator.feed(second));
        let mut all = Vec::new();
        for output in &outputs {
            if let Output::Bytes(bytes) = output {
                all.extend_from_slice(bytes);
            }
        }
        prop_assert!(std::str::from_utf8(&all).is_ok(), "{:?}", all);
        let resizes = records.iter().filter(|r| **r == Record::Resize).count();
        let given = outputs.iter().filter(|o| **o == Output::Resize).count();
        prop_assert_eq!(given, resizes);
        prop_assert_eq!(joined(outputs), translate(&records));
    }
}
