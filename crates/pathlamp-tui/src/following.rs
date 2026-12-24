//! Whether the session follows an agent, for the status line: it says
//! `follow` while `user.follow` is on and `follow paused` while it is
//! paused. After each command the client reads the session's follow state
//! (`Session::follow_state`) and keeps it.

use pathlamp_core::Session;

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

    fn of((following, paused): (bool, bool)) -> Self {
        match (following, paused) {
            (false, _) => Following::Off,
            (true, false) => Following::On,
            (true, true) => Following::Paused,
        }
    }
}

/// Whether `view` has what [`refresh`] would read from the session,
/// whose `Session::follow_state` is `state`.
pub(crate) fn is_known(view: &ViewState, state: (bool, bool)) -> bool {
    view.following == Following::of(state)
}

/// Reads from the session whether it follows. It runs no command: a
/// declaration `[commands.follow]` replaces `user.follow`, and then
/// nothing starts following.
pub(crate) fn refresh(session: &mut Session) {
    let state = Following::of(session.follow_state());
    session
        .state_mut::<ViewState>()
        .expect("the session has the view extension (pathlamp_tui::register)")
        .following = state;
}
