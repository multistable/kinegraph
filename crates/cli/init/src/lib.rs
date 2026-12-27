// SPDX-License-Identifier: Apache-2.0
//! The leaf `init <name> [--python] [--rust]`, which asks no server and reaches no network: it writes a new project, which passes as it stands, in a new folder named `<name>`, under the folder in which the program was started (project §3).
//!
//! `<name>` is a workflow's name that opens with a letter (document §1), and is judged as its word is read; it names the folder, the workflow, and the files of its document and its scenario. The project's kind, `<namespace>.greet@1`, has `<name>` with each `-` written `_` for its namespace, and every other name that the leaf writes is the same in every project. With `--rust` the kind is written in Rust; with `--python`, or with neither, in Python. The description states under `not` that the two switches exclude each other, and the reader of the words refuses the second of them as `invalid_argument`.
//!
//! The leaf writes the project file, the document, the kind's code with the file by which the language's tools build and start it, the lock file that the code gives for `--manifests`, the scenario, the event file and `.gitignore`, and nothing else: this build carries no skills (project §6). The build file names the library at the program's version, exactly, and says nothing of where it is found. Each language's lock file is held in the build, with the namespace as its one variable text, since two libraries may write one kind's schemas in two ways.
//!
//! Its result is the new folder, as the system resolves it, and the paths of the files, each from that folder, in the order of the table of project §3; its next action is `kinegraph test` of the folder. It is refused as `path_taken` where anything stands at the folder's path, and as `write_refused` where the system refuses a write, after which no folder of its own is left where the system lets it be removed. A leaf gives its result or its refusal, and the program makes the line of it: it builds no line and prints nothing.

mod files;
mod name;
mod python;
mod rust;
mod spelt;
mod written;

use std::io;
use std::num::NonZeroU32;
use std::path::PathBuf;

use cli_runtime::{Expected, cut_path, shell_word};
use output::{
    Asks, Effect, Lasting, Leaf as Fields, LeafDescription, LeafError, NextAction, NotALeaf,
    PROGRAM, ProgramReason, ProgramRefusal, ResultSchema, WrittenProject,
};
use serde_json::{Map, Value, json};

use crate::files::{Language, files};
use crate::name::Named;
pub use crate::written::Write;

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
    /// The next actions: `kinegraph test` of the new folder.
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
/// The leaf's refusal, as [`written_by`] gives it.
pub fn ran(
    args: &Map<String, Value>,
    folder: &dyn Fn() -> io::Result<PathBuf>,
) -> Result<Written, ProgramRefusal> {
    written_by(args, folder, &mut |path, bytes| std::fs::write(path, bytes))
}

/// Returns what the leaf gives when it runs with `args`, in the folder that `folder` gives, each file written by `write`.
///
/// # Errors
///
/// `invalid_argument` of `name` where `args` holds no name that the leaf takes, which the reader of the words refuses first; `path_taken` where anything stands at the new folder's path; and `write_refused`, with the path and the system's words, of the first write that the system refuses, after which the folder that the leaf made is removed where the system lets it.
pub fn written_by(
    args: &Map<String, Value>,
    folder: &dyn Fn() -> io::Result<PathBuf>,
    write: &mut Write<'_>,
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
    let made = written::written(folder(), named.name(), &files, write)?;
    let found = made.to_string_lossy();
    let next_actions = vec![NextAction {
        command: format!("{PROGRAM} test {}", shell_word(&found)),
        description: "Rehearse the project's scenario against its document.".to_owned(),
    }];
    Ok(Written {
        project: WrittenProject {
            folder: cut_path(&made),
            files: files.into_iter().map(|(path, _)| path).collect(),
        },
        next_actions,
    })
}
