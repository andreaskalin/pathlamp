//! The platform's default editors are a pure function of the operating
//! system.

use pathlamp_platform::clipboard::Os;
use pathlamp_platform::editor::default_editors_for;

#[test]
fn windows_falls_back_on_notepad() {
    assert_eq!(default_editors_for(Os::Windows), ["notepad"]);
}

#[test]
fn every_other_system_tries_editor_then_vi() {
    assert_eq!(default_editors_for(Os::Unix), ["editor", "vi"]);
    assert_eq!(default_editors_for(Os::MacOs), ["editor", "vi"]);
}
