// SPDX-License-Identifier: Apache-2.0
//! A secret's value, as the library finds it in its file and puts it at its position in a job's configuration (worker §2).
//!
//! A job carries each read of a secret as a name and a position, and its configuration holds null at that position. [`filled`] finds each value in its file, at every attempt, and gives the configuration with the values in, or the failure of the first that it does not find.
//!
//! Laws:
//! - a value is the text of the file `<folder>/<space>/<name>`, opened by that path at every attempt and read whole; no folder is listed, and no value is kept from one attempt to the next;
//! - a file that ends with a carriage return and a line feed, or else with a line feed, and holds no other line feed, gives the text before that ending, and any other file everything that it holds, a byte-order mark and a space at either end among it;
//! - no refusal and no failure that the library makes here holds a value, or a path under the folder.
//!
//! The reads are synchronous, as a handler's code that does not wait is: a file that is slow to read holds the attempt's other work for as long.

use std::fmt;
use std::fs;
use std::path::Path;

use graphs::EngineErrorType;
use runs::{Error, Failure, SecretNotFound, SecretRead, SecretWhat};
use serde_json::{Map, Value};

/// Why a job is not one as worker §2 writes it. It names no position, since a position's steps can be keys of the configuration, which are the run's content (security §4).
const UNFORMED: &str =
    "a read of a secret names no position of the job's configuration that holds null";

/// A job whose read of a secret names no position of its configuration that holds null. Such a job is not one as worker §2 writes it, and nothing of it is filled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotInForm;

impl fmt::Display for NotInForm {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(UNFORMED)
    }
}

impl std::error::Error for NotInForm {}

/// A job's configuration with each secret's value at its position, or the failure of a secret whose value is not found.
pub(crate) enum Filled {
    /// The configuration, a copy of the job's, with each value in, and the values, in the order of the job's `secrets`.
    In {
        /// The configuration with the values in.
        config: Value,
        /// Each value put in.
        values: Vec<String>,
    },
    /// The failure `secret.not_found` of the first secret whose value is not found.
    Missing(Failure),
}

/// Returns a job's configuration with its secrets' values in, or the failure of the first that is not found.
///
/// `folder` is the folder of secrets, as `KINEGRAPH_SECRETS` names it, or none where nothing names one. Every position is judged before any file is opened. The values are then read in the order of the job's `secrets`; the first that is not found is the failure, and no other file is read.
///
/// # Errors
///
/// Where a read names no position of the configuration that holds null.
pub(crate) fn filled(
    config: &Map<String, Value>,
    space: &str,
    reads: &[SecretRead],
    folder: Option<&Path>,
) -> Result<Filled, NotInForm> {
    let mut config = Value::Object(config.clone());
    // serde_json's own reading of a pointer, by RFC 6901.
    if !reads.iter().all(|read| {
        config
            .pointer(read.at().as_str())
            .is_some_and(Value::is_null)
    }) {
        return Err(NotInForm);
    }
    let mut values = Vec::with_capacity(reads.len());
    for read in reads {
        match value(folder, space, read.name().as_str()) {
            Ok(value) => values.push(value),
            Err(what) => return Ok(Filled::Missing(missing(read.name().as_str(), what))),
        }
    }
    for (read, value) in reads.iter().zip(&values) {
        if let Some(position) = config.pointer_mut(read.at().as_str()) {
            *position = Value::String(value.clone());
        }
    }
    Ok(Filled::In { config, values })
}

/// Returns a secret's value, read from its file now, or what the library did not find.
fn value(folder: Option<&Path>, space: &str, name: &str) -> Result<String, SecretWhat> {
    let folder = folder.ok_or(SecretWhat::Folder)?;
    let Ok(read) = fs::read(folder.join(space).join(name)) else {
        if !entered(folder) {
            return Err(SecretWhat::Folder);
        }
        return Err(if entered(&folder.join(space)) {
            SecretWhat::File
        } else {
            SecretWhat::Space
        });
    };
    // Strict: a byte-order mark is part of the value.
    let text = String::from_utf8(read).map_err(|_| SecretWhat::Text)?;
    if text.matches('\n').count() == 1
        && let Some(line) = text.strip_suffix('\n')
    {
        return Ok(line.strip_suffix('\r').unwrap_or(line).to_owned());
    }
    Ok(text)
}

/// Returns whether a path is a folder that the library can enter, read by its status alone: the status of the folder's own entry `.`, which is read only through a folder that can be entered.
fn entered(path: &Path) -> bool {
    fs::metadata(path.join(".")).is_ok_and(|status| status.is_dir())
}

/// Returns the failure of a secret whose value is not found, which holds no path: its details are the type's (errors §3.1), and its message says the same to a person.
fn missing(name: &str, what: SecretWhat) -> Failure {
    let said = match what {
        SecretWhat::Folder => {
            "nothing names a folder of secrets, or what is named is no folder to enter"
        }
        SecretWhat::Space => "the folder of secrets holds no folder of the job's space to enter",
        SecretWhat::File => "the space's folder holds no file of its name to read",
        SecretWhat::Text => "its file is not UTF-8",
    };
    let details = SecretNotFound {
        name: name.to_owned(),
        what,
    };
    Failure {
        error: Error {
            error_type: EngineErrorType::SecretNotFound.error_type(),
            message: format!("No value of the secret `{name}` is found: {said}."),
            details: Some(details.details()),
        },
        retryable: false,
        retry_after_seconds: None,
    }
}
