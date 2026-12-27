//! What the status line says of a project's settings files that were left
//! out because they are no regular files or too large
//! ([`Session::take_left_out`]): `<name> is left out: it is a named pipe
//! (<directory>)`, the directory last, as that is what the line cuts. Of
//! several at once one is named and all are counted.
//!
//! A walk tells how far it is in the same slot (`walking: `,
//! `searching: `), and finds these files on its way: they are held until
//! it is done.

use pathlamp_core::{LeftOut, Session};

use crate::view::ViewState;

/// Sets the status line's message when files were left out since it was
/// told last, and no walk is telling how far it is.
pub(crate) fn refresh(session: &mut Session) {
    let files = session.take_left_out();
    let Some(view) = session.state_mut::<ViewState>() else {
        return;
    };
    view.left_out.extend(files);
    let walks = ["walking: ", "searching: "].iter().any(|start| {
        view.message
            .as_deref()
            .is_some_and(|m| m.starts_with(start))
    });
    if walks {
        return;
    }
    let files = std::mem::take(&mut view.left_out);
    if let Some(told) = message(&files) {
        view.set_message(Some(told));
    }
}

fn message(files: &[LeftOut]) -> Option<String> {
    let file = files.first()?;
    let name = file.path.file_name().unwrap_or_default().to_string_lossy();
    let dir = file.path.parent().unwrap_or(&file.path).display();
    let why = file.why;
    Some(match files.len() {
        1 => format!("{name} is left out: it {why} ({dir})"),
        count => format!("{count} files are left out, one is {name}: it {why} ({dir})"),
    })
}
