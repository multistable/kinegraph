// SPDX-License-Identifier: Apache-2.0
//! `start` judges a start by name in the order of starts §2, keeps what passes whole with its record's first write and hands it to the runner; a start whose key names a run is answered with it (starts §3); and a refused start keeps nothing.

use std::time::Duration;

use access::Space;
use kinegraph_runs::{RunId, StartStep, StartVerdict};
use kinegraph_starting::NotStarted;
use log::Level;
use serde_json::{Value, json};
use uuid::{Uuid, Version};

use crate::kept_texts::{document, kept};
use crate::said::{listen, said_with};
use crate::{AT, PRINCIPAL, Server, instant, shop};

/// Returns the whole milliseconds since the Unix epoch that the time of the run's id `run`, a UUID of version 7 written in lower case, counts.
fn milliseconds_of(run: &RunId) -> u64 {
    let uuid = Uuid::parse_str(&run.0).unwrap();
    assert_eq!(uuid.get_version(), Some(Version::SortRand), "{run:?}");
    assert_eq!(run.0, uuid.hyphenated().to_string(), "{run:?}");
    let (seconds, nanoseconds) = uuid.get_timestamp().unwrap().to_unix();
    seconds * 1_000 + u64::from(nanoseconds / 1_000_000)
}

/// A start by name makes a run whose id is a UUID of version 7 of the instant that the clock gives, keeps it whole with the record's first write at that instant, and hands it to the runner (starts §2; record §1, §2.1).
///
/// Scenario: in `shop`, where `orders` is live, `orders` is started with a key, a label and an event, by the principal `ci-bot`; then, the clock moved on by a second, again with no key, no label and no event.
///
/// Expected behavior:
/// - each is `started`, with a run's id that is a UUID of version 7 written in lower case, whose time is the clock's instant, to the millisecond;
/// - the runner is asked to carry out each run in `shop`, once, in turn;
/// - the first run's record is numbered 1, `pending`, of `orders`' live revision, started by `ci-bot` at the clock's instant through the trigger `start`, with its key, its label and the event as its input;
/// - the second's is started at the later instant, with no key and no labels, each left out, and an empty object as its input.
#[test]
fn a_start_by_name_is_kept_with_its_record_at_the_clock_s_instant_and_handed_to_the_runner() {
    let (server, orders) = Server::shop();
    let first = (server.start(
        &shop(),
        json!({"workflow": "orders", "key": "order-7", "labels": {"team": "billing"}, "event": {"cents": 10}}),
    ))
    .unwrap();
    let later = instant(AT).later_by(Duration::from_secs(1));
    server.clock.move_to(later);
    let second = server
        .start(&shop(), json!({"workflow": "orders"}))
        .unwrap();

    assert_eq!(
        (first.verdict, second.verdict),
        (StartVerdict::Started, StartVerdict::Started)
    );
    assert_eq!(milliseconds_of(&first.run), instant(AT).unix_milliseconds());
    assert_eq!(milliseconds_of(&second.run), later.unix_milliseconds());
    assert_eq!(
        server.runner.carried(),
        [(shop(), first.run.clone()), (shop(), second.run.clone())]
    );
    let record = server.read_now(&shop(), json!({"run": first.run})).unwrap();
    assert_eq!(record["number"], json!(1));
    assert_eq!(
        record["run"],
        json!({
            "run": first.run,
            "workflow": "orders",
            "revision": orders.digest,
            "status": "pending",
            "written_by": "machine",
            "trigger": "start",
            "started_by": PRINCIPAL,
            "key": "order-7",
            "labels": {"team": "billing"},
            "input": {"cents": 10},
            "started_at": AT,
            "open": [],
            "changed": 1
        })
    );
    let record = server
        .read_now(&shop(), json!({"run": second.run}))
        .unwrap();
    let run = &record["run"];
    assert_eq!(
        (
            &run["started_at"],
            &run["key"],
            &run["labels"],
            &run["input"]
        ),
        (
            &json!(later.to_string()),
            &Value::Null,
            &Value::Null,
            &json!({})
        )
    );
}

/// A start whose key names a run of its workflow in its space is answered with that run, `duplicate`, and makes none; a start with no key makes a run each time (starts §3).
///
/// Scenario: in `shop`, `orders` is started twice with the key `order-7`, once with `order-8` and twice with no key.
///
/// Expected behavior:
/// - the second start with `order-7` is `duplicate`, with the first's run, and is answered before anything is kept, from what the key names;
/// - each other start is `started`, each with a run of its own, and the runner is asked to carry out those four alone.
#[test]
fn a_start_whose_key_names_a_run_is_answered_with_that_run_and_makes_none() {
    let (server, _) = Server::shop();
    let keyed = |key: &str| server.start(&shop(), json!({"workflow": "orders", "key": key}));
    let first = keyed("order-7").unwrap();
    let again = keyed("order-7").unwrap();
    let other = keyed("order-8").unwrap();
    let unkeyed = [server.started(), server.started()];

    assert_eq!(again.verdict, StartVerdict::Duplicate);
    assert_eq!(again.run, first.run);
    assert_eq!(server.runs.calls.counted()["start"], 4);
    let made = [&first.run, &other.run, &unkeyed[0], &unkeyed[1]];
    assert_eq!(
        server.runner.carried(),
        made.map(|run| (shop(), run.clone()))
    );
    assert_eq!(
        (made.iter())
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        4
    );
}

/// A start whose key no run was found by, and that another start with that key was kept before as it is kept, is answered with the other's run, `duplicate`, and is not carried out (starts §3).
///
/// Scenario: in `shop`, `orders` is started with the key `order-7`; then what keeps the runs finds no run by a key, as where another start with the key was kept between the look and the keep, and `orders` is started again with `order-7`.
///
/// Expected behavior:
/// - the second is `duplicate`, with the first's run;
/// - the runner is asked to carry out the first run alone.
#[test]
fn a_start_whose_key_is_kept_first_by_another_is_answered_with_that_run() {
    let (server, _) = Server::shop();
    let body = json!({"workflow": "orders", "key": "order-7"});
    let first = server.start(&shop(), body.clone()).unwrap();
    server.runs.plant(crate::planted::RunsFault::KeyUnfound);
    let again = server.start(&shop(), body).unwrap();

    assert_eq!(again.verdict, StartVerdict::Duplicate);
    assert_eq!(again.run, first.run);
    assert_eq!(server.runner.carried(), [(shop(), first.run)]);
}

/// A start of a workflow with no live revision in the space is refused at `workflow`, with no violation, and keeps nothing (starts §2).
///
/// Scenario: in `shop`, where `orders` alone is live, `refunds` is started; and `orders` is started in `depot`, where nothing is live.
///
/// Expected behavior:
/// - each is refused at `workflow`, with no violation;
/// - nothing is handed to what keeps the runs, nor to the runner.
#[test]
fn a_start_of_a_workflow_with_no_live_revision_is_refused_at_workflow() {
    let (server, _) = Server::shop();
    let depot: Space = "depot".parse().unwrap();
    let refused = [
        server.start(&shop(), json!({"workflow": "refunds"})),
        server.start(&depot, json!({"workflow": "orders"})),
    ];

    for refused in refused {
        let Err(NotStarted::Refused(refusal)) = refused else {
            panic!("{refused:?}");
        };
        assert_eq!(
            (refusal.step, refusal.violation),
            (StartStep::Workflow, None)
        );
    }
    assert_eq!(server.runs.calls.counted().get("start"), None);
    assert_eq!(server.runner.carried(), []);
}

/// A start that the machine refuses by the live revision's graph is refused at the step that the machine names, with its violation, and keeps nothing (starts §2).
///
/// Scenario: in `shop`, `orders` is live with a trigger whose `event_schema` takes an object whose `cents` is an integer; it is started with `{"cents": "ten"}`, and with a trigger that the workflow does not have.
///
/// Expected behavior:
/// - the first is refused at `event`, at `/cents`;
/// - the second is refused at `workflow`, with no violation;
/// - nothing is handed to what keeps the runs, nor to the runner.
#[test]
fn a_start_that_the_machine_refuses_is_refused_at_its_step_and_keeps_nothing() {
    let server = Server::default();
    let mut orders = document("orders", &json!(1));
    orders["nodes"][0]["with"] = json!({"event_schema": {
        "type": "object",
        "properties": {"cents": {"type": "integer"}}
    }});
    let orders = kept("orders", &orders.to_string(), &[]);
    server.deployments.deploy(&shop(), &[orders]);
    let event = server.start(
        &shop(),
        json!({"workflow": "orders", "event": {"cents": "ten"}}),
    );
    let trigger = server.start(&shop(), json!({"workflow": "orders", "trigger": "door"}));

    let Err(NotStarted::Refused(event)) = event else {
        panic!("{event:?}");
    };
    assert_eq!(event.step, StartStep::Event);
    assert_eq!(event.violation.unwrap().at.to_string(), "/cents");
    let Err(NotStarted::Refused(trigger)) = trigger else {
        panic!("{trigger:?}");
    };
    assert_eq!(
        (trigger.step, trigger.violation),
        (StartStep::Workflow, None)
    );
    assert_eq!(server.runs.calls.counted().get("start"), None);
    assert_eq!(server.runner.carried(), []);
}

/// A kept start that the runner does not carry out at once is `started` still, since the runner's own way back carries it out, and the server says so at the level of a warning, with the run's id and its space (local §2, Temporal runner §8).
///
/// Scenario: in `shop`, the runner answers that it did not reach what it carries runs on, and `orders` is started.
///
/// Expected behavior:
/// - it is `started`, and its record is kept, numbered 1;
/// - one line names the run, at the level of a warning, and names `shop`.
#[test]
fn a_kept_start_that_the_runner_does_not_carry_out_at_once_is_started_and_said() {
    listen();
    let (server, _) = Server::shop();
    server.runner.unavailable();
    let run = server.started();

    let record = server.read_now(&shop(), json!({"run": run})).unwrap();
    assert_eq!(record["number"], json!(1));
    let said = said_with(&run.0);
    assert_eq!(said.len(), 1, "{said:?}");
    assert_eq!(said[0].0, Level::Warn);
    assert!(said[0].1.contains("shop"), "{said:?}");
}
