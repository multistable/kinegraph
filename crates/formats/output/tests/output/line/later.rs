// SPDX-License-Identifier: Apache-2.0
//! The line's schema opens every set of words that the page does not call closed, wherever the line reaches it, and keeps closed those that it does (command line §2, §3): a line of a later build of version 1 passes, and a line that no build of version 1 writes fails. The record that a rehearsal carries, which no line holds (command line §8), is held so in the rehearsal's schema. That no set stands closed but those, in this file and in every other of a reply, is held by `protocols::later`.

use kinegraph_output::{NotPassed, ProgramRefusal, Reason, ScenarioRefused};
use serde_json::{Value, json};

use crate::line::readers::{carried, refusal};
use crate::record_values;
use crate::rehearsal_values as values;
use crate::schemas::{complaints_at, complaints_of_at, with};
use crate::values::written;

/// Where the crate writes the schema of the line.
const SCHEMA: &str = "contracts/schemas/line.v1.json";

/// Where the crate writes the schema of what a rehearsal gives.
const REHEARSAL: &str = "contracts/schemas/rehearsal.v1.json";

/// Returns what the rehearsal of the test that ended gives, with its record, as it is written.
fn ended() -> Value {
    let [ended, _, _] = values::rehearsals();
    written(&ended)
}

/// Returns the complaints of the definition `Rehearsed` of the rehearsal's schema about `rehearsed`.
fn of_rehearsal(rehearsed: &Value) -> Result<Vec<String>, String> {
    complaints_of_at(REHEARSAL, "Rehearsed", rehearsed)
}

/// Returns the details of a deployment refused at `stage` for one reason that this build does not know, about `workflows`.
fn about(stage: &str, workflows: &[&str]) -> Value {
    json!({"stage": stage, "reasons": [{"reason": "later_reason", "workflows": workflows}]})
}

/// What a later build of version 1 writes passes its schema where the record that a rehearsal carries, or a carried deployment's refusal in a line, holds a word that this build does not write: no page calls these sets closed, and a record and a deployment's refusal grow with what first writes a new word (record §2, deployments §8, versions §2).
///
/// Scenario: an ended rehearsal with its record, judged by the definition `Rehearsed` of the rehearsal's schema, is given, one at a time, a run of the edition 2, of the status `pending`, written by `runner`, with a timer open named `sleep`, and with an `approval` open, which holds what every entry that is open holds, its `node`, `tag` and `key`; and a firing of the phase `held`. A line that carries a `deployment_refused` problem is given the stage `later`, then a reason `name_lost`, then a reason of the stage `together` that this build does not know, about no workflow, and one of the stage `alone`, about two: no page holds every reason of a stage to how many workflows this build's reasons name (API §7.2).
///
/// Expected behavior:
/// - the rehearsal and the line as this build writes them pass;
/// - each later rehearsal and each later line passes.
#[test]
fn a_later_record_and_a_later_deployment_refusal_pass_the_schema() {
    let rehearsed = ended();
    let record = "/record";
    let run = format!("{record}/run");
    let mut timer = written(&record_values::running_run())["open"][1].clone();
    timer["name"] = json!("sleep");
    let approval = json!({"open": "approval", "node": "approve", "tag": "t1", "key": "k1"});
    let deployment = carried(Reason::DeploymentRefused);

    let later_rehearsals = [
        with(&rehearsed, &run, "edition", Some(json!(2))),
        with(&rehearsed, &run, "status", Some(json!("pending"))),
        with(&rehearsed, &run, "written_by", Some(json!("runner"))),
        with(&rehearsed, &run, "open", Some(json!([timer]))),
        with(&rehearsed, &run, "open", Some(json!([approval]))),
        with(
            &rehearsed,
            &format!("{record}/firings/0"),
            "phase",
            Some(json!("held")),
        ),
    ];
    let later = [
        with(&deployment, "/error/details", "stage", Some(json!("later"))),
        with(
            &deployment,
            "/error/details/reasons/0",
            "reason",
            Some(json!("name_lost")),
        ),
        with(
            &deployment,
            "/error",
            "details",
            Some(about("together", &[])),
        ),
        with(
            &deployment,
            "/error",
            "details",
            Some(about("alone", &["refund", "remind"])),
        ),
    ];

    assert_eq!(of_rehearsal(&rehearsed), Ok(Vec::new()));
    assert_eq!(complaints_at(SCHEMA, &deployment), Ok(Vec::new()));
    for rehearsed in later_rehearsals {
        assert_eq!(of_rehearsal(&rehearsed), Ok(Vec::new()), "{rehearsed}");
    }
    for line in later {
        assert_eq!(complaints_at(SCHEMA, &line), Ok(Vec::new()), "{line}");
    }
}

/// A later line, and a later rehearsal, still hold what no build of version 1 leaves out: the tag of each sum that their schemas open, and what every case of a sum holds, so a deployment's refusal of any stage holds a reason (deployments §3), which its type states of every stage and what is open names its node; and an edition is a whole number from 1. A later stage with one reason of any form passes.
///
/// Scenario: an ended rehearsal with its record, judged by the definition `Rehearsed` of the rehearsal's schema, has, one at a time, the `status` of its run taken out, the `phase` of a firing taken out, an entry `approval` open with no `node`, an edition -1, and an edition 0. A line that carries a `deployment_refused` problem has its `stage` taken out, and its `reasons` empty; and is given the stage `later` with no `reasons`, with `reasons` empty, and with one reason that this build does not know.
///
/// Expected behavior:
/// - each rehearsal and each line that leaves something out, or holds an edition of -1 or of 0, fails;
/// - the later stage with one reason passes.
#[test]
fn a_later_line_still_holds_its_tags_and_what_every_case_holds() {
    let rehearsed = ended();
    let record = "/record";
    let run = format!("{record}/run");
    let deployment = carried(Reason::DeploymentRefused);
    let later = with(&deployment, "/error/details", "stage", Some(json!("later")));
    let unnamed = json!({"open": "approval", "tag": "t1", "key": "k1"});

    let refused_rehearsals = [
        with(&rehearsed, &run, "status", None),
        with(&rehearsed, &format!("{record}/firings/0"), "phase", None),
        with(&rehearsed, &run, "open", Some(json!([unnamed]))),
        with(&rehearsed, &run, "edition", Some(json!(-1))),
        with(&rehearsed, &run, "edition", Some(json!(0))),
    ];
    let refused = [
        with(&deployment, "/error/details", "stage", None),
        with(&deployment, "/error/details", "reasons", Some(json!([]))),
        with(&later, "/error/details", "reasons", None),
        with(&later, "/error/details", "reasons", Some(json!([]))),
    ];

    for rehearsed in refused_rehearsals {
        assert_ne!(of_rehearsal(&rehearsed), Ok(Vec::new()), "{rehearsed}");
    }
    for line in refused {
        assert_ne!(complaints_at(SCHEMA, &line), Ok(Vec::new()), "{line}");
    }
    let one = with(
        &later,
        "/error/details",
        "reasons",
        Some(json!([{"later": 1}])),
    );
    assert_eq!(complaints_at(SCHEMA, &one), Ok(Vec::new()), "{one}");
}

/// A line of a rehearsal that a later build of version 1 writes passes the schema, since scenario §6 names what this build does not write yet and does not call these sets closed: a rehearsal that stopped as `waiting`, with a record that holds a run, a refusal of a scenario for a reason that this build does not know, and a difference of an entry of `receipts`, which a later build writes with its first message edge. A difference is told apart by its `at`, so one of this build's expectations that is not in form is still refused.
///
/// Scenario: a line of `not_passed` is given a scenario, by its file, that stopped as `waiting`; a line of `scenario_refused` is given a scenario, by its file, refused as `scenario_too_large`, with a key of its own; a difference of `/expect/receipts/0` with a `found` and one with none, a difference of `/expect/status` whose `expected` is a number, one of `/expect/tokens/0` whose `expected` is a text, and two whose `at` is no JSON Pointer, a plain text and one with the escape `~2`, are judged by the definition `Difference` of the line's schema.
///
/// Expected behavior:
/// - each line passes, and so does each difference of `receipts`;
/// - the differences of `status` and of `tokens` that are not in form fail, and so do those whose `at` is no pointer.
#[test]
fn a_later_rehearsal_passes_the_schema() {
    let not_passed = refusal(&ProgramRefusal::NotPassed(NotPassed {
        passed: 0,
        not_passed: 1,
        scenarios: Vec::new(),
    }));
    let scenario_refused = refusal(&ProgramRefusal::ScenarioRefused(ScenarioRefused {
        count: 1,
        scenarios: Vec::new(),
    }));
    let file = "/srv/flows/s.scenario.json";
    let waiting = json!([{"stopped": "waiting", "file": file, "scenario": "s", "differences": []}]);
    let too_large =
        json!([{"file": file, "reasons": [{"reason": "scenario_too_large", "bytes": 1_048_577}]}]);
    let receipts = json!({
        "at": "/expect/receipts/0",
        "expected": {"edge": "tell_desk", "receipt": "delivered"},
        "found": "dropped",
    });

    let later = [
        with(&not_passed, "/error/details", "scenarios", Some(waiting)),
        with(
            &scenario_refused,
            "/error/details",
            "scenarios",
            Some(too_large),
        ),
    ];

    let none_found = with(&receipts, "", "found", None);
    let status = json!({"at": "/expect/status", "expected": 1, "found": "failed"});
    let token = json!({"at": "/expect/tokens/0", "expected": "refund"});
    let no_pointer = json!({"at": "no pointer at all", "expected": 1});
    let bad_escape = json!({"at": "/expect/x~2", "expected": 1});

    for line in later {
        assert_eq!(complaints_at(SCHEMA, &line), Ok(Vec::new()), "{line}");
    }
    for difference in [receipts, none_found] {
        let complaints = complaints_of_at(SCHEMA, "Difference", &difference);
        assert_eq!(complaints, Ok(Vec::new()), "{difference}");
    }
    for difference in [status, token, no_pointer, bad_escape] {
        let complaints = complaints_of_at(SCHEMA, "Difference", &difference);
        assert_ne!(complaints, Ok(Vec::new()), "{difference}");
    }
}

/// What the page calls closed stays closed in the line's schema: a code, a value of `answers`, the code that a reason of this build's table has, and the line's version (command line §3 items 3 and 4).
///
/// Scenario: a line that carries a `forbidden` problem is given, one at a time, an eighth code `teapot`, a third value of `answers` `nobody`, another of the seven codes than its reason's, and `format_version` 2; then the same line with a reason `later_reason`, which this build does not know, is given the eighth code and the third value of `answers`, since only such a reason leaves the code and `answers` to their closed sets.
///
/// Expected behavior:
/// - the line as it is written passes, and so does the one of a later reason;
/// - each planted line fails.
#[test]
fn what_the_page_calls_closed_stays_closed() {
    let line = carried(Reason::Forbidden);
    let other = if line["error"]["code"] == "refused" {
        "generic"
    } else {
        "refused"
    };
    let later = with(&line, "/error", "reason", Some(json!("later_reason")));

    let planted = [
        with(&line, "/error", "code", Some(json!("teapot"))),
        with(&line, "/error", "answers", Some(json!("nobody"))),
        with(&line, "/error", "code", Some(json!(other))),
        with(&line, "", "format_version", Some(json!(2))),
        with(&later, "/error", "code", Some(json!("teapot"))),
        with(&later, "/error", "answers", Some(json!("nobody"))),
    ];

    assert_eq!(complaints_at(SCHEMA, &line), Ok(Vec::new()));
    assert_eq!(complaints_at(SCHEMA, &later), Ok(Vec::new()));
    for line in planted {
        assert_ne!(complaints_at(SCHEMA, &line), Ok(Vec::new()), "{line}");
    }
}
