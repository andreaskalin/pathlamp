//! The program that opens a file with the system's association.

use codeless_platform::clipboard::{Os, current_os};
use codeless_platform::spawn::{opener, opener_for};

fn words(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| (*w).to_owned()).collect()
}

#[test]
fn each_platform_has_its_opener() {
    assert_eq!(opener_for(Os::Unix), words(&["xdg-open"]));
    assert_eq!(opener_for(Os::MacOs), words(&["open"]));
    assert_eq!(opener_for(Os::Windows), words(&["cmd", "/c", "start", ""]));
}

#[test]
fn the_opener_is_the_one_of_this_build() {
    assert_eq!(opener(), opener_for(current_os()));
}
