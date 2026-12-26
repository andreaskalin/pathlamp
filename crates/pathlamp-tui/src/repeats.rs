//! What a key held down is not to do around a send.
//!
//! A terminal does not tell a key held down from one pressed again, but
//! that its repeats come close after each other. So there is one rule: for
//! [`PAUSE`] after a certain moment what comes again is dropped, and what
//! is dropped starts the pause anew ([`Pause`]). It holds for two things:
//!
//! * **a key**, the one that ran `view.send` or the pick in the list of
//!   panes, whichever it is ([`Repeats::claim`]). It is dropped from the
//!   moment that what it ran has put other keys in effect
//!   ([`Repeats::drop_held`]): the list has opened, where the key would be
//!   typed, or has closed, where it would follow a link. Any other key ends
//!   it at once.
//! * **a call** of `view.send`, wherever it comes from
//!   ([`Repeats::drops_call`]), after one that sent or opened the list.
//!
//! Only a key the client was given counts as held. What a script feeds or
//! runs has no key, and changes nothing of the one that is held.

use std::time::{Duration, Instant};

use pathlamp_core::Session;
use pathlamp_core::command::{RegisterError, Registry};
use pathlamp_keymap::Key;

/// Longer than a keyboard waits before the first repeat of a key.
const PAUSE: Duration = Duration::from_secs(1);

/// Until when what comes again is dropped, if it is.
#[derive(Default)]
struct Pause(Option<Instant>);

impl Pause {
    fn start(&mut self, now: Instant) {
        self.0 = Some(now + PAUSE);
    }

    /// Whether what comes `now` is dropped; the pause then starts anew.
    fn drops(&mut self, now: Instant) -> bool {
        let dropped = self.0.is_some_and(|end| now < end);
        if dropped {
            self.start(now);
        }
        dropped
    }
}

/// The key and the calls that are dropped when they come again.
pub(crate) struct Repeats {
    clock: fn() -> Instant,
    /// The key pressed last.
    last: Option<Key>,
    /// It, while its commands run.
    running: Option<Key>,
    /// The key that ran the last send or pick, until another is pressed or
    /// it is pressed anew.
    held: Option<Key>,
    /// Of `held`.
    key: Pause,
    calls: Pause,
}

impl Default for Repeats {
    fn default() -> Self {
        Repeats {
            clock: Instant::now,
            last: None,
            running: None,
            held: None,
            key: Pause::default(),
            calls: Pause::default(),
        }
    }
}

impl Repeats {
    /// `key` was pressed. Returns whether it is dropped.
    fn pressed(&mut self, key: Key) -> bool {
        let again = self.held == Some(key);
        if again && self.key.0.is_some() && self.key.drops((self.clock)()) {
            return true;
        }
        // Its pause not begun, it may be held down still: what it ran goes on.
        if !again || self.key.0.is_some() {
            self.held = None;
            self.key = Pause::default();
        }
        self.last = Some(key);
        self.running = Some(key);
        false
    }

    /// The command that runs now is a send or a pick: the key that ran it,
    /// if one did, is the one that may be held down.
    pub(crate) fn claim(&mut self) {
        if self.running.is_some() {
            self.held = self.running;
            self.key = Pause::default();
        }
    }

    /// From now on the key claimed is dropped when it comes again.
    pub(crate) fn drop_held(&mut self) {
        self.key.start((self.clock)());
    }

    /// Whether a call of `view.send` that comes now is dropped; it is
    /// also while a send is `under_way`.
    pub(crate) fn drops_call(&mut self, under_way: bool) -> bool {
        let now = (self.clock)();
        if under_way {
            self.calls.start(now);
        }
        self.calls.drops(now)
    }

    /// A call of `view.send` has sent or opened the list.
    pub(crate) fn called(&mut self) {
        self.calls.start((self.clock)());
    }
}

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.insert_state(Repeats::default())
}

fn repeats(session: &mut Session) -> &mut Repeats {
    session
        .state_mut::<Repeats>()
        .expect("the session has the view extension (pathlamp_tui::register)")
}

/// `key` was pressed, and its commands run next. Returns whether it is
/// dropped instead.
pub(crate) fn pressed(session: &mut Session, key: Key) -> bool {
    repeats(session).pressed(key)
}

/// No key came after the one pressed last, and its commands run now.
pub(crate) fn elapsed(session: &mut Session) {
    let repeats = repeats(session);
    repeats.running = repeats.last;
}

/// The commands of the key pressed last have run.
pub(crate) fn ran(session: &mut Session) {
    repeats(session).running = None;
}

/// [`Repeats::drop_held`], outside a command.
pub(crate) fn drop_held(session: &mut Session) {
    repeats(session).drop_held();
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use pathlamp_keymap::parse;

    use super::*;

    thread_local! {
        static NOW: Cell<Instant> = Cell::new(Instant::now());
    }

    fn repeats() -> Repeats {
        Repeats {
            clock: || NOW.get(),
            ..Repeats::default()
        }
    }

    fn pass(milliseconds: u64) {
        NOW.set(NOW.get() + Duration::from_millis(milliseconds));
    }

    /// Presses `key`, whose command is a send or a pick.
    fn send_by(repeats: &mut Repeats, key: &str) {
        assert!(!repeats.pressed(parse(key).unwrap()));
        repeats.claim();
        repeats.running = None;
    }

    #[test]
    fn a_key_is_dropped_until_a_second_without_it() {
        let mut repeats = repeats();
        let x = parse("x").unwrap();
        send_by(&mut repeats, "x");
        repeats.drop_held();
        for _ in 0..3 {
            pass(999);
            assert!(repeats.pressed(x));
        }
        pass(1000);
        assert!(!repeats.pressed(x));
        pass(1);
        assert!(!repeats.pressed(x), "it is over");
    }

    #[test]
    fn another_key_ends_it() {
        let mut repeats = repeats();
        send_by(&mut repeats, "x");
        repeats.drop_held();
        assert!(!repeats.pressed(parse("X").unwrap()));
        assert!(!repeats.pressed(parse("x").unwrap()));
    }

    #[test]
    fn a_key_is_dropped_only_from_the_moment_told() {
        let mut repeats = repeats();
        send_by(&mut repeats, "x");
        send_by(&mut repeats, "x");
        pass(5000);
        repeats.drop_held();
        assert!(repeats.pressed(parse("x").unwrap()));
    }

    #[test]
    fn a_key_pressed_after_the_one_that_sent_is_not_dropped_nor_is_that_one() {
        let mut repeats = repeats();
        send_by(&mut repeats, "x");
        assert!(!repeats.pressed(parse("j").unwrap()));
        repeats.drop_held();
        assert!(!repeats.pressed(parse("j").unwrap()));
        assert!(!repeats.pressed(parse("x").unwrap()));
    }

    #[test]
    fn a_key_held_while_its_send_is_under_way_is_dropped_once_it_has_ended() {
        let mut repeats = repeats();
        send_by(&mut repeats, "x");
        // A repeat that runs nothing: it only begins a longer sequence.
        assert!(!repeats.pressed(parse("x").unwrap()));
        repeats.running = None;
        repeats.drop_held();
        assert!(repeats.pressed(parse("x").unwrap()));
    }

    #[test]
    fn a_send_that_no_key_ran_leaves_the_key_held() {
        let mut repeats = repeats();
        send_by(&mut repeats, "x");
        repeats.drop_held();
        repeats.claim();
        assert!(repeats.pressed(parse("x").unwrap()));
    }

    #[test]
    fn what_no_key_ran_drops_no_key() {
        let mut repeats = repeats();
        assert!(!repeats.pressed(parse("x").unwrap()));
        repeats.running = None;
        repeats.claim();
        repeats.drop_held();
        assert!(!repeats.pressed(parse("x").unwrap()));
    }

    #[test]
    fn a_call_is_dropped_within_a_second_of_one_that_counts_or_was_dropped() {
        let mut repeats = repeats();
        assert!(!repeats.drops_call(false));
        assert!(!repeats.drops_call(false), "a refused call does not count");
        repeats.called();
        pass(999);
        assert!(repeats.drops_call(false));
        pass(999);
        assert!(repeats.drops_call(false));
        pass(1000);
        assert!(!repeats.drops_call(false));
        assert!(repeats.drops_call(true));
        pass(999);
        assert!(
            repeats.drops_call(false),
            "after one while a send was under way"
        );
    }
}
