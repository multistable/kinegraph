// SPDX-License-Identifier: Apache-2.0
//! The cases of a run's status, a firing's phase and what is open, in each published file that holds a run: each titled with its sum's name and its word, and a run of a status that a later build adds, which a reader knows to have ended by its `ended_at` (record §2, §3). The values are the runs crate's, whose own test holds the exact JSON that they write.

use serde_json::{Value, json};

use crate::record_values as values;
use crate::schemas::{complaints_of_at, schema_at, with};
use crate::values::written;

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

/// A run of a status that a later build adds is read whether it holds `ended_at` or not, and its `ended_at`, where it holds one, is an instant: a reader that does not know the status knows by it that the run has ended (record §2, §3).
///
/// Scenario: a running run that the types write is given the status `paused`, which no case of this build holds, and validated against the definition `Run` of each file that holds a run: as it is, with an `ended_at` of an instant, and with an `ended_at` of `5`.
///
/// Expected behavior:
/// - the run with no `ended_at` and the one with an instant pass;
/// - the one whose `ended_at` is `5` has a complaint.
#[test]
fn a_run_of_a_later_status_is_read_with_its_end_or_without_and_its_end_is_an_instant() {
    let later = with(
        &written(&values::running_run()),
        "",
        "status",
        Some(json!("paused")),
    );
    let ended = with(&later, "", "ended_at", Some(json!("2026-12-22T09:31:00Z")));
    let no_instant = with(&later, "", "ended_at", Some(json!(5)));
    for file in FILES {
        for read in [&later, &ended] {
            assert_eq!(
                complaints_of_at(file, "Run", read),
                Ok(Vec::new()),
                "{file}: {read}"
            );
        }
        assert_ne!(
            complaints_of_at(file, "Run", &no_instant),
            Ok(Vec::new()),
            "{file}"
        );
    }
}
