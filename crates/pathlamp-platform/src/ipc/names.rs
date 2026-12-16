//! What a Windows listener knows of its pipe: the name it serves, the
//! instance a client connects to next, and the instances of former
//! names that a client connected to before a rename. The Win32 calls
//! are the caller's, passed in as closures, so that these rules are
//! tested on every platform.
//!
//! A pipe cannot be renamed: a rename binds the new name first, then
//! closes the old name's waiting instance, unless a client is connected
//! to it already; that one is kept, for the next accept to return. The
//! generation counts renames: an accept that waits on an instance taken
//! before a rename gives it back to be closed, not to wait on again.

use std::collections::VecDeque;
use std::io;
use std::path::{Path, PathBuf};

/// What an accept is to do with the instance it takes.
#[derive(Debug, PartialEq)]
pub(crate) enum Taken<H> {
    /// A client connected to it before a rename: it is returned as is.
    Connected(H),
    /// It waits for a client, taken at this generation.
    Waiting(H, u64),
    /// There is none: the listener is closed.
    Closed,
}

pub(crate) struct Names<H> {
    path: PathBuf,
    /// The instance of the current name a client connects to next;
    /// `None` while an accept waits on it, and once closed.
    pending: Option<H>,
    /// Instances of former names a client connected to, oldest first.
    connected: VecDeque<H>,
    generation: u64,
    /// The generation of the instance an accept waits on, if one does.
    taken: Option<u64>,
    closed: bool,
}

impl<H> Names<H> {
    /// The names of a listener bound at `path`, whose first instance is
    /// `first`.
    pub(crate) fn new(path: PathBuf, first: H) -> Names<H> {
        Names {
            path,
            pending: Some(first),
            connected: VecDeque::new(),
            generation: 0,
            taken: None,
            closed: false,
        }
    }

    /// The name served now.
    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    /// The instance for an accept: one a client connected to before a
    /// rename first, else the pending one, which waits for a client.
    pub(crate) fn take(&mut self) -> Taken<H> {
        if let Some(instance) = self.connected.pop_front() {
            return Taken::Connected(instance);
        }
        match self.pending.take() {
            Some(instance) => {
                self.taken = Some(self.generation);
                Taken::Waiting(instance, self.generation)
            }
            None => Taken::Closed,
        }
    }

    /// Gives back an instance taken at `generation` that no client is
    /// connected to: it is pending again while the name is the one it
    /// was taken under, and dropped (closed) after a rename or a close.
    pub(crate) fn give_back(&mut self, instance: H, generation: u64) {
        self.taken = None;
        if self.current(generation) {
            self.pending = Some(instance);
        }
    }

    /// A client connected to `instance`, taken at `generation`: it is
    /// returned, to be served. While the name is the one it was taken
    /// under, `next` first makes the instance that replaces it under
    /// that name; when `next` fails, `instance` stays pending (the next
    /// accept returns it) and the error is returned.
    pub(crate) fn connected(
        &mut self,
        instance: H,
        generation: u64,
        next: impl FnOnce(&Path) -> io::Result<H>,
    ) -> io::Result<H> {
        self.taken = None;
        if !self.current(generation) {
            return Ok(instance);
        }
        match next(&self.path) {
            Ok(next) => {
                self.pending = Some(next);
                Ok(instance)
            }
            Err(error) => {
                self.pending = Some(instance);
                Err(error)
            }
        }
    }

    /// Renames to `to`: `bind` makes the first instance of the new name,
    /// then the pending instance of the old name is closed, unless
    /// `client` says one is connected to it, which is kept for an accept
    /// to return. `Ok(true)` when the name changed: an accept waiting on
    /// an instance of the old name is to stop waiting. `to` the current
    /// name changes nothing; an error of `bind` or `client` is returned
    /// and changes nothing either; a closed listener is
    /// [`io::ErrorKind::NotFound`].
    pub(crate) fn rename(
        &mut self,
        to: &Path,
        bind: impl FnOnce(&Path) -> io::Result<H>,
        client: impl FnOnce(&H) -> io::Result<bool>,
    ) -> io::Result<bool> {
        if self.closed {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "the listener is closed",
            ));
        }
        if to == self.path {
            return Ok(false);
        }
        let new = bind(to)?;
        let connected = match &self.pending {
            Some(old) => client(old)?,
            None => false,
        };
        let old = self.pending.replace(new);
        if connected {
            self.connected.extend(old);
        }
        self.path = to.to_owned();
        self.generation += 1;
        Ok(true)
    }

    /// Closes every instance it holds, for a listener that is dropped:
    /// an [`Endpoint`](super::Endpoint) may outlive it, and must not keep
    /// its name served. Nothing is taken or renamed after.
    pub(crate) fn close(&mut self) {
        self.closed = true;
        self.connected.clear();
        self.pending = None;
    }

    /// Whether an accept still holds an instance of a former name: a
    /// rename waits for it to be given back, and so closed, so that the
    /// old name is no longer served when the rename returns.
    pub(crate) fn holds_former(&self) -> bool {
        self.taken.is_some_and(|taken| taken != self.generation)
    }

    /// Whether an instance taken at `generation` is still of the name
    /// served, with the listener open.
    fn current(&self, generation: u64) -> bool {
        generation == self.generation && !self.closed
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;

    /// An instance that notes in a shared log when it is closed.
    #[derive(Debug)]
    struct Instance {
        name: &'static str,
        log: Rc<RefCell<Vec<&'static str>>>,
    }

    impl PartialEq for Instance {
        fn eq(&self, other: &Instance) -> bool {
            self.name == other.name
        }
    }

    impl Drop for Instance {
        fn drop(&mut self) {
            self.log.borrow_mut().push(self.name);
        }
    }

    struct Pipes {
        log: Rc<RefCell<Vec<&'static str>>>,
    }

    impl Pipes {
        fn new() -> Pipes {
            Pipes { log: Rc::default() }
        }

        fn instance(&self, name: &'static str) -> Instance {
            Instance {
                name,
                log: Rc::clone(&self.log),
            }
        }

        fn closed(&self) -> Vec<&'static str> {
            self.log.borrow().clone()
        }
    }

    fn waiting(taken: Taken<Instance>) -> (Instance, u64) {
        match taken {
            Taken::Waiting(instance, generation) => (instance, generation),
            other => panic!("not waiting: {other:?}"),
        }
    }

    #[test]
    fn a_new_listener_serves_its_path_and_waits_on_its_first_instance() {
        let pipes = Pipes::new();
        let mut names = Names::new(PathBuf::from("old"), pipes.instance("first"));
        assert_eq!(names.path(), Path::new("old"));
        let (instance, _) = waiting(names.take());
        assert_eq!(instance.name, "first");
    }

    #[test]
    fn an_instance_given_back_under_the_same_name_is_waited_on_again() {
        let pipes = Pipes::new();
        let mut names = Names::new(PathBuf::from("old"), pipes.instance("first"));
        let (instance, generation) = waiting(names.take());
        names.give_back(instance, generation);
        assert!(pipes.closed().is_empty());
        let (instance, _) = waiting(names.take());
        assert_eq!(instance.name, "first");
    }

    #[test]
    fn a_connected_instance_is_replaced_by_a_new_one_of_the_same_name() {
        let pipes = Pipes::new();
        let mut names = Names::new(PathBuf::from("old"), pipes.instance("first"));
        let (instance, generation) = waiting(names.take());
        let served = names
            .connected(instance, generation, |path| {
                assert_eq!(path, Path::new("old"));
                Ok(pipes.instance("second"))
            })
            .unwrap();
        assert_eq!(served.name, "first");
        let (next, _) = waiting(names.take());
        assert_eq!(next.name, "second");
        assert!(pipes.closed().is_empty());
    }

    #[test]
    fn when_no_new_instance_can_be_made_the_connected_one_stays_pending() {
        let pipes = Pipes::new();
        let mut names = Names::new(PathBuf::from("old"), pipes.instance("first"));
        let (instance, generation) = waiting(names.take());
        let error = names
            .connected(instance, generation, |_| Err(io::Error::other("no more")))
            .err()
            .expect("the error of next");
        assert_eq!(error.to_string(), "no more");
        assert!(pipes.closed().is_empty());
        let (again, _) = waiting(names.take());
        assert_eq!(again.name, "first");
    }

    fn renamed(names: &mut Names<Instance>, pipes: &Pipes, to: &'static str, client: bool) {
        let changed = names
            .rename(Path::new(to), |_| Ok(pipes.instance(to)), |_| Ok(client))
            .unwrap();
        assert!(changed);
    }

    #[test]
    fn a_rename_binds_the_new_name_first_then_closes_the_old_waiting_instance() {
        let pipes = Pipes::new();
        let mut names = Names::new(PathBuf::from("old"), pipes.instance("first"));
        let changed = names
            .rename(
                Path::new("new"),
                |path| {
                    assert_eq!(path, Path::new("new"));
                    assert!(pipes.closed().is_empty(), "closed before the bind");
                    Ok(pipes.instance("new"))
                },
                |old| {
                    assert_eq!(old.name, "first");
                    Ok(false)
                },
            )
            .unwrap();
        assert!(changed);
        assert_eq!(pipes.closed(), ["first"]);
        assert_eq!(names.path(), Path::new("new"));
        let (instance, _) = waiting(names.take());
        assert_eq!(instance.name, "new");
    }

    #[test]
    fn an_old_instance_a_client_connected_to_is_kept_and_returned_first() {
        let pipes = Pipes::new();
        let mut names = Names::new(PathBuf::from("old"), pipes.instance("first"));
        renamed(&mut names, &pipes, "new", true);
        assert!(pipes.closed().is_empty());
        match names.take() {
            Taken::Connected(instance) => assert_eq!(instance.name, "first"),
            other => panic!("not the connected one: {other:?}"),
        }
        let (instance, _) = waiting(names.take());
        assert_eq!(instance.name, "new");
    }

    #[test]
    fn a_failed_bind_changes_nothing() {
        let pipes = Pipes::new();
        let mut names = Names::new(PathBuf::from("old"), pipes.instance("first"));
        let error = names
            .rename(
                Path::new("busy"),
                |_| Err(io::Error::from(io::ErrorKind::AddrInUse)),
                |_| panic!("the old instance is not asked about"),
            )
            .err()
            .expect("the error of bind");
        assert_eq!(error.kind(), io::ErrorKind::AddrInUse);
        assert_eq!(names.path(), Path::new("old"));
        assert!(pipes.closed().is_empty());
        let (instance, _) = waiting(names.take());
        assert_eq!(instance.name, "first");
    }

    #[test]
    fn a_failed_client_question_closes_the_new_instance_and_keeps_the_old() {
        let pipes = Pipes::new();
        let mut names = Names::new(PathBuf::from("old"), pipes.instance("first"));
        let error = names
            .rename(
                Path::new("new"),
                |_| Ok(pipes.instance("new")),
                |_| Err(io::Error::other("cannot ask")),
            )
            .err()
            .expect("the error of client");
        assert_eq!(error.to_string(), "cannot ask");
        assert_eq!(names.path(), Path::new("old"));
        assert_eq!(pipes.closed(), ["new"]);
        let (instance, _) = waiting(names.take());
        assert_eq!(instance.name, "first");
    }

    #[test]
    fn a_rename_to_the_current_name_changes_nothing() {
        let pipes = Pipes::new();
        let mut names = Names::new(PathBuf::from("old"), pipes.instance("first"));
        let changed = names
            .rename(
                Path::new("old"),
                |_| panic!("nothing is bound"),
                |_| panic!("nothing is asked"),
            )
            .unwrap();
        assert!(!changed);
        assert!(pipes.closed().is_empty());
    }

    #[test]
    fn an_instance_waited_on_across_a_rename_is_closed_when_given_back() {
        let pipes = Pipes::new();
        let mut names = Names::new(PathBuf::from("old"), pipes.instance("first"));
        let (instance, generation) = waiting(names.take());
        names
            .rename(
                Path::new("new"),
                |_| Ok(pipes.instance("new")),
                |_| panic!("an accept holds the old instance"),
            )
            .unwrap();
        names.give_back(instance, generation);
        assert_eq!(pipes.closed(), ["first"]);
        let (instance, _) = waiting(names.take());
        assert_eq!(instance.name, "new");
    }

    #[test]
    fn a_client_of_an_instance_waited_on_across_a_rename_is_served_without_a_new_old_one() {
        let pipes = Pipes::new();
        let mut names = Names::new(PathBuf::from("old"), pipes.instance("first"));
        let (instance, generation) = waiting(names.take());
        renamed(&mut names, &pipes, "new", false);
        let served = names
            .connected(instance, generation, |_| {
                panic!("no instance of the old name")
            })
            .unwrap();
        assert_eq!(served.name, "first");
        let (instance, _) = waiting(names.take());
        assert_eq!(instance.name, "new");
    }

    #[test]
    fn after_two_renames_only_the_last_name_is_waited_on() {
        let pipes = Pipes::new();
        let mut names = Names::new(PathBuf::from("a"), pipes.instance("a"));
        renamed(&mut names, &pipes, "b", false);
        renamed(&mut names, &pipes, "c", false);
        assert_eq!(pipes.closed(), ["a", "b"]);
        assert_eq!(names.path(), Path::new("c"));
        let (instance, _) = waiting(names.take());
        assert_eq!(instance.name, "c");
    }

    #[test]
    fn closing_closes_every_instance_and_ends_taking_and_renaming() {
        let pipes = Pipes::new();
        let mut names = Names::new(PathBuf::from("old"), pipes.instance("first"));
        renamed(&mut names, &pipes, "new", true);
        names.close();
        assert_eq!(pipes.closed(), ["first", "new"]);
        assert_eq!(names.take(), Taken::Closed);
        let error = names
            .rename(
                Path::new("other"),
                |_| panic!("nothing is bound"),
                |_| Ok(false),
            )
            .err()
            .expect("a closed listener is not renamed");
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
    }

    #[test]
    fn an_instance_taken_before_a_rename_is_held_until_given_back() {
        let pipes = Pipes::new();
        let mut names = Names::new(PathBuf::from("old"), pipes.instance("first"));
        let (instance, generation) = waiting(names.take());
        assert!(!names.holds_former());
        renamed(&mut names, &pipes, "new", false);
        assert!(names.holds_former());
        names.give_back(instance, generation);
        assert!(!names.holds_former());
    }

    #[test]
    fn an_instance_taken_before_a_rename_is_held_until_served() {
        let pipes = Pipes::new();
        let mut names = Names::new(PathBuf::from("old"), pipes.instance("first"));
        let (instance, generation) = waiting(names.take());
        renamed(&mut names, &pipes, "new", false);
        let _served = names
            .connected(instance, generation, |_| {
                panic!("no instance of the old name")
            })
            .unwrap();
        assert!(!names.holds_former());
    }

    #[test]
    fn an_instance_of_the_current_name_is_no_former_one() {
        let pipes = Pipes::new();
        let mut names = Names::new(PathBuf::from("old"), pipes.instance("first"));
        renamed(&mut names, &pipes, "new", false);
        let (_instance, _) = waiting(names.take());
        assert!(!names.holds_former());
    }
}
