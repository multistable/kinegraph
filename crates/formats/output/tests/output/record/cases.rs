// SPDX-License-Identifier: Apache-2.0
//! The cases of a run's status, a firing's phase and what is open, in each published file that holds a run: each titled with its sum's name and its word.

use serde_json::{Value, json};

use crate::schemas::schema_at;

/// Each published file that holds a run.
const FILES: [&str; 4] = [
    "contracts/schemas/line.v1.json",
    "contracts/schemas/read.v1.json",
    "contracts/schemas/record.v1.json",
    "contracts/schemas/rehearsal.v1.json",
];

/// The titles of the cases of each sum of a record told apart by a tag, in the order in which its type writes them, then its later case.
const TITLES: [(&str, &[&str]); 3] = [
    (
        "Run",
        &[
            "RunPending",
            "RunRunning",
            "RunCompleted",
            "RunFailed",
            "RunCancelled",
            "RunLater",
        ],
    ),
    (
        "Firing",
        &[
            "FiringPending",
            "FiringRunning",
            "FiringSucceeded",
            "FiringFailed",
            "FiringSkipped",
            "FiringUpstreamFailed",
            "FiringCancelled",
            "FiringLater",
        ],
    ),
    ("Open", &["OpenJob", "OpenTimer", "OpenLater"]),
];

/// Each case is titled with its sum's name and its word, by which a model in another language names it, and the later case with the sum's name and `Later`.
///
/// Scenario: the definitions `Run`, `Firing` and `Open` of each file that holds a run are read.
///
/// Expected behavior:
/// - the titles of each one's cases are those of [`TITLES`], in its order.
#[test]
fn each_case_of_a_record_s_sums_is_titled_by_its_sum_and_its_word() {
    for file in FILES {
        let schema = schema_at(file).unwrap_or_default();
        for (sum, titles) in TITLES {
            let cases = schema["$defs"][sum]["anyOf"].as_array().cloned();
            let titled: Vec<Value> = (cases.iter().flatten())
                .map(|case| case["title"].clone())
                .collect();

            let expected: Vec<Value> = titles.iter().map(|title| json!(title)).collect();

            assert_eq!(titled, expected, "{file}: {sum}");
        }
    }
}
