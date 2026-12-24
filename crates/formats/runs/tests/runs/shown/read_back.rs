// SPDX-License-Identifier: Apache-2.0
//! A record read back from the texts of its parts (record §7): what is read, what is read past, and each fault that makes parts no record that this build reads, one at a time.

use std::num::NonZeroU64;

use kinegraph_runs::record::{NotARecord, PartKind, PartText, Record};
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
/// Scenario: the parts of a running run's record are read back, each time with one fault: the pending firing's text holds no `tag`; it is not JSON; the run's status is `paused`, which this build does not know; the pending firing's phase is `held`, which it does not know.
///
/// Expected behavior:
/// - the firing's faults are `Unreadable` of `firings`, and the status's is `Unreadable` of `run`.
#[test]
fn a_part_whose_text_does_not_read_as_its_kind_is_unreadable_of_its_kind() {
    let mut not_json = record().parts();
    not_json[1].text = "{\"node\": ".to_owned();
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
    ];

    assert_eq!(
        faults.map(|parts| read(&parts)),
        [
            Err(NotARecord::Unreadable(PartKind::FIRINGS)),
            Err(NotARecord::Unreadable(PartKind::FIRINGS)),
            Err(NotARecord::Unreadable(PartKind::RUN)),
            Err(NotARecord::Unreadable(PartKind::FIRINGS)),
        ]
    );
}

/// A firing's work is read whole or not at all: some of its members and not all, or one whose value does not read, `null` among them, make the firing unreadable.
///
/// Scenario: the parts of a running run's record are read back, each time with one fault in the running firing's work: its `attempts` taken out, so that it holds two of the three; its attempt numbered 0; its `config` written `null`.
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
    ];

    assert_eq!(
        faults.map(|parts| read(&parts)),
        [const { Err(NotARecord::Unreadable(PartKind::FIRINGS)) }; 3]
    );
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
