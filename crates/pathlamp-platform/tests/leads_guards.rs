//! Off Windows nothing leads away and nothing is looked at to find that
//! out: a link there is followed as it always was.

use std::path::Path;

use pathlamp_platform::links::{Leads, leads_on};
use pathlamp_platform::os::Os;

#[test]
fn guard_off_windows_there_is_no_look() {
    for os in [Os::Unix, Os::MacOs] {
        for path in ["/p/l/x.md", "/net/srv/x.md", r"\\srv\share\x.md", "x.md"] {
            let leads = leads_on(os, Path::new(path), Path::new("/p"), &mut |path| {
                panic!("a look at {}", path.display())
            });
            assert_eq!(leads, Leads::Here, "{path}");
        }
    }
}
