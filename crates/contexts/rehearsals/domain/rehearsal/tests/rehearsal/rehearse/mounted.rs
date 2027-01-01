// SPDX-License-Identifier: Apache-2.0
//! What a rehearsal answers in place of a mounted process's work (scenario §2, §4, §6): the emissions of its stand-in, each at its instant and by its own id, on a port that the kind states or on `failed`; its kind's first example, or nothing at all, at which the rehearsal stops; and a stand-in that closes nothing, which leaves the rehearsal waiting.

use kinegraph_rehearsals::{Difference, ExpectedToken, Rehearsed};
use kinegraph_runs::Status;
use serde_json::{Value, json};

use super::aids::{START, attempts, no_box, record_of, rehearsed, tokens};
use super::steps::{instant, made};
use crate::pointer;

/// Returns the payload of the token that `node` emitted in `record`, or none where it emitted none.
#[cfg(test)]
fn payload(record: &Value, node: &str) -> Option<Value> {
    (record["tokens"].as_array().unwrap().iter())
        .find(|token| token["node"] == node)
        .map(|token| token["payload"].clone())
}

/// Returns `words`, the commands of a step as [`made`] writes them.
#[cfg(test)]
fn words(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| (*word).to_owned()).collect()
}

/// Each entry of a mounted process's stand-in is an emission of its firing, due its `after_seconds` after the firing started and not after the run did, and by an id of its firing and of its number in the list, which its place in time does not change (scenario §2, §4). One that comes once the firing is closed is given to the machine, which refuses it, and changes nothing; the job is handed to no one and nothing settles it, and the step that closes the firing asks `cancel` for it.
///
/// Scenario: a run waits 60 seconds, and then starts `pack` and `label`, two mounted processes, while another wait of an hour goes on: `pack`'s stand-in emits on `lost` after 30.5 seconds and, second in its list, on `packed` after 10; and `label`'s emits on `lost`, with no payload, as it starts.
///
/// Expected behavior:
/// - six steps are made: the start; the wait's end, asking `run` of `pack` and of `label`; `label`'s emission at the same instant, asking `cancel`; `pack`'s second entry 10 seconds later, asking `cancel`; its first, 30.5 seconds after it started, asking nothing; and the hour's end, asking `finish`;
/// - the run completes, with one token of `label`, an empty object on `lost`, whose id names the firing and the entry 1, and one of `pack`, `{"boxes": 2}` on `packed`, whose id names its firing and the entry 2;
/// - each of the two has one attempt, which ended as its firing closed, with no `failure`, no `worker` and no `handed_out_at`.
#[test]
fn each_entry_is_emitted_at_its_instant_by_the_id_of_its_firing_and_its_number() {
    let (rehearsed, steps) = made("two packed beside a longer wait");
    assert_eq!(
        steps,
        [
            (
                "started",
                instant(START),
                words(&["set_timer", "set_timer"])
            ),
            (
                "timer_fired",
                instant("2000-01-01T00:01:00Z"),
                words(&["run pack 1", "run label 1"])
            ),
            (
                "emitted",
                instant("2000-01-01T00:01:00Z"),
                words(&["cancel"])
            ),
            (
                "emitted",
                instant("2000-01-01T00:01:10Z"),
                words(&["cancel"])
            ),
            ("emitted", instant("2000-01-01T00:01:30.5Z"), words(&[])),
            (
                "timer_fired",
                instant("2000-01-01T01:00:00Z"),
                words(&["finish"])
            ),
        ]
    );
    let record = record_of(&rehearsed);
    assert_eq!(record["run"]["status"], "completed");
    let emitted: Vec<Value> = (record["tokens"].as_array().unwrap().iter())
        .filter(|token| token["node"] == "pack" || token["node"] == "label")
        .map(|token| json!([token["port"], token["payload"], token["id"], token["at"]]))
        .collect();
    assert_eq!(
        emitted,
        [
            json!([
                "lost",
                {},
                r#"["arrival","[[\"label\",[]],1]"]"#,
                "2000-01-01T00:01:00Z"
            ]),
            json!(["packed", {"boxes": 2}, r#"["arrival","[[\"pack\",[]],2]"]"#, "2000-01-01T00:01:10Z"]),
        ]
    );
    for (node, closed) in [
        ("pack", "2000-01-01T00:01:10Z"),
        ("label", "2000-01-01T00:01:00Z"),
    ] {
        let attempts = attempts(&record, node);
        assert_eq!(attempts.len(), 1, "{node}");
        assert_eq!(attempts[0]["ended_at"], closed, "{node}");
        for absent in ["failure", "worker", "handed_out_at"] {
            assert_eq!(attempts[0].get(absent), None, "{node} {absent}");
        }
    }
}

/// Of two things due at one instant, the one that was owed first goes first: of one stand-in's entries, the first in its list, so the list's order says on which port the node closes; and of what one step asks for, a mounted process's work among its timers, what its first command calls for (scenario §4, machine §6).
///
/// Scenario: `pack`, a mounted process, emits on `lost` and then on `packed`, each 30 seconds after the run started. Then a run starts a wait of 60 seconds, `pack`, and another wait of 60 seconds, in that order, and `pack` emits on `lost` after 60.
///
/// Expected behavior:
/// - the first run closes `pack` on `lost`, by the one token that it emits, whose id names the entry 1, and ends in that step, the second of two;
/// - the second makes four steps: the start, asking `set_timer`, `run` of `pack` and `set_timer`; and, 60 seconds later, a timer's, the emission's, asking `cancel`, and the other timer's, asking `finish`.
#[test]
fn of_what_is_due_at_one_instant_what_was_owed_first_goes_first() {
    let (rehearsed, steps) = made("lost, then packed, at one instant");
    let record = record_of(&rehearsed);
    let emitted: Vec<_> = (record["tokens"].as_array().unwrap().iter())
        .filter(|token| token["node"] == "pack")
        .map(|token| [&token["port"], &token["id"]])
        .collect();
    let first = json!(r#"["arrival","[[\"pack\",[]],1]"]"#);
    assert_eq!(emitted, [[&json!("lost"), &first]]);
    let start = instant(START);
    let closed = instant("2000-01-01T00:00:30Z");
    assert_eq!(
        steps,
        [
            ("started", start, words(&["run pack 1"])),
            ("emitted", closed, words(&["cancel", "finish"])),
        ]
    );

    let (_, steps) = made("packed between two waits, at one instant");
    let due = instant("2000-01-01T00:01:00Z");
    assert_eq!(
        steps,
        [
            (
                "started",
                start,
                words(&["set_timer", "run pack 1", "set_timer"])
            ),
            ("timer_fired", due, words(&[])),
            ("emitted", due, words(&["cancel"])),
            ("timer_fired", due, words(&["finish"])),
        ]
    );
}

/// A mounted process closes on the port that its stand-in names, `failed` among them, where the payload is an error of its kind's, and the run goes on as it does with the process's own work: by the edge on that port, or, where nothing answers for `failed`, to an end that names the node (scenario §2, foundations §2.3). A rehearsal whose run has ended stops there, whatever is owed.
///
/// Scenario: a run starts `pack`, a mounted process, before the transform `sent` on `packed`; its stand-in emits `{"boxes": 2}` on `packed` as the firing starts, and on `lost` a minute later; on `packed` after a day; `shop.no_box`, with its details, on `failed`, where the transform `told` is on it; and the same where nothing is.
///
/// Expected behavior:
/// - the first completes as it starts, and the second a day later, each with `pack`'s token on `packed` and then `sent`'s, which holds what `pack` emitted, and with no other after them;
/// - the first makes two steps, both at the start's instant: the start, asking `run` of `pack`, and the emission on `packed`, asking `cancel` and `finish`; what is owed a minute later is given to no step;
/// - the third completes, with `pack`'s token on `failed`, the stand-in's error as it stands, and then `told`'s;
/// - the fourth fails with `run.unanswered_failure` of the node `pack`, whose token on `failed` is the same error.
#[test]
fn a_mounted_process_closes_on_the_port_that_its_stand_in_names() {
    let boxes = json!({"boxes": 2});
    for (name, status, ended_at, port, payload_of_pack, after) in [
        (
            "packed as it starts, then lost",
            "completed",
            START,
            "packed",
            &boxes,
            Some("sent"),
        ),
        (
            "packed after a day",
            "completed",
            "2000-01-02T00:00:00Z",
            "packed",
            &boxes,
            Some("sent"),
        ),
        (
            "no box, answered",
            "completed",
            START,
            "failed",
            &no_box(),
            Some("told"),
        ),
        (
            "no box, unanswered",
            "failed",
            START,
            "failed",
            &no_box(),
            None,
        ),
    ] {
        let record = record_of(&rehearsed(name).unwrap());
        assert_eq!(
            [&record["run"]["status"], &record["run"]["ended_at"]],
            [&json!(status), &json!(ended_at)],
            "{name}"
        );
        let mut expected = vec![("start", "main"), ("pack", port)];
        expected.extend(after.map(|node| (node, "main")));
        let expected: Vec<_> = (expected.iter())
            .map(|(node, port)| ((*node).to_owned(), (*port).to_owned()))
            .collect();
        assert_eq!(tokens(&record), expected, "{name}");
        assert_eq!(payload(&record, "pack").as_ref(), Some(payload_of_pack));
        if let Some(node) = after {
            let read = json!({"value": payload_of_pack});
            assert_eq!(payload(&record, node), Some(read), "{name}");
        }
    }
    let start = instant(START);
    assert_eq!(
        made("packed as it starts, then lost").1,
        [
            ("started", start, words(&["run pack 1"])),
            ("emitted", start, words(&["cancel", "finish"])),
        ]
    );
    let failed = record_of(&rehearsed("no box, unanswered").unwrap());
    let error = &failed["run"]["error"];
    assert_eq!(
        (&error["type"], &error["details"]),
        (
            &json!("run.unanswered_failure"),
            &json!({"nodes": ["pack"]})
        )
    );
}

/// An error of the engine's that a stand-in gives on `failed` is handed to the machine as it stands, which takes none but those that the kind states: the firing closes on `failed` with `emission.violated` (scenario §2, types §2.5, errors §4). So a scenario that was converted closes a process whose child crashed (converting §6).
///
/// Scenario: a run starts `pack`, a mounted process whose stand-in emits `closing.missing` on `failed`, with the transform `told` on that port.
///
/// Expected behavior:
/// - the run completes, and `pack`'s token on `failed` holds `emission.violated`, whose violation is at `/type`, found a string, and expects the two types that the kind states;
/// - `told` emitted that error.
#[test]
fn an_error_of_the_engine_s_on_failed_closes_with_emission_violated() {
    let record = record_of(&rehearsed("an end with nothing closed, answered").unwrap());
    assert_eq!(record["run"]["status"], "completed");
    let error = payload(&record, "pack").unwrap();
    assert_eq!(
        (&error["type"], &error["details"]),
        (
            &json!("emission.violated"),
            &json!({
                "at": "/type",
                "expected": "one of [\"shop.busy\",\"shop.no_box\"]",
                "found": "string"
            })
        )
    );
    assert_eq!(payload(&record, "told"), Some(json!({"value": error})));
}

/// A mounted process whose stand-in closes nothing leaves its firing open, and the rehearsal stops as `waiting` once nothing more is due: its record says what the run waits for, and its expectations are read there (scenario §2, §6). Its kind's example does not answer for a stand-in that has no entry.
///
/// Scenario: a run starts `pack`, a mounted process whose manifest holds examples and whose stand-in is `{"emits": []}`: once expecting the run to be `running` and a token of `start`; and once expecting it to be `completed` and a token of `sent`, which comes after `pack`.
///
/// Expected behavior:
/// - each stops as `waiting`, with its scenario's name, the run `running` with no `ended_at`, and the one thing open `pack`'s job, not handed out;
/// - the first finds no difference;
/// - the second finds the status, `running` where `completed` was expected, and then the token of `sent`, with none found.
#[test]
fn a_stand_in_that_closes_nothing_leaves_the_rehearsal_waiting() {
    let status = Difference::Status {
        at: pointer("/expect/status"),
        expected: Status::Completed,
        found: Status::Running,
    };
    let sent = Difference::Token {
        at: pointer("/expect/tokens/0"),
        expected: ExpectedToken {
            node: graphs::Name("sent".to_owned()),
            port: None,
            holds: None,
        },
        found: None,
    };
    for (name, expected) in [
        ("nothing closed, expecting running", Vec::new()),
        ("nothing closed, expecting completed", vec![status, sent]),
    ] {
        let rehearsed = rehearsed(name).unwrap();
        let record = record_of(&rehearsed);
        let Rehearsed::Waiting {
            scenario,
            arrivals: _,
            record: _,
            differences,
        } = rehearsed
        else {
            panic!("{rehearsed:?}");
        };
        assert_eq!(
            (scenario.0.as_str(), differences),
            ("a rehearsal", expected)
        );
        assert_eq!(
            (&record["run"]["status"], record["run"].get("ended_at")),
            (&json!("running"), None)
        );
        let open: Vec<Value> = (record["run"]["open"].as_array().unwrap().iter())
            .map(|open| json!([open["open"], open["node"], open["handed_out"]]))
            .collect();
        assert_eq!(open, [json!(["job", "pack", false])], "{name}");
    }
}

/// A mounted process with no stand-in is answered from the first example of its kind's manifest, its one emission as the firing starts, and one with neither stops the rehearsal as `unanswered`, which compares nothing (scenario §2, §6).
///
/// Scenario: a run starts `pack`, a mounted process with no stand-in, before the transform `sent` on `packed`: once beside a manifest with two examples, on `packed` and on `lost`, and once beside one with none, expecting the run to complete.
///
/// Expected behavior:
/// - with the examples, the run completes at the instant at which it started, `pack` having emitted the first example's output on `packed`, and nothing on `lost`;
/// - without, the rehearsal stops as `unanswered` at `pack`, with no difference.
#[test]
fn a_mounted_process_is_answered_from_its_example_or_the_rehearsal_stops_unanswered() {
    let with_example = record_of(&rehearsed("packed by its example").unwrap());
    assert_eq!(
        [
            &with_example["run"]["status"],
            &with_example["run"]["ended_at"]
        ],
        [&json!("completed"), &json!(START)]
    );
    assert_eq!(payload(&with_example, "pack"), Some(json!({"boxes": 1})));
    assert_eq!(
        payload(&with_example, "sent"),
        Some(json!({"value": {"boxes": 1}}))
    );

    let without = rehearsed("nothing that packs").unwrap();
    let Rehearsed::Unanswered {
        scenario: _,
        node,
        arrivals: _,
        record: _,
        differences,
    } = without
    else {
        panic!("{without:?}");
    };
    assert_eq!((node.0.as_str(), differences.len()), ("pack", 0));
}
