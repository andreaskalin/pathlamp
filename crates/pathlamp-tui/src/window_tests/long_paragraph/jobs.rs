//! The same with the pictures that the core draws, whose jobs end one after
//! another: those that wait are all laid out once no job is left, however the
//! last of them ends.

use pathlamp_term::{Caps, CellSize, ColorDepth, Images, query::Rgb};

use super::*;

/// One more than are never held back. A job draws a hundred at the most.
const LONG: usize = FEW + 1;

fn of_cells(width: u16, height: u16) -> Caps {
    Caps {
        images: Images::Kitty,
        cell_size: Some(CellSize { width, height }),
        color: ColorDepth::Rgb,
        ..caps()
    }
}

fn grey(of: u8) -> Rgb {
    Rgb {
        r: of,
        g: of,
        b: of,
    }
}

/// A viewer of `text` on a terminal with pictures, whose workers wait at the
/// door.
fn drawn_by_jobs(text: &str) -> Long {
    let caps = of_cells(9, 17);
    let mut client = Client::new_virtual(caps.clone());
    client.set_virtual_terminal(caps, Some(grey(200)));
    Long::on(text, client, SIZE, |_| Known::new())
}

impl Long {
    /// The drawing jobs that have ended, as far as the session has seen.
    fn ended(&mut self) -> usize {
        let jobs = self.view.session_mut().jobs_as_known().into_iter();
        let drawings = jobs.filter(|(_, command, _)| command == "doc.draw");
        let ended = drawings.filter(|(.., state)| *state != State::Running);
        ended.count()
    }

    /// Lets one worker in, and turns until its job has ended, its pictures were
    /// taken, and the next job is started if there is one.
    #[track_caller]
    fn let_one_end(&mut self) {
        assert!(self.is_busy(), "the premise");
        let before = self.ended();
        self.door.set(1);
        while self.ended() == before {
            self.go_on();
        }
        while !self.is_busy() && self.is_under_way() {
            self.go_on();
        }
    }

    /// Lets workers in, one at a time, until some pictures wait. The first may
    /// be that of the diagram.
    #[track_caller]
    fn let_in_until_some_wait(&mut self) {
        while self.waiting() == 0 {
            self.let_one_end();
        }
    }

    /// The terminal is another, and has said so.
    #[track_caller]
    fn answer(&mut self, caps: Caps, foreground: Rgb) {
        let client = self.view.front_end_mut();
        client.set_virtual_terminal(caps, Some(foreground));
        self.run("view.redraw", json!({}));
    }
}

/// A viewer of a long paragraph off the screen of which one job has drawn some,
/// which wait, and the next is held.
fn begun(text: &str) -> Long {
    let mut long = drawn_by_jobs(text);
    long.let_in_until_some_wait();
    assert_eq!(long.count().0, 0, "the premise");
    assert!(long.is_busy(), "the premise");
    long
}

#[test]
fn jobs_that_end_one_after_another_lay_the_paragraph_out_a_few_times() {
    let mut long = drawn_by_jobs(&below(0..600));
    long.layouts_of(0);
    let mut jobs = 0;
    while long.is_busy() {
        long.let_one_end();
        jobs += 1;
    }
    assert!(jobs >= 7, "{jobs} jobs");
    assert_eq!(long.count(), (600, 0));
    // Two hundred, as many again, and the last.
    let times = long.layouts_of(0);
    assert!(times <= 3, "{times} layouts for {jobs} jobs");
}

#[test]
fn the_last_come_when_the_last_job_has_ended() {
    let mut long = begun(&below(0..LONG));
    long.finish();
    assert_eq!(long.count(), (LONG, 0));
}

/// Such a job gives nothing that is new: the pictures known are the same.
#[test]
fn the_last_come_when_the_last_job_gives_nothing() {
    let wrong: String = (0..150)
        .map(|n| format!("or $\\nosuch_{{{n}}}$ is\n"))
        .collect();
    let mut long = begun(&format!(
        "{}{wrong}",
        below(0..100).trim_end().to_owned() + "\n"
    ));
    long.finish();
    assert_eq!(long.count(), (100, 0));
}

#[test]
fn the_last_come_when_the_last_jobs_fail_or_are_cancelled() {
    let mut long = begun(&below(0..LONG));
    let drawn = long.waiting();
    long.door.fails.store(true, Ordering::Relaxed);
    long.finish();
    assert_eq!(long.count(), (drawn, 0), "failed");

    let mut long = begun(&below(0..LONG));
    let drawn = long.waiting();
    while long.is_busy() {
        let jobs = long.view.session_mut().jobs_as_known();
        let running = jobs.iter().filter(|(.., state)| *state == State::Running);
        let jobs: Vec<String> = running.map(|(job, ..)| job.clone()).collect();
        for job in jobs {
            long.run("job.cancel", json!({ "job": job }));
        }
    }
    assert_eq!(long.count(), (drawn, 0), "cancelled");
}

/// Beyond the limit nothing is drawn that is not on the screen.
#[test]
fn the_last_come_when_the_pictures_are_at_their_limit() {
    let mut long = begun(&below(0..600));
    long.view.session_mut().limit_pictures(1);
    long.finish();
    let (laid_out, waiting) = long.count();
    assert!((50..600).contains(&laid_out), "{laid_out}");
    assert_eq!(waiting, 0);
}

#[test]
fn the_last_come_when_another_document_was_shown_meanwhile() {
    let mut long = begun(&below(0..LONG));
    let other = long.dir.path().join("other.md");
    std::fs::write(&other, format!("other $y$\n\n{}", words(3))).unwrap();
    long.run("doc.open", json!({ "path": other }));
    long.finish();
    long.door.shut();
    long.run("nav.back", json!({}));
    let (laid_out, waiting) = long.count();
    assert!(laid_out > 0 && waiting == 0, "{laid_out}, {waiting} wait");
    long.finish();
    assert_eq!(long.count(), (LONG, 0));
}

#[test]
fn the_last_come_when_drawings_were_off_meanwhile() {
    let mut long = begun(&below(0..LONG));
    for on in [false, true] {
        long.run("config.set", json!({"name": "view.draw", "value": on}));
        assert_eq!(long.count().0, 0, "none is on the screen");
        assert_eq!(long.waiting() > 0, on);
    }
    long.finish();
    assert_eq!(long.count(), (LONG, 0));
}

/// Of other cells no picture is right, and in another ink each has the size it
/// had.
#[test]
fn for_other_cells_all_go_in_that_turn_and_for_another_ink_none_does() {
    let mut long = drawn_by_jobs(&lines(0..400));
    while long.count().0 == 0 || long.waiting() == 0 {
        long.let_one_end();
    }
    let before = long.count();
    long.layouts_of(0);
    long.answer(of_cells(9, 17), grey(100));
    assert_eq!(long.count(), before);
    assert_eq!(long.layouts_of(0), 0);
    long.answer(of_cells(20, 40), grey(100));
    assert_eq!(long.count(), (0, 0));
    long.finish();
    assert_eq!(long.count(), (400, 0));
}
