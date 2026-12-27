//! When a call of git has been waited for long enough, by what is seen of
//! the git that runs ([`progress`](pathlamp_platform::progress)).

use std::time::Duration;

use pathlamp_platform::progress::Look;

use super::git::GitLimits;

/// How often git is looked at, and when for the first time: most calls
/// have ended by then. A longer time between two questions to [`Patience`]
/// counts as this: pathlamp was stopped meanwhile, or the machine is busy,
/// and git got no further for that.
pub(super) const LOOK: Duration = Duration::from_secs(1);

/// What a call of git is for, which says how long it may take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Purpose {
    /// A question before the call that the reader asked for.
    Question,
    /// That call.
    Answer,
}

/// The patience with one call.
pub(super) struct Patience {
    limits: GitLimits,
    purpose: Purpose,
    /// The time since the start for a question, else since the last look.
    passed: Duration,
    last: Option<Look>,
    /// The time without work of git's own.
    still: Duration,
    /// Of that, the time since a child was last seen.
    alone: Duration,
}

impl Patience {
    pub(super) fn new(limits: GitLimits, purpose: Purpose) -> Patience {
        Patience {
            limits,
            purpose,
            passed: Duration::ZERO,
            last: None,
            still: Duration::ZERO,
            alone: Duration::ZERO,
        }
    }

    /// Whether it has run out now that `passed` has passed since the last
    /// time this was asked, or since the start: the limit that did. `look`
    /// is asked at most once in each [`LOOK`], and not at all for a
    /// question; where it does not tell, the patience has no end.
    pub(super) fn has_run_out(
        &mut self,
        passed: Duration,
        look: impl FnOnce() -> Option<Look>,
    ) -> Option<Duration> {
        self.passed += passed.min(LOOK);
        if self.purpose == Purpose::Question {
            let limit = self.limits.question;
            return (self.passed >= limit).then_some(limit);
        }
        if self.passed < LOOK {
            return None;
        }
        let passed = std::mem::take(&mut self.passed);
        let last = std::mem::replace(&mut self.last, look());
        let now = self.last?;
        match last {
            Some(last) if last.worked == now.worked => {
                self.still += passed;
                // A child seen last time ran for some of the time since.
                if now.child_runs || last.child_runs {
                    self.alone = Duration::ZERO;
                } else {
                    self.alone += passed;
                }
            }
            _ => {
                self.still = Duration::ZERO;
                self.alone = Duration::ZERO;
            }
        }
        let (waited, limit) = if now.child_runs {
            (self.still, self.limits.helped)
        } else {
            (self.alone, self.limits.idle)
        };
        (waited >= limit).then_some(limit)
    }
}

#[cfg(test)]
mod tests {
    use pathlamp_platform::progress::Worked;

    use super::*;

    const LIMITS: GitLimits = GitLimits {
        question: Duration::from_secs(10),
        idle: Duration::from_secs(30),
        helped: Duration::from_secs(600),
    };

    /// Asks each second what `seen` says of that second, the work done
    /// until then and whether a child runs: the second in which the
    /// patience ran out, and the limit, in seconds.
    fn runs_out(purpose: Purpose, seen: impl Fn(u64) -> Option<(u64, bool)>) -> Option<(u64, u64)> {
        let mut patience = Patience::new(LIMITS, purpose);
        (1..5000).find_map(|second| {
            let look = || {
                seen(second).map(|(worked, child_runs)| Look {
                    worked: Worked([worked, 0]),
                    child_runs,
                })
            };
            let limit = patience.has_run_out(Duration::from_secs(1), look)?;
            Some((second, limit.as_secs()))
        })
    }

    #[test]
    fn a_question_has_its_time_whatever_git_does() {
        let busy = runs_out(Purpose::Question, |second| Some((second, true)));
        assert_eq!(busy, Some((10, 10)));
    }

    /// The first look only shows where git is.
    #[test]
    fn a_git_that_does_nothing_has_the_time_without_work() {
        let still = runs_out(Purpose::Answer, |_| Some((7, false)));
        assert_eq!(still, Some((31, 30)));
    }

    #[test]
    fn a_git_that_works_now_and_then_is_waited_for() {
        let slow = runs_out(Purpose::Answer, |second| Some((second / 29, false)));
        assert_eq!(slow, None);
        let stops = runs_out(Purpose::Answer, |second| Some((second.min(100), false)));
        assert_eq!(stops, Some((130, 30)));
    }

    #[test]
    fn a_git_with_a_child_has_longer_and_no_more() {
        let helped = runs_out(Purpose::Answer, |_| Some((7, true)));
        assert_eq!(helped, Some((601, 600)));
    }

    /// The child is seen for the last time at second 100, and may have run
    /// until just before second 101.
    #[test]
    fn after_the_child_the_time_without_work_counts_from_its_end() {
        let after = runs_out(Purpose::Answer, |second| Some((7, second <= 100)));
        assert_eq!(after, Some((131, 30)));
    }

    /// A git that gets on beside a filter that stays running is not cut
    /// off, however long it takes.
    #[test]
    fn work_of_gits_own_starts_the_longer_time_anew_while_a_child_runs() {
        let works = runs_out(Purpose::Answer, |second| Some((second / 599, true)));
        assert_eq!(works, None);
        let stops = runs_out(Purpose::Answer, |second| Some((second.min(1000), true)));
        assert_eq!(stops, Some((1600, 600)));
    }

    #[test]
    fn without_a_system_that_tells_only_a_question_ends() {
        assert_eq!(runs_out(Purpose::Answer, |_| None), None);
        assert_eq!(runs_out(Purpose::Question, |_| None), Some((10, 10)));
    }

    #[test]
    fn git_is_looked_at_once_a_second() {
        let mut patience = Patience::new(LIMITS, Purpose::Answer);
        let mut looks = 0;
        for _ in 0..200 {
            patience.has_run_out(Duration::from_millis(50), || {
                looks += 1;
                None
            });
        }
        assert_eq!(looks, 10);
    }

    /// `pathlamp` in a shell can be stopped, and git with it or not.
    #[test]
    fn the_time_in_which_pathlamp_was_stopped_does_not_count() {
        let hour = Duration::from_secs(3600);
        let mut question = Patience::new(LIMITS, Purpose::Question);
        assert_eq!(question.has_run_out(hour, || None), None);
        let mut answer = Patience::new(LIMITS, Purpose::Answer);
        let still = Look {
            worked: Worked([7, 0]),
            child_runs: false,
        };
        for _ in 0..3 {
            assert_eq!(answer.has_run_out(hour, || Some(still)), None);
        }
    }
}
