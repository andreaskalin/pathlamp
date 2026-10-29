//! Hooks. Not yet built.

use std::time::Instant;

use codeless_command::{Context, RegisterError, Registry};

use crate::config_files::ConfigLoad;

/// The hooks in effect.
pub(crate) struct Hooks {
    /// What the rate limit reads the time from.
    clock: Box<dyn Fn() -> Instant + Send>,
}

impl Default for Hooks {
    fn default() -> Self {
        Hooks {
            clock: Box::new(Instant::now),
        }
    }
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.insert_state(Hooks::default())
}

pub(crate) fn apply(_registry: &mut Registry) {}

pub(super) fn reload(_ctx: &mut Context<'_, ConfigLoad>) {}

pub(crate) fn run(_registry: &mut Registry) {}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use serde_json::json;

    use super::*;
    use crate::commands::register_all;
    use crate::config_files::{ConfigSpec, load};
    use crate::jobs::Jobs;

    /// A registry whose configuration declares a hook on `doc.opened`
    /// running `true`, and the clock its rate limit reads, which only the
    /// test moves.
    fn registry(dir: &std::path::Path) -> (Registry, Arc<Mutex<Instant>>) {
        let file = dir.join("config.toml");
        std::fs::write(&file, "[hooks.\"doc.opened\"]\nrun = \"true\"\n").unwrap();
        let mut registry = Registry::new();
        register_all(&mut registry, &[]);
        *registry.state_mut::<ConfigLoad>().unwrap() = load(ConfigSpec {
            file: Some(file),
            ..ConfigSpec::default()
        });
        apply(&mut registry);
        let now = Arc::new(Mutex::new(Instant::now()));
        let clock = Arc::clone(&now);
        registry.state_mut::<Hooks>().unwrap().clock = Box::new(move || *clock.lock().unwrap());
        (registry, now)
    }

    fn ran(registry: &Registry) -> usize {
        registry
            .state::<Jobs>()
            .unwrap()
            .table()
            .list()
            .filter(|(_, command, _)| *command == "hook:doc.opened")
            .count()
    }

    fn publish(registry: &mut Registry, times: usize) {
        for _ in 0..times {
            registry.bus().publish("doc.opened", json!({"path": "/a"}));
        }
        run(registry);
    }

    #[test]
    fn events_beyond_the_rate_limit_in_a_second_are_dropped_and_the_limit_is_read_each_window() {
        let dir = std::env::temp_dir().join(format!("codeless-hooks-rate-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (mut registry, now) = registry(&dir);
        assert_eq!(
            registry.state::<ConfigLoad>().unwrap().issues,
            [],
            "the fixture loads"
        );

        publish(&mut registry, 25);
        assert_eq!(ran(&registry), 20, "the default limit, 20 a second");

        registry
            .dispatch(
                "config.set",
                json!({"name": "hooks.rate_limit", "value": 2}),
            )
            .unwrap();
        *now.lock().unwrap() += Duration::from_secs(1);
        publish(&mut registry, 10);
        assert_eq!(ran(&registry), 22, "the next window has the new limit");

        *now.lock().unwrap() += Duration::from_secs(1);
        publish(&mut registry, 0);
        assert_eq!(ran(&registry), 22, "the dropped events were not queued");
        publish(&mut registry, 1);
        assert_eq!(ran(&registry), 23);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
