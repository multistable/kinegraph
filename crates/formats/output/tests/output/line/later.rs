// SPDX-License-Identifier: Apache-2.0
//! The line's schema opens every set of words that the page does not call closed, wherever the line reaches it, and keeps closed those that it does (command line §2, §3): a line of a later build of version 1 passes, and a line that no build of version 1 writes fails. The rule is held from the committed file, not from a list of the sets.

use kinegraph_output::{NotPassed, ProgramRefusal, Reason, ScenarioRefused};
use serde_json::{Value, json};

use crate::line::readers::{carried, refusal};
use crate::record_values;
use crate::rehearsal_values as values;
use crate::schemas::{complaints_at, complaints_of_at, schema_at, with};
use crate::worker_values::written;

/// Where the crate writes the schema of the line.
const SCHEMA: &str = "contracts/schemas/line.v1.json";

/// The definitions of the line's schema that the page calls closed: the seven codes and the two values of `answers` (command line §2, §3 item 4).
const CLOSED: [&str; 2] = ["Code", "Answers"];

/// The description of the case that the line's schema adds to a sum with no tag, for what a later build adds.
const LATER: &str =
    "Of a case that a later build of version 1 adds: the members that every case holds.";

/// Returns a line of `not_passed` that carries the rehearsal of the test that ended, with its record.
fn not_passed() -> Value {
    let [ended, _, _] = values::rehearsals();
    refusal(&ProgramRefusal::NotPassed(NotPassed {
        passed: 0,
        not_passed: 1,
        scenarios: vec![ended],
    }))
}

/// Returns the details of a deployment refused at `stage` for one reason that this build does not know, about `workflows`.
fn about(stage: &str, workflows: &[&str]) -> Value {
    json!({"stage": stage, "reasons": [{"reason": "later_reason", "workflows": workflows}]})
}

/// A line of a later build of version 1 passes the schema where the record that a rehearsal carries, or a carried deployment's refusal, holds a word that this build does not write: no page calls these sets closed, and a record and a deployment's refusal grow with what first writes a new word (record §2, deployments §8, versions §2).
///
/// Scenario: a line of `not_passed` that carries an ended rehearsal with its record is given, one at a time, a run of the edition 2, of the status `pending`, written by `runner`, with a timer open named `sleep`, and with an `approval` open, which holds what every entry that is open holds, its `node`, `tag` and `key`; and a firing of the phase `held`. A line that carries a `deployment_refused` problem is given the stage `later`, then a reason `name_lost`, then a reason of the stage `together` that this build does not know, about no workflow, and one of the stage `alone`, about two: no page holds every reason of a stage to how many workflows this build's reasons name (API §7.2).
///
/// Expected behavior:
/// - the line as this build writes it passes;
/// - each later line passes.
#[test]
fn a_later_record_and_a_later_deployment_refusal_pass_the_schema() {
    let line = not_passed();
    let record = "/error/details/scenarios/0/record";
    let run = format!("{record}/run");
    let mut timer = written(&record_values::running_run())["open"][1].clone();
    timer["name"] = json!("sleep");
    let approval = json!({"open": "approval", "node": "approve", "tag": "t1", "key": "k1"});
    let deployment = carried(Reason::DeploymentRefused);

    let later = [
        with(&line, &run, "edition", Some(json!(2))),
        with(&line, &run, "status", Some(json!("pending"))),
        with(&line, &run, "written_by", Some(json!("runner"))),
        with(&line, &run, "open", Some(json!([timer]))),
        with(&line, &run, "open", Some(json!([approval]))),
        with(
            &line,
            &format!("{record}/firings/0"),
            "phase",
            Some(json!("held")),
        ),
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

    assert_eq!(complaints_at(SCHEMA, &line), Ok(Vec::new()));
    for line in later {
        assert_eq!(complaints_at(SCHEMA, &line), Ok(Vec::new()), "{line}");
    }
}

/// A later line still holds what no build of version 1 leaves out: the tag of each sum that the line's schema opens, and what every case of a sum holds, so a deployment's refusal of any stage holds a reason (deployments §3), which its type states of every stage and what is open names its node; and an edition is a whole number, never below 0. A later stage with one reason of any form passes.
///
/// Scenario: a line of `not_passed` that carries an ended rehearsal with its record has, one at a time, the `status` of its run taken out, the `phase` of a firing taken out, an entry `approval` open with no `node`, and an edition -1. A line that carries a `deployment_refused` problem has its `stage` taken out, and its `reasons` empty; and is given the stage `later` with no `reasons`, with `reasons` empty, and with one reason that this build does not know.
///
/// Expected behavior:
/// - each line that leaves something out, or holds an edition below 0, fails;
/// - the later stage with one reason passes.
#[test]
fn a_later_line_still_holds_its_tags_and_what_every_case_holds() {
    let line = not_passed();
    let record = "/error/details/scenarios/0/record";
    let run = format!("{record}/run");
    let deployment = carried(Reason::DeploymentRefused);
    let later = with(&deployment, "/error/details", "stage", Some(json!("later")));
    let unnamed = json!({"open": "approval", "tag": "t1", "key": "k1"});

    let refused = [
        with(&line, &run, "status", None),
        with(&line, &format!("{record}/firings/0"), "phase", None),
        with(&line, &run, "open", Some(json!([unnamed]))),
        with(&line, &run, "edition", Some(json!(-1))),
        with(&deployment, "/error/details", "stage", None),
        with(&deployment, "/error/details", "reasons", Some(json!([]))),
        with(&later, "/error/details", "reasons", None),
        with(&later, "/error/details", "reasons", Some(json!([]))),
    ];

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

/// A line of a rehearsal that a later build of version 1 writes passes the schema, since scenario §6 names what this build does not write yet and does not call these sets closed: a rehearsal that stopped as `waiting`, with a record that holds a run, a refusal of a scenario for a reason that this build does not know, and a difference of an entry of `receipts`.
///
/// Scenario: a line of `not_passed` is given a scenario that stopped as `waiting`, with the record of the ended rehearsal of the test; a line of `scenario_refused` is given a scenario refused as `scenario_too_large`, with a key of its own; and a difference of `/expect/receipts/0` is judged by the definition `Difference` of the line's schema.
///
/// Expected behavior:
/// - each passes.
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
    let [ended, _, _] = values::rehearsals().map(|rehearsed| written(&rehearsed));
    let waiting = json!([{"stopped": "waiting", "scenario": "s", "record": ended["record"], "differences": []}]);
    let too_large = json!([{"reasons": [{"reason": "scenario_too_large", "bytes": 1_048_577}]}]);
    let receipts = json!({
        "at": "/expect/receipts/0",
        "expected": {"edge": "e", "receipt": "delivered"},
        "found": "refused",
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

    for line in later {
        assert_eq!(complaints_at(SCHEMA, &line), Ok(Vec::new()), "{line}");
    }
    assert_eq!(
        complaints_of_at(SCHEMA, "Difference", &receipts),
        Ok(Vec::new())
    );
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

/// Returns whether `schema` states a set closed: an `enum` of words, a `oneOf` or an `anyOf` whose cases are each one word, a sum whose cases each state one member as one text, or a sum of objects with no such member that has no case of what a later build adds. A sum whose cases state a member as a constant of another form, as `ok` is `true` or `false`, closes no set of words.
fn shut(schema: &Value) -> bool {
    let word = |value: &Value| value.is_string() || value.is_u64();
    let listed =
        (schema.get("enum").and_then(Value::as_array)).is_some_and(|words| words.iter().all(word));
    let Some(cases) =
        (schema.get("oneOf").or_else(|| schema.get("anyOf"))).and_then(Value::as_array)
    else {
        return listed;
    };
    let words = cases.iter().all(|case| case.get("const").is_some_and(word));
    let objects = cases
        .iter()
        .all(|case| case.get("properties").is_some_and(Value::is_object));
    let members = (cases.first())
        .and_then(|case| case.get("properties"))
        .and_then(Value::as_object)
        .map_or_default(|members| members.keys().cloned().collect::<Vec<_>>());
    let constant = |test: fn(&Value) -> bool| {
        members.iter().any(|name| {
            (cases.iter())
                .all(|case| (case.pointer(&format!("/properties/{name}/const"))).is_some_and(test))
        })
    };
    let tagged = objects && constant(Value::is_string);
    let later = cases
        .iter()
        .any(|case| case.get("description") == Some(&json!(LATER)));
    let untagged = objects && cases.len() > 1 && !constant(|_| true) && !later;
    listed || words || tagged || untagged
}

/// Returns the pointer of each schema, from `at` down, that states a set closed, the definitions that the page calls closed left out.
fn closed(schema: &Value, at: &str) -> Vec<String> {
    match schema {
        Value::Object(object) => {
            if CLOSED.iter().any(|name| at == format!("/$defs/{name}")) {
                return Vec::new();
            }
            let mut found: Vec<String> = Vec::new();
            if shut(schema) {
                found.push(at.to_owned());
            }
            for (key, value) in object {
                found.extend(closed(value, &format!("{at}/{key}")));
            }
            found
        }
        Value::Array(items) => (items.iter().enumerate())
            .flat_map(|(index, item)| closed(item, &format!("{at}/{index}")))
            .collect(),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => Vec::new(),
    }
}

/// No set of words stands closed in the committed line's schema but those that the page calls closed: every other set is a text or a whole number with its words as examples, every sum under a tag takes a tag that this build does not know, and every sum with no tag takes the case of a later build.
///
/// Scenario: the committed `contracts/schemas/line.v1.json` is walked; then the same schema is planted, one at a time, with an edition stated `{"enum": [1]}`, a status stated as a `oneOf` of two words, a sum of two objects under the tag `open`, and a sum of two objects with no tag and no later case.
///
/// Expected behavior:
/// - no schema of the committed file states a set closed, and the codes and `answers` are each a `oneOf` of their words, seven and two;
/// - each planted schema is found where it was planted, and nothing else.
#[test]
fn no_set_of_words_stands_closed_but_those_that_the_page_closes() {
    let schema = schema_at(SCHEMA).unwrap();
    let job = json!({"properties": {"open": {"const": "job"}, "node": {"type": "string"}}});
    let timer = json!({"properties": {"open": {"const": "timer"}, "name": {"type": "string"}}});
    let plants = [
        json!({"enum": [1]}),
        json!({"oneOf": [{"const": "running"}, {"const": "failed"}]}),
        json!({"anyOf": [job, timer]}),
        json!({"oneOf": [{"properties": {"at": {}}}, {"properties": {"found": {}}}]}),
    ];

    assert_eq!(closed(&schema, ""), Vec::<String>::new());
    let count = |name: &str| {
        schema
            .pointer(&format!("/$defs/{name}/oneOf"))
            .and_then(Value::as_array)
            .map(Vec::len)
    };
    assert_eq!((count("Code"), count("Answers")), (Some(7), Some(2)));
    for plant in plants {
        let planted = with(&schema, "/$defs", "Planted", Some(plant));
        assert_eq!(closed(&planted, ""), ["/$defs/Planted"], "{planted:#}");
    }
}
