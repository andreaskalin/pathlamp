//! What the tests of failed-git-job-says-so share: a viewer on `f.txt` of a
//! git repository, the ways to start a job in it, and its message line.
//!
//! The reader types a command at the `:` prompt or presses a key, which
//! come as the terminal's events; another client sends a request line, as
//! the socket hands it to the loop.

#![allow(dead_code)]

use std::path::Path;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use pathlamp_core::command::{
    CommandSpec, Error, Event as Published, Layer, RegisterError, Registry, Stability,
};
use pathlamp_core::config_files::{ConfigSpec, load};
use pathlamp_core::{GitLimits, Session, jobs};
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::git_support::Repo;
use crate::no_watch;

const TIMEOUT: Duration = Duration::from_secs(20);

/// Wide enough for a message with a path in it.
const SIZE: Size = Size {
    width: 240,
    height: 10,
};

fn caps() -> Caps {
    let overrides = Overrides {
        synchronized_output: Some(false),
        ..Overrides::default()
    };
    detect(&|_| None, &overrides).caps
}

#[derive(Deserialize, JsonSchema)]
struct FailsParams {
    /// The file whose appearance ends the job.
    gate: String,
    /// The message of its error.
    says: String,
}

/// `test.fails gate=FILE says=WORD`: a job of no namespace of pathlamp's,
/// which fails once the file is there.
fn fails(registry: &mut Registry) -> Result<(), RegisterError> {
    let spec = CommandSpec::new(
        "test.fails",
        Layer::Primitive,
        Stability::Internal,
        "Fails once its gate is there.",
    );
    jobs::register(registry, spec, |p: FailsParams| {
        Ok::<_, Error>(move |worker: &jobs::Worker| {
            let give_up = Instant::now() + TIMEOUT;
            while !Path::new(&p.gate).exists() && !worker.is_cancelled() && Instant::now() < give_up
            {
                std::thread::sleep(Duration::from_millis(5));
            }
            Err::<Value, _>(Error::internal("test.failed", p.says))
        })
    })
}

pub struct Viewer {
    view: EventLoop,
    finished: Receiver<Published>,
    pub repo: Repo,
}

impl Viewer {
    pub fn new() -> Viewer {
        Viewer::with_config("")
    }

    /// With `config` as the reader's configuration file.
    pub fn with_config(config: &str) -> Viewer {
        let mut repo = Repo::new("say");
        repo.write("f.txt", b"one\ntwo\n");
        repo.commit("Add f");
        repo.write("f.txt", b"one\nTWO\n");
        repo.write("new.txt", b"new\n");
        let file = repo.base().join("config.toml");
        std::fs::write(&file, config).unwrap();
        let mut session = Session::with_config(
            &[pathlamp_tui::register, fails],
            load(ConfigSpec {
                file: Some(file),
                ..ConfigSpec::default()
            }),
        );
        assert_eq!(session.config_issues(), []);
        session.set_cache_dir(None);
        no_watch::unwatched(&mut session);
        let finished = session.registry().bus().subscribe("job.finished");
        let mut view = EventLoop::new(session, Client::new_virtual(caps()), SIZE);
        view.open(&repo.path("f.txt"), Glyphs::Unicode).unwrap();
        view.draw().unwrap();
        Viewer {
            view,
            finished,
            repo,
        }
    }

    pub fn set_git_limits(&mut self, limits: GitLimits) {
        self.view.session_mut().set_git_limits(limits);
    }

    fn event(&mut self, event: Event) {
        self.view.sender().send(event).unwrap();
        self.view.turn().unwrap();
    }

    /// The reader presses a key.
    pub fn key(&mut self, notation: &str) {
        self.event(Event::Key(pathlamp_keymap::parse(notation).unwrap()));
    }

    /// The reader types `line` at the `:` prompt.
    pub fn type_command(&mut self, line: &str) {
        self.key(":");
        self.event(Event::Paste(line.to_owned()));
        self.key("enter");
    }

    /// Another client's request, through the socket; its result.
    pub fn request(&mut self, method: &str, params: Value) -> Value {
        let line = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
        let (reply, answer) = mpsc::channel();
        self.view
            .sender()
            .send(Event::Line {
                line: line.to_string(),
                reply,
            })
            .unwrap();
        // The end of a job can be a turn of its own.
        loop {
            self.view.turn().unwrap();
            if let Ok(answer) = answer.try_recv() {
                let mut answer: Value = serde_json::from_str(&answer).unwrap();
                assert_eq!(answer.get("error"), None, "{method}");
                return answer["result"].take();
            }
        }
    }

    /// Turns the loop until a job of `command` has ended; its status.
    #[track_caller]
    pub fn end_of(&mut self, command: &str) -> Value {
        let give_up = Instant::now() + TIMEOUT;
        loop {
            self.request("session.info", json!({}));
            let mut ended = self.finished.try_iter().map(|event| event.data);
            if let Some(status) = ended.find(|status| status["command"] == command) {
                return status;
            }
            assert!(Instant::now() < give_up, "no {command} ended");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Turns the loop until a job of `command` has failed; its message.
    #[track_caller]
    pub fn failure_of(&mut self, command: &str) -> String {
        let status = self.end_of(command);
        assert_eq!(status["state"], "error", "{status}");
        status["error"]["message"].as_str().unwrap().to_owned()
    }

    /// The row of the screen with the message.
    pub fn message_line(&mut self) -> String {
        let rows = self.request("view.render", json!({}))["lines"].take();
        let rows: Vec<String> = serde_json::from_value(rows).unwrap();
        rows.last().unwrap().clone()
    }

    #[track_caller]
    pub fn assert_says(&mut self, message: &str) {
        let line = self.message_line();
        assert!(line.contains(message), "not {message:?}, but {line:?}");
    }

    #[track_caller]
    pub fn assert_does_not_say(&mut self, message: &str) {
        let line = self.message_line();
        assert!(!line.contains(message), "{line:?}");
    }

    /// The path of the gate `name`, for `test.fails`.
    pub fn gate(&self, name: &str) -> String {
        self.repo.base().join(name).display().to_string()
    }
}
