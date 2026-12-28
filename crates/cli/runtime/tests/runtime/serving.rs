// SPDX-License-Identifier: Apache-2.0
//! The next action that serves a project's folder with `dev`, which `init` and `test` each give: written of a folder that the system resolved, or left out where the folder's path is no text (command line §2, project §3).

use std::path::Path;

use kinegraph_cli_runtime::dev_of;

/// The next action that serves a project's folder is left out where the folder's path is no UTF-8 text, and is written where it is.
///
/// Scenario: the next action is written of the folder `/work/refunds`, then of a folder whose path holds the byte 0xFF.
///
/// Expected behavior:
/// - of `/work/refunds`, it is `kinegraph dev /work/refunds`;
/// - of the other, there is none.
#[cfg(unix)]
#[test]
fn a_folder_whose_path_is_no_utf8_text_is_served_by_no_next_action() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt as _;

    let bytes = OsString::from_vec(b"/work/\xffrefunds".to_vec());

    let written = dev_of(Path::new("/work/refunds"));
    let unwritten = dev_of(Path::new(&bytes));

    assert_eq!(
        written.map(|action| action.command),
        Some("kinegraph dev /work/refunds".to_owned())
    );
    assert_eq!(unwritten, None);
}
