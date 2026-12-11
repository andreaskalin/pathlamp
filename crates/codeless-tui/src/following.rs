//! Whether the session follows an agent, for the status line: it says
//! `follow` while `user.follow` is on and `follow paused` while it is
//! paused. The client asks `user.follow` (without a `state`, which only
//! reports) after each command and keeps the answer.

use codeless_core::Session;
use serde_json::{Value, json};

use crate::view::ViewState;

/// What `user.follow` last said.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Following {
    #[default]
    Off,
    On,
    Paused,
}

impl Following {
    /// The status line's word, when following is on.
    pub(crate) fn word(self) -> Option<&'static str> {
        match self {
            Following::Off => None,
            Following::On => Some("follow"),
            Following::Paused => Some("follow paused"),
        }
    }

    fn of(answer: &Value) -> Self {
        match (answer["following"] == true, answer["paused"] == true) {
            (false, _) => Following::Off,
            (true, false) => Following::On,
            (true, true) => Following::Paused,
        }
    }
}

/// Asks the session whether it follows. A session whose `user.follow`
/// is gone or fails follows nothing.
pub(crate) fn refresh(session: &mut Session) {
    let state = session
        .dispatch("user.follow", json!({}))
        .map_or(Following::Off, |answer| Following::of(&answer));
    session
        .state_mut::<ViewState>()
        .expect("the session has the view extension (codeless_tui::register)")
        .following = state;
}
