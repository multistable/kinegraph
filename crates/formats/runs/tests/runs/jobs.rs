// SPDX-License-Identifier: Apache-2.0
//! How many jobs a `take` asks for against API §7.1: from 1 to 100, as a server reads it.

use kinegraph_runs::{MaxJobs, Take};
use serde_json::{Value, json};

use crate::literals::read;

/// A count of jobs is read from 1 to 100 and refused outside them, and its schema, in `take`'s, says the same bounds in place.
///
/// Scenario: the integers 1, 100, 0 and 101, a negative one and a text are read as a count of jobs; then `take`'s schema is read at `max_jobs`.
///
/// Expected behavior:
/// - 1 and 100 are read, each as its count, and written back as the same integer;
/// - 0, 101, -1 and `"1"` are refused;
/// - `take`'s schema states `max_jobs` in place, an integer from 1 to 100, with no reference to a definition.
#[test]
fn a_count_of_jobs_is_read_from_1_to_100_and_no_other() {
    for jobs in [1, 100] {
        let count = read::<MaxJobs>(&json!(jobs));
        assert_eq!(count.map(MaxJobs::jobs), Some(jobs));
        assert_eq!(count.map(|count| json!(count)), Some(json!(jobs)));
    }
    for refused in [json!(0), json!(101), json!(-1), json!("1")] {
        assert_eq!(read::<MaxJobs>(&refused), None, "{refused}");
    }

    let schema = serde_json::to_value(schemars::schema_for!(Take)).unwrap();
    let jobs = &schema["properties"]["max_jobs"];
    assert_eq!(
        (
            &jobs["type"],
            &jobs["minimum"],
            &jobs["maximum"],
            &jobs["$ref"]
        ),
        (&json!("integer"), &json!(1), &json!(100), &Value::Null)
    );
}
