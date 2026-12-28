//! Whatever a reader does while pictures come and workers are held, what waits
//! may do so ([`Long::checked`]), what the view has measured is what a fresh
//! layout measures, and whenever nothing is under way the screen is that of a
//! viewer that has just been opened.

use proptest::prelude::*;

use super::*;

/// The formulas of the first long paragraph, those of a second one, those of a
/// short one, and those in blocks of their own.
const FIRST: Range<usize> = 0..260;
const SECOND: Range<usize> = 260..500;
const SHORT: Range<usize> = 500..540;
const ALONE: Range<usize> = 540..550;

/// How the document is written: which of its parts come first, and which
/// diagram is at the end.
#[derive(Debug, Clone, Copy)]
struct Written {
    turned: bool,
    /// Rows of text before the formulas of the first paragraph.
    plain: bool,
    diagram: usize,
}

fn text_of(written: Written) -> String {
    let alone: String = ALONE.map(|n| format!("$$\nx_{{{n}}}\n$$\n\n")).collect();
    let first = if written.plain {
        below(FIRST)
    } else {
        format!("{}\n", lines(FIRST))
    };
    let mut parts = [
        first,
        format!("> {}\n", lines(SECOND).replace('\n', "\n> ")),
    ];
    if written.turned {
        parts.reverse();
    }
    let diagram = DIAGRAM.replace("Alpha", &format!("Alpha{}", written.diagram));
    let [one, other] = parts;
    format!(
        "{}{one}\n{}\n{alone}{other}\n\n{}{diagram}",
        words(4),
        lines(SHORT),
        words(30)
    )
}

#[derive(Debug, Clone)]
enum Step {
    Command(&'static str, Value),
    /// The formulas from the first on, so many of them, have a picture of so
    /// many columns, or none.
    Pictures(usize, usize, Option<u16>),
    /// The same for those on the screen.
    OnScreen,
    /// Workers are let in, or wait.
    Door(bool),
    Search(usize),
    Reload(Written),
    Other,
    /// As the document is written, and rendered.
    Written(bool),
}

fn any_written() -> impl Strategy<Value = Written> {
    (any::<bool>(), any::<bool>(), 0..3usize).prop_map(|(turned, plain, diagram)| Written {
        turned,
        plain,
        diagram,
    })
}

fn any_step() -> impl Strategy<Value = Step> {
    let units = prop::sample::select(vec!["line", "half_page", "page"]);
    let scroll = (units, -3..=3i32).prop_map(|(unit, count)| {
        Step::Command("view.scroll", json!({"unit": unit, "count": count}))
    });
    let percent = (0..=100u8)
        .prop_map(|at| Step::Command("view.goto", json!({"target": "percent", "value": at})));
    let line = (1..700usize)
        .prop_map(|at| Step::Command("view.goto", json!({"target": "line", "value": at})));
    let size = (40..80u16, 8..40u16).prop_map(|(width, height)| {
        Step::Command("view.resize", json!({"width": width, "height": height}))
    });
    let set = |name: &'static str| {
        let value = any::<bool>();
        value.prop_map(move |on| Step::Command("config.set", json!({"name": name, "value": on})))
    };
    let pictures = (0..ALONE.end, 1..240usize, 0..12u16).prop_map(|(from, count, cols)| {
        let cols = match cols {
            0 => None,
            1 => Some(5),
            _ => Some(COLS),
        };
        Step::Pictures(from, count, cols)
    });
    let command = |method: &'static str| Just(Step::Command(method, json!({})));
    prop_oneof![
        5 => scroll,
        2 => percent,
        2 => line,
        2 => size,
        10 => pictures,
        2 => Just(Step::OnScreen),
        3 => any::<bool>().prop_map(Step::Door),
        3 => (0..ALONE.end).prop_map(Step::Search),
        1 => command("search.next"),
        2 => command("search.clear"),
        1 => command("nav.back"),
        1 => command("nav.forward"),
        1 => set("view.join_lines"),
        1 => set("view.draw"),
        2 => any_written().prop_map(Step::Reload),
        1 => Just(Step::Other),
        1 => any::<bool>().prop_map(Step::Written),
    ]
}

struct Walk {
    long: Long,
    size: Size,
    /// The options that were set.
    set: BTreeMap<String, Value>,
}

impl Walk {
    fn new(written: Written) -> Walk {
        let long = Long::with(&text_of(written), Known::new(), SIZE);
        std::fs::write(long.dir.path().join("other.md"), below(0..230)).unwrap();
        Walk {
            long,
            size: SIZE,
            set: BTreeMap::new(),
        }
    }

    /// Runs a command, which may be refused.
    fn run(&mut self, method: &str, params: Value) {
        let _ = dispatch(&mut self.long.view, method, params);
    }

    fn play(&mut self, step: &Step) {
        match step {
            Step::Command(method, params) => {
                if *method == "view.resize" {
                    let side = |of: &str| u16::try_from(params[of].as_u64().unwrap()).unwrap();
                    self.size = Size {
                        width: side("width"),
                        height: side("height"),
                    };
                }
                if *method == "config.set" {
                    let name = params["name"].as_str().unwrap().to_owned();
                    self.set.insert(name, params["value"].clone());
                }
                self.run(method, params.clone());
            }
            Step::Pictures(from, count, cols) => {
                for n in *from..from + count {
                    self.picture(n, *cols);
                }
                self.tell();
            }
            Step::OnScreen => {
                let document = self.long.document();
                let there = self.long.on_screen();
                for n in there.iter().filter_map(|id| number_of(&document, id)) {
                    self.picture(n, Some(COLS));
                }
                self.tell();
            }
            Step::Door(open) => {
                if *open {
                    self.long.door.open();
                    // Nobody asks for drawings while the document is shown as
                    // it is written: then a job that ended is not seen.
                    let mut turns = 0;
                    while turns < 20 && self.long.is_under_way() {
                        turns += usize::from(!self.long.is_busy());
                        self.long.go_on();
                    }
                } else {
                    self.long.door.shut();
                }
            }
            Step::Search(n) => {
                let find = json!({"pattern": format!("x_{{{n}}}"), "mode": "plain"});
                self.run("search.start", find);
                self.run("search.accept", json!({}));
            }
            Step::Reload(written) => {
                std::fs::write(&self.long.path, text_of(*written)).unwrap();
                let path = self.long.path.clone();
                self.run("doc.reload", json!({ "path": path }));
            }
            Step::Other => {
                let path = self.long.dir.path().join("other.md");
                self.run("doc.open", json!({ "path": path }));
            }
            Step::Written(on) => self.run("view.format", json!({ "enabled": !on })),
        }
    }

    fn picture(&mut self, n: usize, cols: Option<u16>) {
        match cols {
            Some(cols) => self.long.known.insert(n, cols),
            None => self.long.known.remove(&n),
        };
    }

    fn tell(&mut self) {
        give(self.long.view.session_mut(), &self.long.known);
        self.run("view.info", json!({}));
    }

    fn check(&mut self) -> Result<(), TestCaseError> {
        self.long.checked().map_err(TestCaseError::fail)?;
        self.check_layout()?;
        if !self.long.is_under_way() {
            prop_assert_eq!(self.long.waiting(), 0, "nothing is under way");
            self.check_screen()?;
        }
        Ok(())
    }

    /// The heights that are kept, and the rows that are held, are those of the
    /// options there are.
    fn check_layout(&mut self) -> Result<(), TestCaseError> {
        let area = self.long.area();
        let options = area.layout_options();
        let (heights, _) = area.measure.measured();
        let measurer = area.measurer.as_ref().unwrap();
        let fresh = measurer(&area.pieces, area.text_width, &options, 0..heights.len());
        prop_assert_eq!(heights, &fresh[..]);
        let whole = (area.document.as_ref().unwrap())(area.text_width, &options);
        let held = area.base..area.base + area.layout.lines.len();
        prop_assert!(
            area.layout.lines == whole.lines[held],
            "other rows are held"
        );
        Ok(())
    }

    /// The screen is that of a new viewer that is scrolled to the same row.
    fn check_screen(&mut self) -> Result<(), TestCaseError> {
        let (known, set) = (self.long.known.clone(), self.set.clone());
        let area = self.long.area();
        if area.opened.ids().next().is_some() || area.written {
            // A new viewer has searched for nothing, and shows it rendered.
            return Ok(());
        }
        let (top, path) = (area.global_top(), area.path.clone().unwrap());
        let text = std::fs::read_to_string(path).unwrap();
        let mut fresh = Long::on(&text, Client::new_virtual(caps()), self.size, |session| {
            for (name, value) in &set {
                let params = json!({"name": name, "value": value});
                session.dispatch("config.set", params).unwrap();
            }
            give(session, &known);
            known
        });
        fresh.finish();
        // The cursor goes first where it is not at the edge.
        for _ in 0..4 {
            let left = top.cast_signed() - fresh.area().global_top().cast_signed();
            fresh.run("view.scroll", json!({"unit": "line", "count": left}));
        }
        prop_assert_eq!(fresh.area().global_top(), top);
        prop_assert_eq!(self.long.body(), fresh.body());
        Ok(())
    }
}

/// 24 cases, unless `PROPTEST_CASES` says otherwise.
fn config() -> ProptestConfig {
    let mut config = ProptestConfig {
        max_shrink_iters: 200,
        failure_persistence: None,
        ..ProptestConfig::default()
    };
    if std::env::var_os("PROPTEST_CASES").is_none() {
        config.cases = 24;
    }
    config
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn whatever_is_done_only_what_may_wait_waits_and_in_the_end_nothing(
        written in any_written(),
        steps in prop::collection::vec(any_step(), 1..20),
    ) {
        let mut walk = Walk::new(written);
        for step in &steps {
            walk.play(step);
            let checked = walk.check();
            prop_assert!(checked.is_ok(), "after {:?}: {}", step, checked.unwrap_err());
        }
        walk.play(&Step::Door(true));
        walk.check()?;
    }
}

/// What the walk goes by: many of its turns leave some waiting, and many have
/// them all laid out.
#[test]
fn the_steps_of_the_walk_have_formulas_wait() {
    use proptest::strategy::ValueTree;
    use proptest::test_runner::{Config, RngAlgorithm, TestRng, TestRunner};

    let rng = TestRng::deterministic_rng(RngAlgorithm::ChaCha);
    let mut runner = TestRunner::new_with_rng(Config::default(), rng);
    let (mut waited, mut brought) = (0, 0);
    for _ in 0..8 {
        let written = any_written().new_tree(&mut runner).unwrap().current();
        let mut walk = Walk::new(written);
        for _ in 0..15 {
            let step = any_step().new_tree(&mut runner).unwrap().current();
            let before = walk.long.waiting();
            walk.play(&step);
            let after = walk.long.waiting();
            waited += usize::from(after > 0);
            brought += usize::from(before > 0 && after == 0);
        }
    }
    assert!(waited >= 15 && brought >= 5, "{waited} and {brought}");
}
