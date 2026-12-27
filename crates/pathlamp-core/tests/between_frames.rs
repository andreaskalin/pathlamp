//! What a front end sends between two frames ([`FrontEnd::between_frames`]):
//! when the loop calls it, that it does not sleep past the time it was told,
//! that keys go first, and that such a call is no turn. The loop goes by a
//! time that moves only when it sleeps or the front end writes, so what it
//! does is known to the millisecond, and nothing here waits.

use std::collections::VecDeque;
use std::io;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use pathlamp_command::{CommandSpec, Context, Error, Layer, RegisterError, Registry, Stability};
use pathlamp_core::Session;
use pathlamp_core::runtime::{Again, Clock, Event, FrontEnd, Mouse, Runtime};
use pathlamp_keymap::parse;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

/// What `test.mark` ran with, in order.
#[derive(Default)]
struct Marks(Vec<String>);

#[derive(Deserialize, JsonSchema)]
struct MarkParams {
    text: String,
}

#[derive(Serialize, JsonSchema)]
struct MarkResult {}

/// `test.mark text=…`: records `text`.
fn mark(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.insert_state(Marks::default())?;
    registry.register_with_context(
        CommandSpec::new(
            "test.mark",
            Layer::Primitive,
            Stability::Internal,
            "Records `text`.",
        ),
        |context: &mut Context<'_, Marks>, p: MarkParams| {
            context.state_mut().0.push(p.text);
            Ok::<_, Error>(MarkResult {})
        },
    )
}

/// What the loop did, at a time in milliseconds since it began.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Did {
    /// It showed a frame, with what the keys had run until then.
    Frame(u64, String),
    /// It called `between_frames`.
    Between(u64),
    /// It had nothing to do until this time, or until an event.
    Sleep(u64, Option<u64>),
}

fn frame(at: u64, marks: &str) -> Did {
    Did::Frame(at, marks.to_owned())
}

fn between(at: u64) -> Did {
    Did::Between(at)
}

fn sleep(at: u64, until: impl Into<Option<u64>>) -> Did {
    Did::Sleep(at, until.into())
}

/// What the front end answers.
#[derive(Debug, Clone, Copy)]
enum Answer {
    Now,
    /// At this time, in milliseconds.
    At(u64),
    Idle,
}

/// The time, and all that comes with it.
struct World {
    start: Instant,
    now: Instant,
    /// What the reader does, and when; in order.
    script: VecDeque<(u64, Event<()>)>,
    events: Option<Sender<Event<()>>>,
    /// The answers of `between_frames`; [`Answer::Idle`] once there is none.
    answers: VecDeque<Answer>,
    did: Vec<Did>,
    /// Everything is over: the session was told to close.
    over: bool,
}

/// How long a call of `between_frames` that has something to send takes.
const SENDING: u64 = 5;

/// More than any test here takes, in calls of the loop.
const TOO_MANY: usize = 1000;

impl World {
    fn millis(&self, at: Instant) -> u64 {
        at.saturating_duration_since(self.start).as_millis() as u64
    }

    fn at(&self, millis: u64) -> Instant {
        self.start + Duration::from_millis(millis)
    }

    fn did(&mut self, what: impl FnOnce(u64) -> Did) {
        if !self.over {
            self.did.push(what(self.millis(self.now)));
            assert!(self.did.len() < TOO_MANY, "{:?}", &self.did[..20]);
        }
    }

    /// The time goes on to `until`, and what the script has until then
    /// happens.
    fn pass(&mut self, until: Instant) {
        self.now = self.now.max(until);
        while let Some((at, _)) = self.script.front()
            && self.at(*at) <= self.now
        {
            let (_, event) = self.script.pop_front().unwrap();
            self.send(event);
        }
    }

    fn send(&self, event: Event<()>) {
        self.events.as_ref().unwrap().send(event).unwrap();
    }
}

#[derive(Clone)]
struct Shared(Arc<Mutex<World>>);

impl Clock for Shared {
    fn now(&self) -> Instant {
        self.0.lock().unwrap().now
    }

    fn sleep(&mut self, until: Option<Instant>) {
        let mut world = self.0.lock().unwrap();
        let told = until.map(|until| world.millis(until));
        world.did(|now| Did::Sleep(now, told));
        let next = world.script.front().map(|(at, _)| world.at(*at));
        match until.into_iter().chain(next).min() {
            Some(time) => world.pass(time),
            // Nothing will ever happen again.
            None => {
                world.over = true;
                world.send(command("session.close", json!({})));
            }
        }
    }
}

impl FrontEnd for Shared {
    type Size = ();

    fn resize(&mut self, _: &mut Session, (): ()) {}

    fn dispatched(&mut self, _: &mut Session) -> bool {
        false
    }

    fn present(&mut self, session: &mut Session, _: bool) -> io::Result<()> {
        let marks = session.state_mut::<Marks>().unwrap().0.join(" ");
        self.0.lock().unwrap().did(|now| Did::Frame(now, marks));
        Ok(())
    }

    fn between_frames(&mut self) -> io::Result<Again> {
        let mut world = self.0.lock().unwrap();
        world.did(Did::Between);
        Ok(match world.answers.pop_front().unwrap_or(Answer::Idle) {
            Answer::Now => {
                let sent = world.now + Duration::from_millis(SENDING);
                world.pass(sent);
                Again::Now
            }
            Answer::At(at) => Again::At(world.at(at)),
            Answer::Idle => Again::Idle,
        })
    }
}

fn command(method: &str, params: serde_json::Value) -> Event<()> {
    Event::Command {
        method: method.into(),
        params,
        reply: None,
    }
}

fn key(notation: &str) -> Event<()> {
    Event::Key(parse(notation).unwrap())
}

/// A front end that gives `answers`, and a reader who does `script`: what
/// the loop did until nothing would ever happen again. `x` leaves the mark
/// x, `z` waits for another `z`, and leaves the mark z or zz.
fn run(answers: &[Answer], script: Vec<(u64, Event<()>)>) -> Vec<Did> {
    let mut session = Session::with_extensions(&[mark]);
    for keys in ["x", "z", "z z"] {
        let text = keys.replace(' ', "");
        let command = format!("test.mark text={text}");
        let params = json!({"context": "document", "keys": keys, "command": command});
        session.dispatch("keys.bind", params).unwrap();
    }
    let start = Instant::now();
    let shared = Shared(Arc::new(Mutex::new(World {
        start,
        now: start,
        script: script.into(),
        events: None,
        answers: answers.iter().copied().collect(),
        did: Vec::new(),
        over: false,
    })));
    let mut runtime = Runtime::new(session, shared.clone(), ());
    shared.0.lock().unwrap().events = Some(runtime.sender());
    runtime.set_clock(shared.clone());
    runtime.run().unwrap();
    let world = shared.0.lock().unwrap();
    world.did.clone()
}

/// How long a `z` waits for another, in milliseconds.
fn key_timeout() -> u64 {
    let did = run(&[], vec![(0, key("z"))]);
    let until = did.iter().find_map(|did| match did {
        Did::Sleep(0, until) => *until,
        _ => None,
    });
    until.expect("a z waits for another")
}

use Answer::{At, Idle, Now};

#[test]
fn what_is_to_be_sent_is_sent_from_the_first_frame_on_without_a_key() {
    assert_eq!(
        run(&[Now, Now, Now], vec![]),
        [
            frame(0, ""),
            between(0),
            between(5),
            between(10),
            between(15),
            sleep(15, None),
        ]
    );
}

#[test]
fn a_loop_with_nothing_to_send_sleeps_until_an_event_comes() {
    assert_eq!(run(&[], vec![]), [frame(0, ""), between(0), sleep(0, None)]);
}

#[test]
fn the_loop_wakes_up_once_at_the_time_it_was_told_and_then_sleeps() {
    assert_eq!(
        run(&[Now, At(105)], vec![]),
        [
            frame(0, ""),
            between(0),
            between(5),
            sleep(5, 105),
            between(105),
            sleep(105, None),
        ]
    );
}

#[test]
fn a_time_that_has_passed_already_is_now() {
    assert_eq!(
        run(&[Now, At(3), At(5)], vec![]),
        [
            frame(0, ""),
            between(0),
            between(5),
            between(5),
            between(5),
            sleep(5, None),
        ]
    );
}

#[test]
fn a_key_typed_while_something_is_sent_is_shown_in_the_next_frame() {
    assert_eq!(
        run(&[Now, Now, Now, Now], vec![(7, key("x"))]),
        [
            frame(0, ""),
            between(0),
            between(5),
            frame(10, "x"),
            between(10),
            between(15),
            between(20),
            sleep(20, None),
        ]
    );
}

#[test]
fn all_that_was_typed_meanwhile_is_shown_in_one_frame() {
    let typed = vec![(1, key("x")), (2, key("x")), (4, key("x"))];
    assert_eq!(
        run(&[Now], typed),
        [
            frame(0, ""),
            between(0),
            frame(5, "x x x"),
            between(5),
            sleep(5, None),
        ]
    );
}

/// After the frame the front end may want another time, or none.
#[test]
fn a_key_typed_before_the_time_that_was_told_is_shown_at_once() {
    assert_eq!(
        run(&[At(100), At(130)], vec![(30, key("x"))]),
        [
            frame(0, ""),
            between(0),
            sleep(0, 100),
            frame(30, "x"),
            between(30),
            sleep(30, 130),
            between(130),
            sleep(130, None),
        ]
    );
    assert_eq!(
        run(&[At(100), Idle], vec![(30, key("x"))]),
        [
            frame(0, ""),
            between(0),
            sleep(0, 100),
            frame(30, "x"),
            between(30),
            sleep(30, None),
        ]
    );
}

/// Nobody has a use for the click, and nothing is shown.
#[test]
fn it_is_called_after_a_turn_that_showed_nothing_too() {
    let nothing = Event::Mouse(Mouse::Wheel {
        down: true,
        col: 1,
        row: 1,
    });
    assert_eq!(
        run(&[Idle, Now], vec![(30, nothing)]),
        [
            frame(0, ""),
            between(0),
            sleep(0, None),
            between(30),
            between(35),
            sleep(35, None),
        ]
    );
}

#[test]
fn a_half_typed_key_sequence_ends_at_its_own_time_while_something_is_sent() {
    let typed = 2;
    let due = typed + key_timeout();
    let did = run(&[Now; 40], vec![(typed, key("z"))]);
    let run_at = did.iter().find_map(|did| match did {
        Did::Frame(at, marks) if marks == "z" => Some(*at),
        _ => None,
    });
    let run_at = run_at.unwrap_or_else(|| panic!("the key never ran: {did:?}"));
    assert!(run_at >= due, "the key ran at {run_at}, before {due}");
    assert!(run_at < due + SENDING, "the key ran at {run_at}, due {due}");
    // Until then it goes on being sent, and after it.
    let calls: Vec<u64> = did
        .iter()
        .filter_map(|did| match did {
            Did::Between(at) => Some(*at),
            _ => None,
        })
        .collect();
    assert!(
        (0..=200).step_by(5).all(|at| calls.contains(&at)),
        "{did:?}"
    );
}

/// A front end whose clock is not the loop's: it wants to go on at 30, which
/// for itself never comes. It is asked again only after the next event.
#[test]
fn a_front_end_for_which_the_time_it_named_never_comes_is_not_called_for_ever() {
    assert_eq!(
        run(&[At(30); 100], vec![(50, key("x"))]),
        [
            frame(0, ""),
            between(0),
            sleep(0, 30),
            between(30),
            sleep(30, None),
            frame(50, "x"),
            between(50),
            between(50),
            sleep(50, None),
        ]
    );
}

#[test]
fn a_time_to_send_at_does_not_end_a_half_typed_key_sequence() {
    let due = 10 + key_timeout();
    assert!(due > 40);
    assert_eq!(
        run(&[At(30), At(30), At(40)], vec![(10, key("z"))]),
        [
            frame(0, ""),
            between(0),
            sleep(0, 30),
            // The keys typed are shown.
            frame(10, ""),
            between(10),
            sleep(10, 30),
            between(30),
            sleep(30, 40),
            between(40),
            sleep(40, due),
            frame(due, "z"),
            between(due),
            sleep(due, None),
        ]
    );
}

#[test]
fn a_half_typed_key_sequence_does_not_wait_for_a_later_time_to_send_at() {
    let due = 10 + key_timeout();
    let later = due + 100;
    assert_eq!(
        run(&[At(later), At(later), At(later)], vec![(10, key("z"))]),
        [
            frame(0, ""),
            between(0),
            sleep(0, later),
            frame(10, ""),
            between(10),
            sleep(10, due),
            frame(due, "z"),
            between(due),
            sleep(due, later),
            between(later),
            sleep(later, None),
        ]
    );
}

#[test]
fn a_key_sequence_typed_to_its_end_while_something_is_sent_is_that_sequence() {
    let did = run(&[Now; 10], vec![(2, key("z")), (22, key("z"))]);
    assert_eq!(did.last(), Some(&sleep(50, None)));
    assert!(did.contains(&frame(25, "zz")), "{did:?}");
    assert!(!did.contains(&frame(25, "z")), "{did:?}");
    assert_eq!(
        did.iter()
            .filter(|did| matches!(did, Did::Between(_)))
            .count(),
        11
    );
}

/// A front end of the real time, which wants what `answers` say, in
/// milliseconds from the call on, and then closes the session.
struct Real {
    answers: VecDeque<Option<u64>>,
    events: Option<Sender<Event<()>>>,
    calls: Vec<Instant>,
    fails: bool,
}

impl FrontEnd for Real {
    type Size = ();

    fn resize(&mut self, _: &mut Session, (): ()) {}

    fn dispatched(&mut self, _: &mut Session) -> bool {
        false
    }

    fn present(&mut self, _: &mut Session, _: bool) -> io::Result<()> {
        Ok(())
    }

    fn between_frames(&mut self) -> io::Result<Again> {
        if self.fails {
            return Err(io::Error::other("the terminal is gone"));
        }
        let now = Instant::now();
        self.calls.push(now);
        Ok(match self.answers.pop_front() {
            Some(Some(millis)) => Again::At(now + Duration::from_millis(millis)),
            Some(None) => Again::Now,
            None => {
                let close = command("session.close", json!({}));
                self.events.as_ref().unwrap().send(close).unwrap();
                Again::Idle
            }
        })
    }
}

/// A loop over it, which is ended after a while if it does not end itself.
fn real(answers: &[Option<u64>], fails: bool) -> Runtime<Real> {
    let front_end = Real {
        answers: answers.iter().copied().collect(),
        events: None,
        calls: Vec::new(),
        fails,
    };
    let mut runtime = Runtime::new(Session::new(), front_end, ());
    let sender = runtime.sender();
    runtime.front_end_mut().events = Some(sender.clone());
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(10));
        // Nobody listens when it has ended.
        let _ = sender.send(command("session.close", json!({})));
    });
    runtime
}

/// The time the others go by is made for them.
#[test]
fn in_the_real_time_the_loop_wakes_up_by_itself_too_and_not_before_it_was_told() {
    let front_end = real(&[None, Some(30), None], false).run().unwrap();
    let calls = front_end.calls;
    assert!(calls.len() >= 4, "{} calls", calls.len());
    let slept = calls[2] - calls[1];
    assert!(slept >= Duration::from_millis(30), "{slept:?}");
}

#[test]
fn a_front_end_that_cannot_send_ends_the_loop_with_its_error() {
    let ended = real(&[], true).run();
    let error = ended.err().expect("an error");
    assert_eq!(error.to_string(), "the terminal is gone");
}
