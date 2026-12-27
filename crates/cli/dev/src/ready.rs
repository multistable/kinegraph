// SPDX-License-Identifier: Apache-2.0
//! What `dev`'s `ready` holds beside what every `ready` holds (project §5): `url`, the address at which its server listens, and `start`, the invocation of `runs start` that starts a run of the folder's first document whose workflow has exactly one trigger that takes a start by name, with `--server` and `--space`, and `--event` where the folder holds an event file, the file as the system resolves it. A next action runs as it is written, so one that cannot be written is left out (command line §10 item 6).

use std::fs;
use std::path::Path;

use cli_runtime::shell_word;
use output::{DevReady, NextAction, PROGRAM, Readied};

use crate::programs::SPACE;

/// The leaf that starts a run (command line §8).
const START: &str = "runs start";

/// The folder's event file (project §1).
const EVENT: &str = "event.json";

/// Returns what `dev`'s `ready` holds of its server, at `url`, and of the folder `folder`, a project's folder as the system resolves it, whose first document that a run is started of by name alone is of the workflow `started`, where one is.
pub(crate) fn readied(url: &str, folder: &Path, started: Option<&str>) -> Readied {
    Readied::Dev(DevReady {
        url: url.to_owned(),
        start: started.and_then(|workflow| start(url, folder, workflow)),
    })
}

/// Returns the invocation of `runs start` that starts a run of `workflow` on the server at `url`, in the space `dev`, with the event file of `folder` where it holds one; none where the file's path is no UTF-8 text.
fn start(url: &str, folder: &Path, workflow: &str) -> Option<NextAction> {
    let event = match fs::canonicalize(folder.join(EVENT)) {
        Ok(file) if file.is_file() => {
            format!(" --event {}", shell_word(&format!("@{}", file.to_str()?)))
        }
        Ok(_) | Err(_) => String::new(),
    };
    Some(NextAction {
        command: format!(
            "{PROGRAM} {START} {} --server {} --space {SPACE}{event}",
            shell_word(workflow),
            shell_word(url)
        ),
        description: format!("Start a run of `{workflow}` on the server that `dev` serves."),
    })
}
