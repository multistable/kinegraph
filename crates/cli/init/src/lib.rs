// SPDX-License-Identifier: Apache-2.0
//! The leaf `init <name> [--python] [--rust]`, which asks no server and reaches no network: it writes a new project, which passes as it stands, in a new folder named `<name>`, under the folder in which the program was started (project §3).
//!
//! `<name>` is a workflow's name that opens with a letter (document §1), and is judged as its word is read; it names the folder, the workflow, and the files of its document and its scenario. The project's kind, `<namespace>.greet@1`, has `<name>` with each `-` written `_` for its namespace; the build file names its package `<name>-worker`, so that the language's tools keep two projects of two names apart where they build both into one folder; and every other name that the leaf writes is the same in every project. With `--rust` the kind is written in Rust; with `--python`, or with neither, in Python. The description states under `not` that the two switches exclude each other, and the reader of the words refuses the second of them as `invalid_argument`.
//!
//! The leaf writes the project file, the document, the kind's code with the file by which the language's tools build and start it, the lock file that the code gives for `--manifests`, the scenario, the event file and `.gitignore`, and nothing else: this build carries no skills (project §6). The build file names the library at the program's version, exactly, and says nothing of where it is found. Each language's lock file is held in the build, with the namespace as its one variable text, since two libraries may write one kind's schemas in two ways.
//!
//! Its result is the new folder, as the system resolves it, and the paths of the files, each from that folder, in the order of the table of project §3; its next actions are `kinegraph test` and `kinegraph dev` of the folder, in that order, both left out where the folder's path is no UTF-8 text, since a next action runs as it is written. It is refused as `path_taken` where anything stands at the folder's path, and as `write_refused` where the system refuses a write, after which no folder of its own is left where the system lets it be removed. A leaf gives its result or its refusal, and the program makes the line of it: it builds no line and prints nothing.

mod files;
mod name;
mod python;
mod rust;
mod spelt;
mod written;

use std::io;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};

use cli_runtime::{Expected, cut_path, shell_word};
use output::{
    Asks, Effect, Lasting, Leaf as Fields, LeafDescription, LeafError, NextAction, NotALeaf,
    PROGRAM, ProgramReason, ProgramRefusal, ResultSchema, WrittenProject,
};
use serde_json::{Map, Value, json};

use crate::files::{Language, files};
use crate::name::Named;

/// The leaf's path.
pub const PATH: &str = "init";

/// How long the leaf may take, in whole seconds (command line §7).
const TIMEOUT: NonZeroU32 = match NonZeroU32::new(60) {
    Some(seconds) => seconds,
    None => NonZeroU32::MIN,
};

/// What `init` gave: its result, and its next actions, which name the new folder whole.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Written {
    /// The result: the new folder, as a line carries it, and the files that the leaf wrote.
    pub project: WrittenProject,
    /// The next actions: `kinegraph test`, then `kinegraph dev`, of the new folder; or none where its path is no UTF-8 text.
    pub next_actions: Vec<NextAction>,
}

/// Returns the leaf's description.
///
/// # Errors
///
/// [`NotALeaf`] where the description is not what command line §7 asks of it, which is a fault of the program's.
pub fn description() -> Result<LeafDescription, NotALeaf> {
    let parameters = json!({
        "type": "object",
        "properties": {
            "name": {"type": "string", "pattern": "^[a-z][a-z0-9]*(-[a-z0-9]+)*$", "description": "The workflow's name, which names the new folder, the workflow and the files of its document and its scenario; the kind's namespace is the name with each `-` written `_`."},
            "python": {"type": "boolean", "description": "Write the project's kind in Python, as with neither switch."},
            "rust": {"type": "boolean", "description": "Write the project's kind in Rust."},
        },
        "required": ["name"],
        "not": {"required": ["python", "rust"]},
        "additionalProperties": false,
    });
    let errors = [
        ProgramReason::UnknownOption,
        ProgramReason::InvalidVariable,
        ProgramReason::InvalidArgument,
        ProgramReason::PathTaken,
        ProgramReason::WriteRefused,
    ];
    LeafDescription::new(Fields {
        path: PATH.to_owned(),
        description: "Write a new project, which passes as it stands, in a new folder under the one in which the program was started.".to_owned(),
        template: format!("{PROGRAM} {PATH} <name> [--python] [--rust]"),
        parameters: parameters.as_object().cloned().unwrap_or_default(),
        examples: vec![
            format!("{PROGRAM} {PATH} order-refunds"),
            format!("{PROGRAM} {PATH} order-refunds --rust"),
        ],
        effect: Effect::Write,
        untrusted: false,
        asks: Asks::NoServer,
        lasting: Lasting::Finishes {
            result: ResultSchema::of::<WrittenProject>(),
            timeout_seconds: TIMEOUT,
        },
        errors: errors.into_iter().map(LeafError::Program).collect(),
    })
}

/// Returns the value of the leaf's argument of `member` that `value`, as its word is written, gives, as the reader judges it: the name where it is a workflow's name that opens with a letter.
///
/// # Errors
///
/// What the name is to be, where it is not.
pub fn judged(member: &str, value: &str) -> Result<Value, Expected> {
    if member == "name" {
        return Named::written(value).map(|_| Value::String(value.to_owned()));
    }
    Ok(Value::String(value.to_owned()))
}

/// Returns what the leaf gives when it runs with `args`, in the folder that `folder` gives, the one in which the program was started.
///
/// # Errors
///
/// `invalid_argument` of `name` where `args` holds no name that the leaf takes, which the reader of the words refuses first; `path_taken` where anything stands at the new folder's path; and `write_refused`, with the path and the system's words, of the first write that the system refuses, after which the folder that the leaf made is removed where the system lets it.
pub fn ran(
    args: &Map<String, Value>,
    folder: &dyn Fn() -> io::Result<PathBuf>,
) -> Result<Written, ProgramRefusal> {
    let text = args.get("name").and_then(Value::as_str).unwrap_or_default();
    let named = Named::written(text).map_err(|Expected(expected)| {
        ProgramRefusal::InvalidArgument(output::InvalidArgument {
            argument: "name".to_owned(),
            expected,
            valid: None,
        })
    })?;
    let language = if args.get("rust").and_then(Value::as_bool) == Some(true) {
        Language::Rust
    } else {
        Language::Python
    };
    let files = files(&named, language);
    let write = &mut |path: &Path, bytes: &[u8]| std::fs::write(path, bytes);
    let made = written::written(folder(), named.name(), &files, write)?;
    let next_actions = test_and_dev(&made).map_or_else(Vec::new, Vec::from);
    Ok(Written {
        project: WrittenProject {
            folder: cut_path(&made),
            files: files.into_iter().map(|(path, _)| path).collect(),
        },
        next_actions,
    })
}

/// Returns the next actions of the new project, in their order: `kinegraph test` of `folder`, as the system resolves it, which rehearses its scenario, then `kinegraph dev` of it, which serves it; or none where `folder` is no UTF-8 text, since a next action runs as it is written, and one that cannot be written is left out (command line §2).
fn test_and_dev(folder: &Path) -> Option<[NextAction; 2]> {
    let folder = shell_word(folder.to_str()?);
    Some([
        NextAction {
            command: format!("{PROGRAM} test {folder}"),
            description: "Rehearse the project's scenario against its document.".to_owned(),
        },
        NextAction {
            command: format!("{PROGRAM} dev {folder}"),
            description: "Serve the project's folder on this machine while its author works on it."
                .to_owned(),
        },
    ])
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt as _;
    use std::path::Path;

    use super::test_and_dev;

    /// The leaf's next actions are left out where the new folder's path is no UTF-8 text, and are written where it is.
    ///
    /// Scenario: the next actions are written of the folder `/work/refunds`, then of a folder whose path holds the byte 0xFF.
    ///
    /// Expected behavior:
    /// - of `/work/refunds`, they are `kinegraph test /work/refunds`, then `kinegraph dev /work/refunds`;
    /// - of the other, there are none.
    #[cfg(unix)]
    #[test]
    fn a_folder_whose_path_is_no_utf8_text_has_no_next_action() {
        let bytes = OsString::from_vec(b"/work/\xffrefunds".to_vec());

        let written = test_and_dev(Path::new("/work/refunds"));
        let unwritten = test_and_dev(Path::new(&bytes));

        assert_eq!(
            written.map(|actions| actions.map(|action| action.command)),
            Some([
                "kinegraph test /work/refunds".to_owned(),
                "kinegraph dev /work/refunds".to_owned()
            ])
        );
        assert_eq!(unwritten, None);
    }
}
