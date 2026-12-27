//! `user.follow`: follow mode. Each change the feed publishes moves the
//! session to the place that changed, as `nav.goto` does, so that
//! `nav.back` returns to where the reader was.
//!
//! The consumer is [`act`], which the turn's drain runs on what the
//! change feed ([`super::changes`]) has just published: a drain that
//! published several changes gives one jump, to the last that is not
//! `removed`. A jump that fails (a file that cannot be opened) is
//! skipped, and following goes on. Any key pauses ([`Follow::key`], called where
//! keys are resolved); a mouse gesture that did something
//! pauses through the viewer, which dispatches `user.follow
//! state=pause`.
//!
//! Shipped in the `user` namespace (`user::SHIPPED`): a declaration
//! `[commands.follow]` replaces it.

use pathlamp_command::{CommandSpec, Context, Error, Layer, RegisterError, Registry, Stability};
use pathlamp_fs::ChangeKind;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::changes::Published;

const NAME: &str = "user.follow";

/// Follow mode's slot.
#[derive(Default)]
pub(super) struct Follow {
    following: bool,
    paused: bool,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum State {
    Start,
    Stop,
    Pause,
    Resume,
}

#[derive(Deserialize, JsonSchema)]
struct Params {
    /// `start`, `stop`, `pause` or `resume`; omitted: only report.
    state: Option<State>,
}

/// What `user.follow` says.
#[derive(Serialize, JsonSchema)]
struct FollowResult {
    /// Follow mode is on (started and not stopped).
    following: bool,
    /// On, but not acting on changes.
    paused: bool,
}

impl Follow {
    /// A key is about to be resolved: pauses following, if it is on.
    pub(super) fn key(&mut self) {
        if self.following {
            self.paused = true;
        }
    }

    fn status(&self) -> FollowResult {
        FollowResult {
            following: self.following,
            paused: self.paused,
        }
    }
}

/// Whether follow mode is on and whether it is paused, read from the
/// slot without running a command (a declaration `[commands.follow]`
/// replaces the command, and a client must not run it to look).
pub(super) fn state(registry: &Registry) -> (bool, bool) {
    registry
        .state::<Follow>()
        .map_or((false, false), |follow| (follow.following, follow.paused))
}

/// Registers `user.follow`, and its slot the first time. Called again
/// when a declaration of the same name is removed.
pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    if registry.state::<Follow>().is_none() {
        registry.insert_state(Follow::default())?;
    }
    registry.register_with_context(
        CommandSpec::new(
            NAME,
            Layer::Session,
            Stability::Unstable,
            "Follow mode. `state=start` starts the change feed as \
             `user.changes state=start` does, if it is not running, and \
             from then on moves the session, as `nav.goto` does, to the \
             place each change the feed publishes puts at: one jump \
             (a history entry) for the changes of one batch, to the last \
             that was not removed; a file that cannot be opened is \
             skipped. `state=pause` keeps following on but stops acting \
             on changes, `state=resume` acts on the next one, and \
             `state=stop` ends following (the feed keeps running; stop it \
             with `user.changes state=stop`). Any key typed (`keys.feed` \
             or the viewer's keys) pauses; so does a mouse gesture that \
             did something, in the viewer. `pause` and `resume` while not \
             following are 1002 `follow.not_following`. Every call \
             returns `following` and `paused`; with no `state` it only \
             reports. 1004 `changes.unwatchable` when the root cannot be \
             watched. A declaration `[commands.follow]` replaces this \
             command.",
        ),
        |context: &mut Context<'_, Follow>, p: Params| -> Result<FollowResult, Error> {
            match p.state {
                Some(State::Start) => {
                    context.dispatch("user.changes", json!({"state": "start"}))?;
                    let follow = context.state_mut();
                    follow.following = true;
                    follow.paused = false;
                }
                Some(State::Stop) => {
                    let follow = context.state_mut();
                    follow.following = false;
                    follow.paused = false;
                }
                Some(State::Pause) => set_paused(context.state_mut(), true)?,
                Some(State::Resume) => set_paused(context.state_mut(), false)?,
                None => {}
            }
            Ok(context.state_mut().status())
        },
    )
}

fn set_paused(follow: &mut Follow, paused: bool) -> Result<(), Error> {
    if !follow.following {
        return Err(Error::nothing_to_do(
            "follow.not_following",
            "follow mode is not on; `user.follow state=start` starts it",
        ));
    }
    follow.paused = paused;
    Ok(())
}

/// Moves to the last of `published` that is not `removed`, when
/// following and not paused. Called by the drain with what it just
/// published.
pub(super) fn act(registry: &mut Registry, published: &[Published]) {
    if !registry
        .state::<Follow>()
        .is_some_and(|follow| follow.following && !follow.paused)
    {
        return;
    }
    let Some(last) = published
        .iter()
        .rev()
        .find(|change| change.kind != ChangeKind::Removed)
    else {
        return;
    };
    // One that has become a pipe is skipped, as one that cannot be opened.
    if super::doc::check_untyped(registry, &last.path).is_err() {
        return;
    }
    let mut params = json!({"path": last.path});
    if let Some(line) = last.line {
        params["line"] = json!(line);
    }
    // A file that cannot be opened is skipped; following goes on.
    let _ = registry.dispatch("nav.goto", params);
}
