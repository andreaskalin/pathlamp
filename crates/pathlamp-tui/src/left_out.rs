//! What the status line says of a project's settings files that were left
//! out because they are no regular files or too large
//! ([`Session::take_left_out`]): `<name> is left out: it is a named pipe
//! (<directory>)`, the directory last, as that is what the line cuts. Of
//! several at once one is named and all are counted; after ten names the
//! others are only counted. So are those of the state directory that are
//! kept aside or not written, which are always named and, of several,
//! the one that is.
//!
//! A walk of the file finder or a project search tells in the same slot
//! how far it is and what it found, and comes to these files on its way:
//! they are held until it is done.

use pathlamp_core::jobs::State;
use pathlamp_core::{LeftOut, Session};

use crate::view::ViewState;

/// The most files named in a session.
const MOST_NAMED: usize = 10;

/// Sets the status line's message when files were left out since it was
/// told last, once no walk is running.
pub(crate) fn refresh(session: &mut Session) {
    let files = session.take_left_out();
    let held = &mut view_of(session).left_out;
    held.extend(files);
    if held.is_empty() || is_walking(session) {
        return;
    }
    let view = view_of(session);
    let files = std::mem::take(&mut view.left_out);
    // A state file is named whatever was named before, and is not counted.
    let state = files.iter().any(LeftOut::of_state);
    let told = if state || view.left_out_named < MOST_NAMED {
        view.left_out_named += usize::from(!state);
        message(&files)
    } else {
        Some(match files.len() {
            1 => "1 more file is left out".to_owned(),
            count => format!("{count} more files are left out"),
        })
    };
    view.set_message(told);
}

fn is_walking(session: &Session) -> bool {
    session.jobs_as_known().iter().any(|(_, command, state)| {
        *state == State::Running && matches!(command.as_str(), "search.files" | "search.tree")
    })
}

fn view_of(session: &mut Session) -> &mut ViewState {
    session
        .state_mut::<ViewState>()
        .expect("the session has the view extension (pathlamp_tui::register)")
}

fn message(files: &[LeftOut]) -> Option<String> {
    let state = files.iter().find(|file| file.of_state());
    let file = state.or_else(|| files.first())?;
    let name = file.path.file_name().unwrap_or_default().to_string_lossy();
    let dir = file.path.parent().unwrap_or(&file.path).display();
    let (how, why) = (file.how(), file.because());
    Some(match files.len() {
        1 => format!("{name} {how}: {why} ({dir})"),
        2 if state.is_some() => format!("{name} {how}: {why}; 1 more file to tell of ({dir})"),
        count if state.is_some() => {
            let more = count - 1;
            format!("{name} {how}: {why}; {more} more files to tell of ({dir})")
        }
        count => format!("{count} files are left out, one is {name}: {why} ({dir})"),
    })
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use pathlamp_platform::regular::Refusal;

    use super::*;

    fn file(path: &str, why: Refusal) -> LeftOut {
        LeftOut {
            path: PathBuf::from(path),
            why,
        }
    }

    #[test]
    fn settings_files_left_out_are_counted_as_such() {
        let files = [
            file("/p/.gitignore", Refusal::NamedPipe),
            file("/p/.editorconfig", Refusal::Device),
        ];
        assert_eq!(
            message(&files).unwrap(),
            "2 files are left out, one is .gitignore: it is a named pipe (/p)"
        );
    }

    #[test]
    fn a_state_file_among_several_is_the_one_named_and_none_is_called_left_out() {
        let files = [
            file("/p/.gitignore", Refusal::NamedPipe),
            file("/s/a.json.damaged", Refusal::Unparsed),
        ];
        assert_eq!(
            message(&files).unwrap(),
            "a.json.damaged is kept aside: it could not be parsed; 1 more file to tell of (/s)"
        );
    }
}
