//! Replies about pictures, whole or malformed, split between reads
//! anywhere and in pastes: none of them is ever a key, and the key after
//! them comes.

use pathlamp_term::input::{Decoder, Pending, Token};
use pathlamp_term::query::Reply;
use proptest::prelude::*;

const REPLIES: [&[u8]; 9] = [
    b"\x1b_Gi=31;OK\x1b\\",
    b"\x1b_Gi=31;ENOENT:qj \x07\x01\x1b\\",
    b"\x1b_Gi=99999999999;OK\x1b\\",
    b"\x1b_G\x1b\\",
    b"\x1b_Gi=31\xff\xfe;\x1b\\",
    b"\x1b[6;20;10t",
    b"\x1b[6;0;0t",
    b"\x1b[6;99999999;1t",
    b"\x1b[6;;t",
];

proptest! {
    #![proptest_config(ProptestConfig::with_cases(5000))]

    #[test]
    fn replies_in_any_pieces_are_never_keys_and_what_follows_comes(
        replies in prop::collection::vec(prop::sample::select(REPLIES.to_vec()), 1..5),
        in_paste in prop::bool::weighted(0.25),
        pieces in prop::collection::vec(1..10usize, 1..20),
    ) {
        let text = replies.concat();
        let mut bytes = if in_paste {
            [b"\x1b[200~", &text[..], b"\x1b[201~"].concat()
        } else {
            text.clone()
        };
        bytes.push(b'j');
        let mut decoder = Decoder::default();
        let mut tokens = Vec::new();
        let mut rest = &bytes[..];
        for piece in pieces.iter().cycle() {
            if rest.is_empty() {
                break;
            }
            let (now, later) = rest.split_at((*piece).min(rest.len()));
            decoder.feed(now);
            tokens.extend(decoder.by_ref());
            rest = later;
        }
        prop_assert_eq!(decoder.pending(), Pending::Nothing);
        let keys = tokens.iter().filter(|token| matches!(token, Token::Key(_)));
        prop_assert_eq!(keys.count(), 1, "{:?}", tokens);
        if in_paste {
            let paste = String::from_utf8_lossy(&text).into_owned();
            prop_assert!(tokens.contains(&Token::Paste(paste)));
        }
        for token in &tokens {
            if let Token::Reply(Reply::CellSize(Some(size))) = token {
                prop_assert!(size.width > 0 && size.height > 0);
            }
        }
    }
}
