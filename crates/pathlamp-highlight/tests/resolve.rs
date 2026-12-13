//! Resolution is idempotent: whatever string it is given, `resolve_language`
//! returns `None` or an id that names itself.

use pathlamp_highlight::resolve_language;
use proptest::prelude::*;

/// Languages `detect_language` names and the bundled syntax set has a
/// syntax for, beyond the alias table's first eighteen.
const BUNDLED: &[&str] = &[
    "csharp", "kotlin", "julia", "awk", "lua", "php", "zig", "dart", "scheme", "lisp", "batch",
    "makefile",
];

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn resolving_an_id_again_gives_the_same_id(
        info in prop_oneof![any::<String>(), proptest::sample::select(BUNDLED).prop_map(String::from)],
    ) {
        let resolved = resolve_language(&info);
        if let Some(id) = resolved {
            prop_assert_eq!(resolve_language(id.as_str()), Some(id));
        }
        if BUNDLED.contains(&info.as_str()) {
            prop_assert_eq!(resolved.map(|id| id.as_str()), Some(info.as_str()));
        }
    }
}
