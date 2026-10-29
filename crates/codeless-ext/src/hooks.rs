//! Hooks: the `[hooks."<event>"]` tables. Not yet built.

use std::collections::BTreeSet;
use std::time::Instant;

use serde_json::Value;

use crate::declare::Declarations;

/// The hooks a chain of events was caused by.
pub type Causes = BTreeSet<String>;

pub fn parse(_text: &str) -> Declarations {
    Declarations::default()
}

pub fn job_command(_event: &str) -> String {
    String::new()
}

pub fn is_published(_event: &str) -> bool {
    false
}

pub fn may_run(_hook: &str, _causes: &Causes) -> bool {
    true
}

#[derive(Default)]
pub struct RateLimit;

impl RateLimit {
    pub fn admit(&mut self, _hook: &str, _now: Instant, _limit: u64) -> bool {
        true
    }
}

#[derive(Default)]
pub struct Guard;

impl Guard {
    pub fn started(&mut self, _job: &str, _causes: Causes) {}

    pub fn causes(&mut self, _event: &str, _data: &Value) -> Causes {
        Causes::new()
    }
}
