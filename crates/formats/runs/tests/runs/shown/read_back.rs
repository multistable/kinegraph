// SPDX-License-Identifier: Apache-2.0
//! A record read back from the texts of its parts (record §7): what is read, of each status and each phase, what is read past, and each fault that makes parts no record that this build reads, one at a time.

use std::num::NonZeroU64;

use kinegraph_runs::record::{
    Firing, NotARecord, PartKind, PartText, Phase, Record, Run, Status, Token,
};
use serde_json::{Map, Value, json};

use super::record_values as values;

/// Returns the record of a running run, with a pending firing of `pause`, a running one of `refund` with its work, and a token: its parts are the run's own fields, the two firings and the token, in that order.
fn record() -> Record {
    values::record(values::running_run())
}

/// Returns the parts of [`record`], with the text of the part at `index` edited by `edit`, as an object of JSON.
fn edited(index: usize, edit: impl FnOnce(&mut Map<String, Value>)) -> Vec<PartText> {
    let mut parts = record().parts();
    let mut object: Map<String, Value> = serde_json::from_str(&parts[index].text).unwrap();
    edit(&mut object);
    parts[index].text = Value::Object(object).to_string();
    parts
}

/// Returns the parts of [`record`], with the text of the part at `index` naming its member `member` a second time, at its end, with the value that it has.
fn named_twice(index: usize, member: &str) -> Vec<PartText> {
    let mut parts = record().parts();
    let object: Map<String, Value> = serde_json::from_str(&parts[index].text).unwrap();
    let again = format!(",{}:{}}}", json!(member), object[member]);
    parts[index].text.pop();
    parts[index].text.push_str(&again);
    parts
}

/// Returns what the parts `parts` read back as, as the record numbered 3.
fn read(parts: &[PartText]) -> Result<Record, NotARecord> {
    Record::from_parts(NonZeroU64::new(3).unwrap(), parts)
}

/// A record's parts read back as the record, and a member of a part's text that no case holds is read past.
///
/// Scenario: the parts of a running run's record, with a pending firing, a running one with its work and a token, are read back; then the same parts, with a member `later` that no case holds added to the run's own fields, to the firing with work and to the token.
///
/// Expected behavior:
/// - both read back as the record.
#[test]
fn a_record_s_parts_read_back_as_the_record_and_a_member_that_no_case_holds_is_read_past() {
    let mut later = record().parts();
    for part in &mut later {
        if part.kind != PartKind::FIRINGS || part.name.starts_with("refund") {
            let mut object: Map<String, Value> = serde_json::from_str(&part.text).unwrap();
            object.insert("later".to_owned(), json!({"held": [1]}));
            part.text = Value::Object(object).to_string();
        }
    }

    assert_eq!(
        (read(&record().parts()), read(&later)),
        (Ok(record()), Ok(record()))
    );
}

/// A record whose run's input nests as deep as a value may reads back as the record: the run's own fields stand one level above the input, past the 127 levels that `serde_json` reads by its default.
///
/// Scenario: the record of a running run whose input is lists nested 128 levels around the number 1, the deepest that a value may nest (bounds §1), is written as its parts and read back.
///
/// Expected behavior:
/// - it reads back as the record.
#[test]
fn a_record_whose_run_input_nests_as_deep_as_a_value_may_reads_back() {
    let mut run = values::running_run();
    run.input = (0..128).fold(json!(1), |inner, _| json!([inner]));
    let deep = values::record(run);

    assert_eq!(read(&deep.parts()), Ok(deep));
}

/// A part of a kind that this build does not read is refused, by its kind: one that this build names and no type of it holds, and one that it does not name.
///
/// Scenario: to the parts of a running run's record is added a part of kind `messages`, whose text is an object; then, apart, one of kind `elsewhere`.
///
/// Expected behavior:
/// - each is `UnknownKind` of its own kind.
#[test]
fn a_part_of_a_kind_that_this_build_does_not_read_is_refused_by_its_kind() {
    let with = |kind: PartKind| {
        let mut parts = record().parts();
        parts.push(PartText {
            kind,
            name: "m1".to_owned(),
            place: "m1".to_owned(),
            changed: NonZeroU64::MIN,
            text: "{}".to_owned(),
        });
        read(&parts)
    };
    let elsewhere = PartKind::new("elsewhere".to_owned());

    assert_eq!(
        (with(PartKind::MESSAGES), with(elsewhere.clone())),
        (
            Err(NotARecord::UnknownKind(PartKind::MESSAGES)),
            Err(NotARecord::UnknownKind(elsewhere))
        )
    );
}

/// A part whose text does not read as its kind is refused as unreadable of its kind, a status or a phase that this build does not know among them.
///
/// Scenario: the parts of a running run's record are read back, each time with one fault: the pending firing's text holds no `tag`; it is not JSON; the run's status is `paused`, which this build does not know; the pending firing's phase is `held`, which it does not know; the token's text is the list of its members, in their order, and no object; the token's text names `at` twice, the second time at 09:31; the run's labels name `team` twice, the second time with the text `ops`.
///
/// Expected behavior:
/// - the firing's faults are `Unreadable` of `firings`, the status's and the labels' are `Unreadable` of `run`, and each of the token's is `Unreadable` of `tokens`.
#[test]
fn a_part_whose_text_does_not_read_as_its_kind_is_unreadable_of_its_kind() {
    let mut not_json = record().parts();
    not_json[1].text = "{\"node\": ".to_owned();
    let mut listed = record().parts();
    listed[3].text = json!([
        r#"[["total",[]],"main"]"#,
        "total",
        "[]",
        "main",
        {"value": 300},
        "2026-12-22T09:30:00Z",
        2
    ])
    .to_string();
    let mut twice = record().parts();
    twice[3].text.pop();
    twice[3].text.push_str(r#","at":"2026-12-22T09:31:00Z"}"#);
    let mut labelled_twice = record().parts();
    labelled_twice[0].text = labelled_twice[0].text.replacen(
        r#""team":"billing""#,
        r#""team":"billing","team":"ops""#,
        1,
    );
    let faults = [
        edited(1, |firing| {
            firing.remove("tag");
        }),
        not_json,
        edited(0, |run| {
            run.insert("status".to_owned(), json!("paused"));
        }),
        edited(1, |firing| {
            firing.insert("phase".to_owned(), json!("held"));
        }),
        listed,
        twice,
        labelled_twice,
    ];

    assert_eq!(
        faults.map(|parts| read(&parts)),
        [
            Err(NotARecord::Unreadable(PartKind::FIRINGS)),
            Err(NotARecord::Unreadable(PartKind::FIRINGS)),
            Err(NotARecord::Unreadable(PartKind::RUN)),
            Err(NotARecord::Unreadable(PartKind::FIRINGS)),
            Err(NotARecord::Unreadable(PartKind::TOKENS)),
            Err(NotARecord::Unreadable(PartKind::TOKENS)),
            Err(NotARecord::Unreadable(PartKind::RUN)),
        ]
    );
}

/// A run past `pending` with no edition is unreadable: it holds its edition from its first step (record §2.1).
///
/// Scenario: the parts of a running run's record are read back with `edition` taken out of the run's own fields.
///
/// Expected behavior:
/// - it is `Unreadable` of `run`.
#[test]
fn a_run_past_pending_with_no_edition_is_unreadable() {
    let parts = edited(0, |run| {
        run.remove("edition");
    });

    assert_eq!(read(&parts), Err(NotARecord::Unreadable(PartKind::RUN)));
}

/// A firing's work is read whole or not at all: some of its members and not all, one named twice, or one whose value does not read, `null` among them, make the firing unreadable.
///
/// Scenario: the parts of a running run's record are read back, each time with one fault in the running firing's work: its `attempts` taken out, so that it holds two of the three; its attempt numbered 0; its `config` written `null`; its `secrets` holding an object that is no secret's read; its `attempts` named a second time, with the same value; its `config` named a second time, with the same value.
///
/// Expected behavior:
/// - each is `Unreadable` of `firings`.
#[test]
fn a_firing_s_work_is_read_whole_or_the_firing_is_unreadable() {
    let faults = [
        edited(2, |firing| {
            firing.remove("attempts");
        }),
        edited(2, |firing| firing["attempts"][0]["attempt"] = json!(0)),
        edited(2, |firing| {
            firing.insert("config".to_owned(), Value::Null);
        }),
        edited(2, |firing| firing["secrets"] = json!([{}])),
        named_twice(2, "attempts"),
        named_twice(2, "config"),
    ];

    assert_eq!(
        faults.map(|parts| read(&parts)),
        [const { Err(NotARecord::Unreadable(PartKind::FIRINGS)) }; 6]
    );
}

/// A part's `changed` is read up to the most, 2^53 − 1, and refused past it (types §2.6), of the run's own fields, a firing and a token alike.
///
/// Scenario: the run's own fields, the pending firing and the token of a running run's record are each read from its text with its `changed` written `9007199254740991`; then with it written `9007199254740992`.
///
/// Expected behavior:
/// - at the most, each is read, its `changed` the most;
/// - past it, each is refused.
#[test]
fn a_part_s_changed_is_read_up_to_the_most_and_refused_past_it() {
    let parts = record().parts();
    let at = |index: usize, changed: u64| {
        let mut object: Map<String, Value> = serde_json::from_str(&parts[index].text).unwrap();
        object.insert("changed".to_owned(), json!(changed));
        Value::Object(object).to_string()
    };
    let read = |changed: u64| {
        (
            (serde_json::from_str::<Run>(&at(0, changed)).ok()).map(|run| run.changed),
            (serde_json::from_str::<Firing>(&at(1, changed)).ok()).map(|firing| firing.changed),
            (serde_json::from_str::<Token>(&at(3, changed)).ok()).map(|token| token.changed),
        )
    };
    let most = NonZeroU64::new(9_007_199_254_740_991);

    assert_eq!(read(9_007_199_254_740_991), (most, most, most));
    assert_eq!(read(9_007_199_254_740_992), (None, None, None));
}

/// Parts with no part of the run's own fields, or with two, are no record.
///
/// Scenario: the parts of a running run's record are read back with the run's own fields taken out; then with them given twice.
///
/// Expected behavior:
/// - each is `NotOneRun`.
#[test]
fn parts_with_no_run_or_two_are_not_one_run() {
    let mut none = record().parts();
    none.remove(0);
    let mut two = record().parts();
    two.push(two[0].clone());

    assert_eq!(
        (read(&none), read(&two)),
        (Err(NotARecord::NotOneRun), Err(NotARecord::NotOneRun))
    );
}

/// A record of each status that the types hold reads back, with each firing of each phase alone, and an attempt handed out to no worker.
///
/// Scenario: a record is made of each run's own fields, pending, running, completed with an output, failed, cancelled, and completed with no key, no `started_by` and no labels; each with one firing of each phase alone: pending, running with its attempt open, succeeded after two attempts handed out, failed, skipped, failed because of what came before it, cancelled after it started, and cancelled before it did; and each with the running firing whose open attempt was handed out at 09:30:00.5 to no worker. Each record's parts are read back.
///
/// Expected behavior:
/// - each of the 54 records is read back as it was.
#[test]
fn a_record_of_each_status_and_each_phase_reads_back() {
    let mut handed = values::firings()[1].clone();
    let attempt = handed.newest_mut().unwrap();
    attempt.handed_out_at = Some(values::instant("2026-12-22T09:30:00.5Z"));
    assert_eq!(attempt.worker, None);
    let pending = values::run(Status::Pending, Vec::new());
    let runs = [pending, values::running_run()]
        .into_iter()
        .chain(values::ended_runs());
    let firings: Vec<_> = values::firings().into_iter().chain([handed]).collect();
    let mut records = Vec::new();
    for run in runs {
        for firing in &firings {
            let mut record = values::record(run.clone());
            record.firings = vec![firing.clone()];
            records.push(record);
        }
    }
    let cancelled = (records.iter()).filter(|record| {
        matches!(
            record.firings[0].phase,
            Phase::Cancelled {
                started_at: None,
                ..
            }
        )
    });
    assert_eq!((records.len(), cancelled.count()), (54, 6));

    for record in records {
        assert_eq!(read(&record.parts()), Ok(record));
    }
}

/// Two parts of a kind at one place are misplaced, whatever order they are given in.
///
/// Scenario: to the parts of a running run's record is added a second firing at the place of `pause`'s, whose text is `pause` skipped; the parts are read back as given and reversed.
///
/// Expected behavior:
/// - each is `Misplaced` of `firings`.
#[test]
fn two_parts_of_a_kind_at_one_place_are_misplaced() {
    let mut parts = record().parts();
    let mut skipped: Map<String, Value> = serde_json::from_str(&parts[1].text).unwrap();
    skipped.insert("phase".to_owned(), json!("skipped"));
    let mut second = parts[1].clone();
    second.text = Value::Object(skipped).to_string();
    parts.push(second);
    let reversed: Vec<_> = parts.iter().rev().cloned().collect();

    assert_eq!(
        (read(&parts), read(&reversed)),
        (
            Err(NotARecord::Misplaced(PartKind::FIRINGS)),
            Err(NotARecord::Misplaced(PartKind::FIRINGS))
        )
    );
}

/// Two firings whose places are swapped are misplaced: a firing stands at its node and its tag.
///
/// Scenario: the parts of a running run's record are read back with the places of the firings of `pause` and `refund` swapped.
///
/// Expected behavior:
/// - it is `Misplaced` of `firings`.
#[test]
fn firings_whose_places_are_swapped_are_misplaced() {
    let mut parts = record().parts();
    let pause = parts[1].place.clone();
    parts[1].place = parts[2].place.clone();
    parts[2].place = pause;

    assert_eq!(read(&parts), Err(NotARecord::Misplaced(PartKind::FIRINGS)));
}

/// A token whose place is not its position among the tokens is misplaced.
///
/// Scenario: the parts of a running run's record are read back with its one token at the place of the second position, `00000000000000000001`.
///
/// Expected behavior:
/// - it is `Misplaced` of `tokens`.
#[test]
fn a_token_out_of_its_sequence_is_misplaced() {
    let mut parts = record().parts();
    parts[3].place = format!("{:020}", 1);

    assert_eq!(read(&parts), Err(NotARecord::Misplaced(PartKind::TOKENS)));
}

/// A part whose name is not the one that its text is written under is misplaced.
///
/// Scenario: the parts of a running run's record are read back with the run's own fields named `run`, where their name is empty.
///
/// Expected behavior:
/// - it is `Misplaced` of `run`.
#[test]
fn a_part_named_otherwise_than_its_text_is_misplaced() {
    let mut parts = record().parts();
    parts[0].name = "run".to_owned();

    assert_eq!(read(&parts), Err(NotARecord::Misplaced(PartKind::RUN)));
}

/// A part kept under a `changed` that is not its text's is misplaced: the two are one number, said twice.
///
/// Scenario: the parts of a running run's record are read back with the token kept as changed at 1, where its text says 2: a number below the record's, so that only the two numbers differ.
///
/// Expected behavior:
/// - it is `Misplaced` of `tokens`.
#[test]
fn a_part_kept_under_another_changed_than_its_text_s_is_misplaced() {
    let mut parts = record().parts();
    parts[3].changed = NonZeroU64::MIN;

    assert_eq!(read(&parts), Err(NotARecord::Misplaced(PartKind::TOKENS)));
}

/// A part that changed after the record's number is misplaced: a record's number is that of the last write that changed it (record §1).
///
/// Scenario: the parts of a running run's record, numbered 3, are read back with the token changed at 4, in its text and as it is kept.
///
/// Expected behavior:
/// - it is `Misplaced` of `tokens`.
#[test]
fn a_part_that_changed_after_the_record_s_number_is_misplaced() {
    let mut parts = edited(3, |token| {
        token.insert("changed".to_owned(), json!(4));
    });
    parts[3].changed = NonZeroU64::new(4).unwrap();

    assert_eq!(read(&parts), Err(NotARecord::Misplaced(PartKind::TOKENS)));
}
