//! `xtask ci-container`: runs the jobs of `.gitlab-ci.yml` in containers.

use yaml_rust2::{Yaml, YamlLoader};

/// Keys a job may have: `stage` is accepted and ignored, the jobs run in
/// file order.
const JOB_KEYS: [&str; 4] = ["stage", "image", "variables", "script"];
/// Keys `default` may have. `cache` is replaced by the named volumes.
const DEFAULT_KEYS: [&str; 2] = ["image", "cache"];

/// Top-level keys that are not jobs.
const RESERVED: [&str; 3] = ["default", "variables", "stages"];

/// One job of `.gitlab-ci.yml`, with the defaults applied.
#[derive(Debug, PartialEq)]
pub struct Job {
    pub name: String,
    pub image: String,
    pub variables: Vec<(String, String)>,
    pub script: Vec<String>,
}

/// The jobs of a `.gitlab-ci.yml`, in file order.
pub fn parse_jobs(yaml: &str) -> Result<Vec<Job>, String> {
    let docs = YamlLoader::load_from_str(yaml).map_err(|e| format!("invalid YAML: {e}"))?;
    let root = docs
        .first()
        .and_then(Yaml::as_hash)
        .ok_or("the file is not a mapping")?;
    let default = root.get(&key("default"));
    if let Some(default) = default.and_then(Yaml::as_hash) {
        reject_other_keys("default", default, &DEFAULT_KEYS)?;
    }
    let default_image = default
        .and_then(|d| d.as_hash())
        .and_then(|d| d.get(&key("image")))
        .and_then(Yaml::as_str);
    let globals = variables(root.get(&key("variables")))?;
    let mut jobs = Vec::new();
    for (name, body) in root {
        let name = name.as_str().ok_or("a job name is not a string")?;
        if RESERVED.contains(&name) {
            continue;
        }
        let body = body
            .as_hash()
            .ok_or_else(|| format!("job `{name}` is not a mapping"))?;
        reject_other_keys(name, body, &JOB_KEYS)?;
        let image = body
            .get(&key("image"))
            .and_then(Yaml::as_str)
            .or(default_image)
            .ok_or_else(|| format!("job `{name}` has no image"))?;
        let mut vars = globals.clone();
        for (k, v) in variables(body.get(&key("variables")))? {
            match vars.iter_mut().find(|(have, _)| *have == k) {
                Some(slot) => slot.1 = v,
                None => vars.push((k, v)),
            }
        }
        let script = body
            .get(&key("script"))
            .and_then(Yaml::as_vec)
            .ok_or_else(|| format!("job `{name}` has no script list"))?
            .iter()
            .map(|line| {
                line.as_str()
                    .map(String::from)
                    .ok_or_else(|| format!("job `{name}`: a script line is not a string"))
            })
            .collect::<Result<_, _>>()?;
        jobs.push(Job {
            name: name.to_string(),
            image: image.to_string(),
            variables: vars,
            script,
        });
    }
    Ok(jobs)
}

fn reject_other_keys(
    owner: &str,
    map: &yaml_rust2::yaml::Hash,
    allowed: &[&str],
) -> Result<(), String> {
    match map
        .keys()
        .filter_map(Yaml::as_str)
        .find(|k| !allowed.contains(k))
    {
        Some(bad) => Err(format!(
            "`{owner}`: the key `{bad}` is not supported by ci-container (supported: {})",
            allowed.join(", ")
        )),
        None => Ok(()),
    }
}

fn key(name: &str) -> Yaml {
    Yaml::String(name.to_string())
}

fn variables(node: Option<&Yaml>) -> Result<Vec<(String, String)>, String> {
    let Some(map) = node else {
        return Ok(Vec::new());
    };
    let map = map.as_hash().ok_or("`variables` is not a mapping")?;
    map.iter()
        .map(|(k, v)| match (k.as_str(), v) {
            (Some(k), Yaml::String(v)) => Ok((k.to_string(), v.clone())),
            (Some(k), Yaml::Integer(v)) => Ok((k.to_string(), v.to_string())),
            (Some(k), Yaml::Boolean(v)) => Ok((k.to_string(), v.to_string())),
            _ => Err("a variable must be a name with a string value".to_string()),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn real_file() -> String {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap();
        std::fs::read_to_string(root.join(".gitlab-ci.yml")).unwrap()
    }

    #[test]
    fn real_file_yields_two_jobs_with_image_variables_and_script_in_order() {
        let jobs = parse_jobs(&real_file()).unwrap();
        let names: Vec<_> = jobs.iter().map(|j| j.name.as_str()).collect();
        assert_eq!(names, ["linux-glibc", "linux-musl"]);
        for job in &jobs {
            assert_eq!(job.image, "rust:1");
            assert_eq!(
                job.variables,
                [(
                    "CARGO_HOME".to_string(),
                    "$CI_PROJECT_DIR/.cargo-home".to_string()
                )]
            );
        }
        assert_eq!(
            jobs[0].script,
            [
                "rustup toolchain install",
                "cargo install --locked cargo-deny",
                "cargo xtask ci"
            ]
        );
        assert_eq!(
            jobs[1].script.last().unwrap(),
            "cargo xtask ci --target x86_64-unknown-linux-musl"
        );
    }

    #[test]
    fn a_job_image_overrides_the_default_and_job_variables_override_global_ones() {
        let yaml = "default:\n  image: a:1\nvariables:\n  X: one\n  Y: two\n\
                    j:\n  image: b:2\n  variables:\n    X: three\n  script:\n    - echo\n";
        let jobs = parse_jobs(yaml).unwrap();
        assert_eq!(jobs[0].image, "b:2");
        assert_eq!(
            jobs[0].variables,
            [
                ("X".to_string(), "three".to_string()),
                ("Y".to_string(), "two".to_string())
            ]
        );
    }

    #[test]
    fn a_job_with_an_unsupported_key_is_rejected_naming_job_and_key() {
        let yaml = "j:\n  script:\n    - echo\n  rules:\n    - if: x\n";
        let err = parse_jobs(yaml).unwrap_err();
        assert!(err.contains("`j`") && err.contains("`rules`"), "{err}");
    }

    #[test]
    fn unsupported_keys_are_rejected_in_default_and_at_top_level() {
        let default = "default:\n  image: a\n  before_script: [x]\nj:\n  script: [x]\n";
        let err = parse_jobs(default).unwrap_err();
        assert!(
            err.contains("`default`") && err.contains("`before_script`"),
            "{err}"
        );
        let top = "workflow:\n  rules: []\nj:\n  image: a\n  script: [x]\n";
        assert!(parse_jobs(top).unwrap_err().contains("`workflow`"));
    }

    #[test]
    fn the_supported_keys_are_accepted() {
        let yaml = "default:\n  image: a\n  cache:\n    paths: [x]\nstages: [s]\n\
                    j:\n  stage: s\n  image: a\n  variables: {A: b}\n  script: [x]\n";
        assert!(parse_jobs(yaml).is_ok());
    }
}
