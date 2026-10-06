//! `xtask ci-container`: runs the jobs of `.gitlab-ci.yml` in containers.

/// One job of `.gitlab-ci.yml`, with the defaults applied.
#[derive(Debug, PartialEq)]
pub struct Job {
    pub name: String,
    pub image: String,
    pub variables: Vec<(String, String)>,
    pub script: Vec<String>,
}

/// The jobs of a `.gitlab-ci.yml`, in file order.
pub fn parse_jobs(_yaml: &str) -> Result<Vec<Job>, String> {
    todo!()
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
}
