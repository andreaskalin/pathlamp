//! The sweep of the tests' old temporary homes (`common::sweep`): a
//! directory older than a day goes, a fresh one (another process's, still
//! running) and anything that is not a real directory of the pattern stay.

mod common;

use std::fs::File;
use std::path::Path;
use std::time::{Duration, SystemTime};

const DAY: u64 = 24 * 60 * 60;

fn scratch(name: &str) -> std::path::PathBuf {
    let dir =
        std::env::temp_dir().join(format!("codeless-sweep-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn make(base: &Path, name: &str, age: Duration) -> std::path::PathBuf {
    let dir = base.join(name);
    std::fs::create_dir_all(dir.join("0")).unwrap();
    File::open(&dir)
        .unwrap()
        .set_modified(SystemTime::now() - age)
        .unwrap();
    dir
}

#[test]
fn an_old_home_is_removed_and_a_fresh_one_is_not() {
    let base = scratch("old-fresh");
    let old = make(
        &base,
        "codeless-test-home-111",
        Duration::from_secs(2 * DAY),
    );
    let fresh = make(&base, "codeless-test-home-222", Duration::from_secs(60));
    common::sweep(&base, "codeless-test-home-", SystemTime::now());
    assert!(!old.exists());
    assert!(fresh.exists());
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn the_hostile_home_prefix_sweeps_the_same_way() {
    let base = scratch("hostile");
    let old = make(
        &base,
        "codeless-hostile-home-111-3",
        Duration::from_secs(2 * DAY),
    );
    let fresh = make(
        &base,
        "codeless-hostile-home-222-0",
        Duration::from_secs(60),
    );
    common::sweep(&base, "codeless-hostile-home-", SystemTime::now());
    assert!(!old.exists());
    assert!(fresh.exists());
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn only_real_directories_of_the_pattern_are_removed() {
    let base = scratch("pattern");
    let other = make(
        &base,
        "codeless-test-homes-111",
        Duration::from_secs(2 * DAY),
    );
    let named = make(
        &base,
        "codeless-test-home-notes",
        Duration::from_secs(2 * DAY),
    );
    let bare = make(&base, "codeless-test-home-", Duration::from_secs(2 * DAY));
    let file = base.join("codeless-test-home-333");
    File::create(&file)
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(2 * DAY))
        .unwrap();
    let target = make(&base, "precious", Duration::from_secs(2 * DAY));
    #[cfg(unix)]
    let link = {
        let link = base.join("codeless-test-home-444");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        link
    };
    common::sweep(&base, "codeless-test-home-", SystemTime::now());
    for kept in [&other, &named, &bare, &file, &target] {
        assert!(kept.exists(), "{kept:?}");
    }
    assert!(target.join("0").exists());
    #[cfg(unix)]
    assert!(link.symlink_metadata().is_ok());
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_missing_base_is_ignored() {
    common::sweep(
        Path::new("/nonexistent/codeless-sweep-base"),
        "codeless-test-home-",
        SystemTime::now(),
    );
}
