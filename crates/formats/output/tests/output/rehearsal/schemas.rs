// SPDX-License-Identifier: Apache-2.0
//! A scenario, what a rehearsal gives and a scenario's refusal, against the schemas that the crate writes for them. The values are the rehearsals crate's, whose own test holds the exact JSON that they write.

use kinegraph_runs::GivenInstant;
use serde_json::{Value, json};

use crate::instant_texts::{GIVEN, GIVEN_REFUSED_FOR_CALENDAR, GIVEN_REFUSED_FOR_FORM};
use crate::rehearsal_values as values;
use crate::schemas::{File, complaints_at, complaints_of_at, planted_findings, with};
use crate::values::written;

/// Where the crate writes the schema of what a rehearsal gives and of a scenario's refusal.
const REHEARSAL: &str = "contracts/schemas/rehearsal.v1.json";

/// What the types write passes its schema: a scenario its file's, and what a rehearsal gives and a refusal their definitions and the schema's root.
///
/// Scenario: the scenario with only what it needs and the one that gives every field are validated against `contracts/schemas/scenario.v1.json`; a rehearsal that ended, one that stopped waiting, one that stopped unanswered and one whose start was refused against the definition `Rehearsed` of `contracts/schemas/rehearsal.v1.json`, and the six refusals, of item 1, of item 2 and of items 3 to 5, with one thing of each reason among them, against `ScenarioRefusal`, each read alone, and each against the schema's root.
///
/// Expected behavior:
/// - each passes, with no complaint.
#[test]
fn every_value_that_the_types_write_passes_its_schema() {
    for scenario in [values::bare_scenario(), values::whole_scenario()] {
        let scenario = written(&scenario);
        assert_eq!(
            File::Scenario.complaints(&scenario),
            Ok(Vec::new()),
            "{scenario}"
        );
    }
    let mut given: Vec<(&str, Value)> = values::rehearsals()
        .iter()
        .map(|rehearsed| ("Rehearsed", written(rehearsed)))
        .collect();
    given.extend(
        values::refusals()
            .iter()
            .map(|refusal| ("ScenarioRefusal", written(refusal))),
    );
    for (definition, value) in given {
        assert_eq!(
            complaints_of_at(REHEARSAL, definition, &value),
            Ok(Vec::new()),
            "{definition}: {value}"
        );
        assert_eq!(complaints_at(REHEARSAL, &value), Ok(Vec::new()), "{value}");
    }
}

/// A scenario's schema takes what the page allows and nothing else: every object is exact, an answer holds exactly one of its two fields, a stand-in is of one form, an arrival of one case, and a message goes to a receive or to a process (scenario §1 to §3, §5).
///
/// Scenario: the scenario that gives every field is planted with one fault at a time and validated against its file's schema: a field that the page does not name at its root; an answer with both `output` and `error`; an answer with neither; `attempts` empty; a stand-in with both `emits` and `output`; an emission with no `port`, and one 1 second before its firing started; an arrival with both `message` and `stop`; a message with both `receive` and `node`; a message to a receive with no `payload`; an answer `provide`, which is a question's; a held firing's `again` beside a comment, which only an approval's answer takes; a stop that holds a member; an expected token with no `node`, and one with a member that the page does not name; the expected status `pending`; a receipt with no `edge`, and one `delivered`, which is none of the six; a version of 2; and no `document`.
///
/// Expected behavior:
/// - each planted scenario has a complaint.
#[test]
fn a_scenario_s_schema_takes_what_the_page_allows_and_nothing_else() {
    let whole = written(&values::whole_scenario());
    let planted = [
        with(&whole, "", "later", Some(json!(1))),
        with(
            &whole,
            "/stand_ins/refund/attempts",
            "0",
            Some(
                json!({"output": {}, "error": {"type": "shop.busy", "message": "m", "retryable": true}}),
            ),
        ),
        with(&whole, "/stand_ins/refund/attempts", "0", Some(json!({}))),
        with(&whole, "/stand_ins/refund", "attempts", Some(json!([]))),
        with(&whole, "/stand_ins/notify", "emits", Some(json!([]))),
        with(&whole, "/stand_ins/pick/emits/1", "port", None),
        with(
            &whole,
            "/stand_ins/pick/emits/1",
            "after_seconds",
            Some(json!(-1)),
        ),
        with(
            &whole,
            "/arrivals/6",
            "message",
            Some(json!({"receive": "returns", "payload": {}})),
        ),
        with(&whole, "/arrivals/0/message", "node", Some(json!("desk"))),
        with(&whole, "/arrivals/0/message", "payload", None),
        with(
            &whole,
            "/arrivals/2/answer",
            "answer",
            Some(json!("provide")),
        ),
        with(&whole, "/arrivals/6/stop", "run", Some(json!("r1"))),
        with(&whole, "/arrivals/4/answer", "comment", Some(json!("late"))),
        with(&whole, "/expect/tokens/0", "node", None),
        with(&whole, "/expect/tokens/0", "count", Some(json!(2))),
        with(&whole, "/expect", "status", Some(json!("pending"))),
        with(&whole, "/expect/receipts/0", "edge", None),
        with(
            &whole,
            "/expect/receipts/0",
            "receipt",
            Some(json!("delivered")),
        ),
        with(&whole, "", "scenario", Some(json!(2))),
        with(&whole, "", "document", None),
    ];
    for scenario in planted {
        assert_ne!(
            File::Scenario.complaints(&scenario),
            Ok(Vec::new()),
            "{scenario}"
        );
    }
}

/// What a rehearsal gives holds what its way of stopping holds: an ended, a waiting or an unanswered rehearsal needs its record, a refused one its refusal, and an unanswered or refused one has no difference. A member that its way does not hold is read past, whether another way holds it or none does, and so is a way of stopping that this build does not write, which a later build may add (API §1, §9; scenario §6; versions §2).
///
/// Scenario: the values are planted with one fault at a time and validated against their definitions: an ended rehearsal with no `record`, and with no `differences`; a waiting one with each of the two left out; an unanswered one with no `node`, and with a difference; a refused one with no `refusal`, and with a difference; a difference with no `at`; and a difference of `status` whose `found` is a token's, as only a difference of an entry of `tokens` holds; and a token found whose `holds` has a key that is no JSON Pointer, which a schema read past keeps refusing, since a pattern states its keys. Then a refused rehearsal with the ended one's `record`, an ended rehearsal and a refusal with a member that no case holds, and a rehearsal that stopped `paused`, which this build does not write.
///
/// Expected behavior:
/// - each planted value has a complaint;
/// - each with a member that its way does not hold, and the one of a later way, has none.
#[test]
fn a_rehearsal_holds_what_its_way_of_stopping_holds() {
    let [ended, waiting, unanswered, refused] =
        values::rehearsals().map(|rehearsed| written(&rehearsed));
    let refusal = written(&values::refusals()[4]);
    let difference = ended["differences"][0].clone();
    let planted = [
        ("Rehearsed", with(&ended, "", "record", None)),
        ("Rehearsed", with(&ended, "", "differences", None)),
        ("Rehearsed", with(&waiting, "", "record", None)),
        ("Rehearsed", with(&waiting, "", "differences", None)),
        ("Rehearsed", with(&unanswered, "", "node", None)),
        (
            "Rehearsed",
            with(
                &unanswered,
                "",
                "differences",
                Some(json!([difference.clone()])),
            ),
        ),
        ("Rehearsed", with(&refused, "", "refusal", None)),
        (
            "Rehearsed",
            with(&refused, "", "differences", Some(json!([difference]))),
        ),
        ("Rehearsed", with(&ended, "/differences/0", "at", None)),
        (
            "Rehearsed",
            with(
                &ended,
                "/differences/0",
                "found",
                Some(json!({"port": "main", "holds": {}})),
            ),
        ),
        (
            "Rehearsed",
            with(
                &ended,
                "/differences/1/found/holds",
                "refund_id",
                Some(json!("r2")),
            ),
        ),
    ];
    for (definition, value) in planted {
        assert_ne!(
            complaints_of_at(REHEARSAL, definition, &value),
            Ok(Vec::new()),
            "{definition}: {value}"
        );
    }
    for (definition, past) in [
        (
            "Rehearsed",
            with(&refused, "", "record", Some(ended["record"].clone())),
        ),
        ("Rehearsed", with(&ended, "", "later", Some(json!(1)))),
        (
            "ScenarioRefusal",
            with(&refusal, "", "later", Some(json!(1))),
        ),
        (
            "Rehearsed",
            with(&ended, "", "stopped", Some(json!("paused"))),
        ),
    ] {
        assert_eq!(
            complaints_of_at(REHEARSAL, definition, &past),
            Ok(Vec::new()),
            "{definition}: {past}"
        );
    }
}

/// What a rehearsal's arrivals were answered is there whatever way it stopped, and holds what the call of each gives: of a message, its verdict, with the violation beside `violated`; and of a refused rehearsal there is none. A verdict that this build does not give, and what an arrival that is no message is answered, which a later build may add, are read past (API §1, §7.1; scenario §6; versions §2).
///
/// Scenario: a rehearsal of each of the four ways of stopping is given with no `arrivals`; a refused one with an arrival answered; and an ended one whose arrival is answered `violated` with no `violation`. Then an ended one whose arrivals are answered `held_back`, as no message is here, and what the calls `stop` and `answer` give: a `status`, nothing, and a `reason`.
///
/// Expected behavior:
/// - each of the six has a complaint;
/// - the last has none.
#[test]
fn a_rehearsal_s_arrivals_hold_what_their_calls_give() {
    let whole = values::rehearsals().map(|rehearsed| written(&rehearsed));
    let [ended, _, _, refused] = &whole;
    let answered = |rehearsed, arrivals| with(rehearsed, "", "arrivals", Some(arrivals));
    let mut planted: Vec<Value> = (whole.iter())
        .map(|rehearsed| with(rehearsed, "", "arrivals", None))
        .collect();
    planted.push(answered(refused, json!([{"verdict": "admitted"}])));
    planted.push(with(ended, "/arrivals/1", "violation", None));
    for value in planted {
        assert_ne!(
            complaints_of_at(REHEARSAL, "Rehearsed", &value),
            Ok(Vec::new()),
            "{value}"
        );
    }
    let later =
        json!([{"verdict": "held_back"}, {"status": "running"}, {}, {"reason": "not_open"}]);
    assert_eq!(
        complaints_of_at(REHEARSAL, "Rehearsed", &answered(ended, later)),
        Ok(Vec::new())
    );
}

/// The reader of a given instant and the scenario's schema answer alike over the texts of `at`, and the schema takes a text of a form that names no instant, since a pattern cannot know the calendar.
///
/// Scenario: the scenario with only what it needs is given, as its `at`, each text of graphs' `instants/texts.rs` that is given as an instant, each refused for its form, among them one with a closing line feed, and each refused for the calendar, and is validated against `contracts/schemas/scenario.v1.json`.
///
/// Expected behavior:
/// - each given text is a given instant, and the scenario that holds it passes;
/// - each text refused for its form is none, and the scenario that holds it has a complaint;
/// - each text refused for the calendar is none, and the scenario that holds it passes all the same: the reader refuses it, and the pattern cannot.
#[test]
fn the_reader_and_the_scenario_s_schema_admit_the_same_given_instants() {
    let bare = written(&values::bare_scenario());
    let at = |text: &str| File::Scenario.complaints(&with(&bare, "", "at", Some(json!(text))));
    for (text, _) in GIVEN {
        assert!(text.parse::<GivenInstant>().is_ok(), "{text:?}");
        assert_eq!(at(text), Ok(Vec::new()), "{text:?}");
    }
    for text in GIVEN_REFUSED_FOR_FORM {
        assert!(text.parse::<GivenInstant>().is_err(), "{text:?}");
        assert_ne!(at(text), Ok(Vec::new()), "{text:?}");
    }
    for text in GIVEN_REFUSED_FOR_CALENDAR {
        assert!(text.parse::<GivenInstant>().is_err(), "{text:?}");
        assert_eq!(at(text), Ok(Vec::new()), "{text:?}");
    }
}

/// A finding that a scenario's refusal holds keeps its form: its place in a file whole or not at all, its line and its column each from 1 to 4,294,967,295, and its rule written as a rule's name.
///
/// Scenario: the refusal of a document refused for its findings is given, in its first finding, a place in a file at line and column 1, and at line and column 4,294,967,295; then it is planted with one fault at a time in that finding, each one member away from a value that passes, and validated against the definition `ScenarioRefusal` of `contracts/schemas/rehearsal.v1.json`: `file` alone; the place at the most with no `column`, and at line 4,294,967,296; the place at the least at column 0; no `rule`; and `rule` as `"Not-A-Name"`.
///
/// Expected behavior:
/// - the refusal as it is written has no complaint, and none with its place at the least or at the most;
/// - each planted refusal has a complaint.
#[test]
fn a_finding_that_a_refusal_holds_keeps_its_form() {
    let [_, _, _, document_refused, _, _] = values::refusals().map(|refusal| written(&refusal));
    let (placed, planted) = planted_findings(&document_refused, "/reasons/0/findings/0");

    let complaints = |value: &Value| complaints_of_at(REHEARSAL, "ScenarioRefusal", value);
    assert_eq!(complaints(&document_refused), Ok(Vec::new()));
    for value in placed {
        assert_eq!(complaints(&value), Ok(Vec::new()), "{value}");
    }
    for value in planted {
        assert_ne!(complaints(&value), Ok(Vec::new()), "{value}");
    }
}

/// A scenario's refusal holds at least one thing, each with what its reason needs; a member that another reason states is read past, and so is a reason that the page's items do not name, which a later build may add (scenario §6, versions §2).
///
/// Scenario: the refusals are planted with one fault at a time and validated against the definition `ScenarioRefusal` of `contracts/schemas/rehearsal.v1.json`: a refusal with no thing; a `file_refused` with no `findings`, and with none in them; a `document_refused` with no `findings`, and with none in them; a `payload_refused` with no `violation`; and an `unknown_edge` with no `at`.
///
/// Then a `file_refused` with an `at`, which only other reasons state, and a thing of a reason that the page does not name.
///
/// Expected behavior:
/// - each planted value has a complaint;
/// - the `file_refused` with an `at`, and the thing of a later reason, have none.
#[test]
fn a_refusal_holds_what_each_of_its_reasons_holds() {
    let [file_refused, _, _, document_refused, refusal, _] =
        values::refusals().map(|refusal| written(&refusal));
    let planted = [
        with(&refusal, "", "reasons", Some(json!([]))),
        with(&file_refused, "/reasons/0", "findings", None),
        with(&file_refused, "/reasons/0", "findings", Some(json!([]))),
        with(&document_refused, "/reasons/0", "findings", None),
        with(&document_refused, "/reasons/0", "findings", Some(json!([]))),
        with(&refusal, "/reasons/6", "violation", None),
        with(&refusal, "/reasons/10", "at", None),
    ];
    for value in planted {
        assert_ne!(
            complaints_of_at(REHEARSAL, "ScenarioRefusal", &value),
            Ok(Vec::new()),
            "{value}"
        );
    }
    let at = with(&file_refused, "/reasons/0", "at", Some(json!("/document")));
    let later = with(
        &refusal,
        "/reasons/1",
        "reason",
        Some(json!("document_lost")),
    );
    for value in [at, later] {
        assert_eq!(
            complaints_of_at(REHEARSAL, "ScenarioRefusal", &value),
            Ok(Vec::new()),
            "{value}"
        );
    }
}
