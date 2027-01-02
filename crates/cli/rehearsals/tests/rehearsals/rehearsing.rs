// SPDX-License-Identifier: Apache-2.0
//! What `test` judges and rehearses of the scenarios that it took (command line §5, §8, scenario §1, §6): each held to its document, checked beside the lock file of the document's own folder, the folder of its path as the system resolves it, none rehearsed where one does not fit, a lock file that is not read before any scenario is said not to fit, and of two the first taken, a scenario that a link reaches read and refused at its path as the system resolves it, each rehearsed against its own document, and those that do not pass by their files, with how they stopped, `waiting`, `unanswered` and `refused` among them, and their differences.

use kinegraph_cli_rehearsals::NotTested;
use output::{FileUnreadable, ProgramRefusal, Tested};
use rehearsal::Fault;
use serde_json::{Value, json};

use crate::aids::{
    LOCK, completing, expecting, file, plain, refunded, refunding, refusal, tested, written,
};
use crate::shared::folder;

/// Returns the details of `refusal`, as the line's `error` writes them.
fn details(refusal: &ProgramRefusal) -> Value {
    Value::Object(refusal.details())
}

/// Where a scenario does not fit, `test` rehearses none and is refused as `scenario_refused`, with each scenario that does not fit by its file, and with no name where none was read.
///
/// Scenario: a folder holds a document, `a.scenario.json`, which fits it and whose rehearsal would not pass, since it expects the run to fail, and `b.scenario.json`, which holds no name; `test` is given the folder.
///
/// Expected behavior:
/// - it is refused as `scenario_refused`, of a count of 1;
/// - its one scenario is `b.scenario.json`'s file, with no name, refused as `malformed`.
#[test]
fn a_scenario_that_does_not_fit_refuses_and_none_is_rehearsed() {
    let folder = folder("astdnfranir");
    written(&folder, "d.workflow.json", plain("d"));
    written(
        &folder,
        "a.scenario.json",
        expecting("a", "d.workflow.json", "failed"),
    );
    let nameless = written(
        &folder,
        "b.scenario.json",
        r#"{"scenario":1,"document":"d.workflow.json"}"#,
    );

    let refused = refusal(tested(&[&folder], &folder));

    let held = details(&refused);
    assert!(
        matches!(refused, ProgramRefusal::ScenarioRefused(_)),
        "{refused:?}"
    );
    assert_eq!(held["count"], 1);
    let scenario = &held["scenarios"][0];
    assert_eq!(
        (
            &scenario["file"],
            scenario.get("scenario"),
            &scenario["reasons"][0]["reason"]
        ),
        (&json!(file(&nameless)), None, &json!("malformed"))
    );
    assert_eq!(held["scenarios"].as_array().map(Vec::len), Some(1));
}

/// A scenario whose document cannot be read is refused at `/document` as `document_unreadable`, by its file and its name, whether nothing stands there or its bytes are not text.
///
/// Scenario: a folder holds `a.scenario.json`, which names `missing.workflow.json`, where nothing stands, and `b.scenario.json`, which names `bytes.workflow.json`, whose bytes are not UTF-8; `test` is given the folder.
///
/// Expected behavior:
/// - it is refused as `scenario_refused`, of a count of 2, with each scenario by its file and its name, refused as `document_unreadable` at `/document`.
#[test]
fn a_document_that_cannot_be_read_is_its_scenario_s_document_unreadable() {
    let folder = folder("adtcbriassdu");
    let missing = written(
        &folder,
        "a.scenario.json",
        completing("a", "missing.workflow.json"),
    );
    written(&folder, "bytes.workflow.json", [0xff]);
    let bytes = written(
        &folder,
        "b.scenario.json",
        completing("b", "bytes.workflow.json"),
    );

    let refused = refusal(tested(&[&folder], &folder));

    let unreadable = json!([{"reason": "document_unreadable", "at": "/document"}]);
    assert_eq!(
        details(&refused),
        json!({"count": 2, "scenarios": [
            {"file": file(&missing), "scenario": "a", "reasons": unreadable},
            {"file": file(&bytes), "scenario": "b", "reasons": unreadable},
        ]})
    );
}

/// A scenario's document is read from the scenario's own folder, and checked beside the lock file of the document's own folder, not the scenario's; a document that the check refuses refuses its scenario as `document_refused`, with the check's findings.
///
/// Scenario: the folder `s` holds a scenario of `../docs/r.workflow.json`, a document that names `shop.refund@1`, beside which `docs` holds the lock file that states it; the folder `bare` holds the same document with no lock file, and a scenario of it; `test` is given `s`, then `bare`.
///
/// Expected behavior:
/// - of `s`, it rehearsed one scenario, which passed;
/// - of `bare`, it is refused as `scenario_refused`, its scenario as `document_refused` at `/document`, with at least one finding.
#[test]
fn a_document_is_checked_beside_the_lock_file_of_its_own_folder() {
    let folder = folder("adicbtlfoiof");
    let docs = folder.join("docs");
    written(&docs, "r.workflow.json", refunding("r"));
    written(&docs, "kinds.lock.json", LOCK);
    let beside = folder.join("s");
    written(
        &beside,
        "r.scenario.json",
        refunded("r", "../docs/r.workflow.json"),
    );
    let bare = folder.join("bare");
    written(&bare, "r.workflow.json", refunding("r"));
    written(&bare, "r.scenario.json", refunded("r", "r.workflow.json"));

    let checked = tested(&[&beside], &folder);
    let refused = refusal(tested(&[&bare], &folder));

    assert_eq!(checked, Ok(Tested { passed: 1 }));
    let reason = &details(&refused)["scenarios"][0]["reasons"][0];
    assert_eq!(
        (&reason["reason"], &reason["at"]),
        (&json!("document_refused"), &json!("/document"))
    );
    assert!(
        reason["findings"]
            .as_array()
            .is_some_and(|found| !found.is_empty()),
        "{reason}"
    );
}

/// A document's own folder is the folder of its path as the system resolves it, so a document that a symbolic link reaches is checked beside the lock file of the folder that holds the file, not the link's.
///
/// Scenario: the folder `docs` holds a document that names `shop.refund@1`, beside the lock file that states it; the folder `s` holds `r.workflow.json`, a symbolic link to that document, and a scenario of `r.workflow.json`, and no lock file; `test` is given `s`.
///
/// Expected behavior:
/// - it rehearsed one scenario, which passed.
#[test]
fn a_document_that_a_link_reaches_is_checked_beside_the_lock_file_of_the_file_s_folder() {
    let folder = folder("adtalricbtlfotfsf");
    let docs = folder.join("docs");
    let document = written(&docs, "r.workflow.json", refunding("r"));
    written(&docs, "kinds.lock.json", LOCK);
    let linked = folder.join("s");
    written(&linked, "r.scenario.json", refunded("r", "r.workflow.json"));
    std::os::unix::fs::symlink(&document, linked.join("r.workflow.json")).unwrap();

    let ran = tested(&[&linked], &folder);

    assert_eq!(ran, Ok(Tested { passed: 1 }));
}

/// A lock file beside a scenario's document that cannot be read refuses the invocation, with its path, before any scenario is said not to fit.
///
/// Scenario: a folder holds `a.scenario.json`, which holds no name and so does not fit, then `b.scenario.json`, of a document in the folder `locked`, whose lock file's bytes are not UTF-8; `test` is given the folder.
///
/// Expected behavior:
/// - it is refused as `file_unreadable`, `not_utf8`, of the lock file's path as the system resolves it.
#[test]
fn a_lock_file_that_cannot_be_read_refuses_before_any_scenario_is_said_not_to_fit() {
    let folder = folder("alftcbrrbasisntf");
    written(
        &folder,
        "a.scenario.json",
        r#"{"scenario":1,"document":"locked/d.workflow.json"}"#,
    );
    written(
        &folder,
        "b.scenario.json",
        completing("b", "locked/d.workflow.json"),
    );
    written(&folder, "locked/d.workflow.json", plain("d"));
    let lock = written(&folder, "locked/kinds.lock.json", [0xff]);

    let refused = refusal(tested(&[&folder], &folder));

    let path = file(&lock);
    assert_eq!(
        refused,
        ProgramRefusal::FileUnreadable(FileUnreadable::NotUtf8 { path })
    );
}

/// Of two lock files beside scenarios' documents that cannot be read, the first, in the order in which the scenarios were taken, refuses the invocation.
///
/// Scenario: the folders `one` and `two` each hold a document, a scenario of it, and a lock file whose bytes are not UTF-8; `test` is given `one` then `two`, and `two` then `one`.
///
/// Expected behavior:
/// - given `one` first, it is refused as `file_unreadable`, `not_utf8`, of `one`'s lock file;
/// - given `two` first, of `two`'s.
#[test]
fn of_two_lock_files_that_cannot_be_read_the_first_taken_refuses() {
    let folder = folder("otlftcbrtftr");
    let (one, two) = (folder.join("one"), folder.join("two"));
    let mut locks = Vec::new();
    for each in [&one, &two] {
        written(each, "d.workflow.json", plain("d"));
        written(each, "a.scenario.json", completing("a", "d.workflow.json"));
        locks.push(written(each, "kinds.lock.json", [0xff]));
    }

    let one_first = refusal(tested(&[&one, &two], &folder));
    let two_first = refusal(tested(&[&two, &one], &folder));

    let unreadable =
        |lock| ProgramRefusal::FileUnreadable(FileUnreadable::NotUtf8 { path: file(lock) });
    assert_eq!(one_first, unreadable(&locks[0]));
    assert_eq!(two_first, unreadable(&locks[1]));
}

/// A scenario that a symbolic link reaches, and whose bytes are not text, is refused at its path as the system resolves it, whichever path gives it first.
///
/// Scenario: a folder `a` holds `r.scenario.json`, a symbolic link to `r.scenario.json` of a folder `b`, whose bytes are not UTF-8; `test` is given `a` then `b`, and `b` then `a`.
///
/// Expected behavior:
/// - given `a` then `b`, it is refused as `file_unreadable`, `not_utf8`, of `b`'s scenario's path;
/// - given `b` then `a`, it is refused the same.
#[test]
fn a_scenario_that_a_link_reaches_and_that_is_not_text_is_refused_at_its_resolved_path() {
    let folder = folder("astlrintr");
    let a = folder.join("a");
    std::fs::create_dir(&a).unwrap();
    let scenario = written(&folder, "b/r.scenario.json", [0xff]);
    std::os::unix::fs::symlink(&scenario, a.join("r.scenario.json")).unwrap();
    let b = folder.join("b");

    let link_first = refusal(tested(&[&a, &b], &folder));
    let file_first = refusal(tested(&[&b, &a], &folder));

    let unreadable = FileUnreadable::NotUtf8 {
        path: file(&scenario),
    };
    assert_eq!(link_first, ProgramRefusal::FileUnreadable(unreadable));
    assert_eq!(file_first, link_first);
}

/// Where a scenario that was rehearsed does not pass, `test` is refused as `not_passed`, with how many passed and how many did not, and each that did not by its file, its name, how its rehearsal stopped and its differences, with no record.
///
/// Scenario: a folder holds a document whose run completes, `a.scenario.json`, which expects it to complete, and `b.scenario.json`, which expects it to fail; `test` is given the folder.
///
/// Expected behavior:
/// - it is refused as `not_passed`, of 1 passed and 1 not, whose one scenario is `b`'s, by its file, stopped as `ended`, with the difference of `/expect/status`, `failed` expected and `completed` found;
/// - its fix says to mend the document or the scenario, and, where what differs is the output of an effect or a process given no stand-in, to give it one, or, for a kind of the project's own, to change the kind's first example and lock again.
#[test]
fn a_scenario_that_does_not_pass_is_not_passed_with_its_differences() {
    let folder = folder("astdnpinpwid");
    written(&folder, "d.workflow.json", plain("d"));
    written(
        &folder,
        "a.scenario.json",
        completing("a", "d.workflow.json"),
    );
    let failing = written(
        &folder,
        "b.scenario.json",
        expecting("b", "d.workflow.json", "failed"),
    );

    let refused = refusal(tested(&[&folder], &folder));

    assert_eq!(
        details(&refused),
        json!({"passed": 1, "not_passed": 1, "scenarios": [{
            "stopped": "ended",
            "file": file(&failing),
            "scenario": "b",
            "differences": [{"at": "/expect/status", "expected": "failed", "found": "completed"}],
        }]})
    );
    assert_eq!(
        refused.reason().fix(),
        "Read each scenario's differences, and mend the document or the scenario that is wrong; where what differs is the output of an effect or a process given no stand-in, give it one in the scenario, or, for a kind of the project's own, change the first example in the kind's code and write the lock file again with `kinds lock`."
    );
}

/// A scenario whose rehearsal stops as `waiting` passes or does not by its differences alone, as one whose run ended does, and one that does not pass stands in `not_passed` as `waiting`, with no record.
///
/// Scenario: a folder holds a document that names the mounted process `shop.pack@1`, with the lock file that states it, and two scenarios of it whose stand-in closes nothing: `a.scenario.json`, which expects the run to be `running`; and, once `test` was given the folder, `b.scenario.json`, which expects it to complete, and `test` is given the folder again.
///
/// Expected behavior:
/// - given the first alone, it rehearsed one scenario, which passed;
/// - given both, it is refused as `not_passed`, of 1 passed and 1 not, whose one scenario is `b`'s, by its file, stopped as `waiting`, with the difference of `/expect/status`, `completed` expected and `running` found.
#[test]
fn a_scenario_whose_rehearsal_stops_waiting_passes_by_its_differences_alone() {
    let folder = folder("aswrswpbida");
    let document = json!({
        "kinegraph": 1,
        "name": "p",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "pack", "kind": "shop.pack@1"}
        ],
        "edges": [{"from": "start", "to": "pack"}]
    });
    written(&folder, "p.workflow.json", document.to_string());
    let mounted = json!({"lock": 1, "kinds": [{
        "manifest": 1,
        "kind": "shop.pack",
        "version": "1",
        "shape": "process",
        "description": "Pack an order.",
        "config": {"type": "object", "additionalProperties": false},
        "ports": {"packed": {"closes": true, "schema": {"type": "object"}}},
        "runner": "temporal",
        "timeout_seconds": 60
    }]});
    written(&folder, "kinds.lock.json", mounted.to_string());
    let closing_nothing = |name: &str, status: &str| {
        json!({
            "scenario": 1,
            "name": name,
            "document": "p.workflow.json",
            "stand_ins": {"pack": {"emits": []}},
            "expect": {"status": status}
        })
        .to_string()
    };
    written(&folder, "a.scenario.json", closing_nothing("a", "running"));
    let alone = tested(&[&folder], &folder);
    let other = written(
        &folder,
        "b.scenario.json",
        closing_nothing("b", "completed"),
    );
    let refused = refusal(tested(&[&folder], &folder));

    assert_eq!(alone, Ok(Tested { passed: 1 }));
    assert_eq!(
        details(&refused),
        json!({"passed": 1, "not_passed": 1, "scenarios": [{
            "stopped": "waiting",
            "file": file(&other),
            "scenario": "b",
            "differences": [{"at": "/expect/status", "expected": "completed", "found": "running"}],
        }]})
    );
}

/// A scenario whose rehearsal stops as `unanswered` does not pass, and stands in `not_passed` with the node that nothing answered.
///
/// Scenario: a folder holds a document that names `shop.refund@1`, whose manifest in the lock file beside it has no example, and a scenario of it with no stand-in; `test` is given the folder.
///
/// Expected behavior:
/// - it is refused as `not_passed`, of none passed and 1 not, whose one scenario stopped as `unanswered` at the node `refund`, with no difference.
#[test]
fn a_scenario_whose_rehearsal_stops_unanswered_does_not_pass() {
    let folder = folder("aswrsudnp");
    written(&folder, "r.workflow.json", refunding("r"));
    written(&folder, "kinds.lock.json", LOCK);
    let scenario = written(
        &folder,
        "r.scenario.json",
        completing("r", "r.workflow.json"),
    );

    let refused = refusal(tested(&[&folder], &folder));

    assert_eq!(
        details(&refused),
        json!({"passed": 0, "not_passed": 1, "scenarios": [{
            "stopped": "unanswered",
            "file": file(&scenario),
            "scenario": "r",
            "node": "refund",
            "differences": [],
        }]})
    );
}

/// A scenario whose start is refused does not pass, and stands in `not_passed` with the step at which its start was refused and no difference.
///
/// Scenario: a folder holds a document whose `input_schema` requires `cents`, and a scenario of it that gives no event and expects the run to complete; `test` is given the folder.
///
/// Expected behavior:
/// - it is refused as `not_passed`, of none passed and 1 not, whose one scenario is the scenario's, by its file, stopped as `refused`, with a refusal at the step `input`, and with no difference.
#[test]
fn a_scenario_whose_start_is_refused_does_not_pass() {
    let folder = folder("aswsirdnp");
    let document = plain("d").replacen(
        r#""nodes""#,
        r#""input_schema":{"type":"object","required":["cents"]},"nodes""#,
        1,
    );
    written(&folder, "d.workflow.json", document);
    let scenario = written(
        &folder,
        "a.scenario.json",
        completing("a", "d.workflow.json"),
    );

    let refused = refusal(tested(&[&folder], &folder));

    let held = details(&refused);
    let entry = &held["scenarios"][0];
    assert_eq!(
        (&held["passed"], &held["not_passed"]),
        (&json!(0), &json!(1))
    );
    assert_eq!(held["scenarios"].as_array().map(Vec::len), Some(1));
    assert_eq!(
        (
            &entry["stopped"],
            &entry["file"],
            &entry["scenario"],
            &entry["refusal"]["step"],
            &entry["differences"],
        ),
        (
            &json!("refused"),
            &json!(file(&scenario)),
            &json!("a"),
            &json!("input"),
            &json!([]),
        )
    );
}

/// Scenarios that name different documents are rehearsed alike, each against its own.
///
/// Scenario: a folder holds `plain.workflow.json`, a start and a wait, and `refunds.workflow.json`, a start and a refund, with the lock file that states the refund; `a.scenario.json` expects of the first a token of `pause`, and `b.scenario.json` of the second a refund that gives `r1`; `test` is given the folder.
///
/// Expected behavior:
/// - it rehearsed two scenarios, each of which passed.
#[test]
fn scenarios_that_name_different_documents_are_each_rehearsed_against_their_own() {
    let folder = folder("stndderearato");
    written(&folder, "plain.workflow.json", plain("plain"));
    written(&folder, "refunds.workflow.json", refunding("refunds"));
    written(&folder, "kinds.lock.json", LOCK);
    let paused = json!({"scenario": 1, "name": "a", "document": "plain.workflow.json", "expect": {"status": "completed", "tokens": [{"node": "pause"}]}});
    written(&folder, "a.scenario.json", paused.to_string());
    written(
        &folder,
        "b.scenario.json",
        refunded("b", "refunds.workflow.json"),
    );

    let ran = tested(&[&folder], &folder);

    assert_eq!(ran, Ok(Tested { passed: 2 }));
}

/// A scenario's own folder is the folder of its path as the system resolves it, so a scenario reached through a link names its document from where it stands.
///
/// Scenario: the folder `d` holds a document and `a.scenario.json`, of `d.workflow.json`; the folder `links` holds `l.scenario.json`, a symbolic link to that scenario, and no document; `test` is given `links`.
///
/// Expected behavior:
/// - it rehearsed one scenario, which passed.
#[test]
fn a_scenario_reached_through_a_link_names_its_document_from_where_it_stands() {
    let folder = folder("asrtalnidfwis");
    let at = folder.join("d");
    written(&at, "d.workflow.json", plain("d"));
    let scenario = written(&at, "a.scenario.json", completing("a", "d.workflow.json"));
    let links = folder.join("links");
    std::fs::create_dir(&links).unwrap();
    std::os::unix::fs::symlink(&scenario, links.join("l.scenario.json")).unwrap();

    let ran = tested(&[&links], &folder);

    assert_eq!(ran, Ok(Tested { passed: 1 }));
}

/// A fault of the program's own is said in fixed words, with the scenario's file: no text that another part of the program or a library wrote stands in it.
///
/// Scenario: the scenario `a.scenario.json` meets a scenario that passes its schema and is not read by its type, whose reading says "words of the reader"; then a word for a field left out that is not read.
///
/// Expected behavior:
/// - each is said as a fault of the program's own as it read or rehearsed the scenario `a.scenario.json`, then its case in fixed words, and the reader's words stand nowhere.
#[test]
fn a_fault_of_the_program_s_own_is_said_in_fixed_words() {
    let said = |fault| {
        let file = std::path::PathBuf::from("a.scenario.json");
        NotTested::Fault { file, fault }.to_string()
    };
    let opening = "the program met a fault of its own as it read or rehearsed the scenario `a.scenario.json`: ";

    let unread = said(Fault::NotReadByItsType("words of the reader".to_owned()));
    let left_out = said(Fault::LeftOut);

    assert_eq!(
        unread,
        format!("{opening}a scenario that passes its schema was not read by its type")
    );
    assert_eq!(
        left_out,
        format!("{opening}a word for a field left out was not read")
    );
}
