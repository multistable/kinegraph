// SPDX-License-Identifier: Apache-2.0
//! What the authoring tests share of running the built program: one invocation from a folder, with the variables that it is given alone, read as its one line.

use std::ffi::OsString;
use std::path::Path;
use std::process::Command;

use serde_json::Value;

/// Returns the line that the program prints for `words`, run from `at` with `variables` alone, and its exit, where it wrote one line and nothing on standard error.
pub(crate) fn ran(
    words: &[&str],
    at: &Path,
    variables: &[(OsString, OsString)],
) -> (Value, Option<i32>) {
    let ran = Command::new(env!("CARGO_BIN_EXE_kinegraph"))
        .args(words)
        .current_dir(at)
        .env_clear()
        .envs(variables.iter().cloned())
        .output()
        .unwrap();
    let (out, err) = (
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr),
    );
    assert_eq!(
        (out.lines().count(), err.as_ref()),
        (1, ""),
        "{words:?}: {out}"
    );
    (serde_json::from_str(&out).unwrap(), ran.status.code())
}
