// SPDX-License-Identifier: Apache-2.0
//! What a test holds a text that the library writes to: a schema of `contracts/schemas/`, and, for a lock file, the check as well.

use check::{check_lock_file, parse};
use serde_json::Value;

/// The schema that every lock file passes.
const LOCK_SCHEMA: &str = include_str!("../../../../../../contracts/schemas/lock.v1.json");

/// Returns what keeps a text from passing a schema, each as the validator says it.
pub(crate) fn unmet(schema: &str, text: &str) -> Vec<String> {
    let schema: Value = serde_json::from_str(schema).unwrap();
    let validator = jsonschema::validator_for(&schema).unwrap();
    (validator.iter_errors(&serde_json::from_str(text).unwrap()))
        .map(|error| error.to_string())
        .collect()
}

/// Refuses a lock file, as text, that does not pass the schema of a lock file or that the check refuses.
pub(crate) fn locks(lock_file: &str) {
    assert_eq!(unmet(LOCK_SCHEMA, lock_file), Vec::<String>::new());
    check_lock_file(&parse(lock_file, None).unwrap()).unwrap();
}
