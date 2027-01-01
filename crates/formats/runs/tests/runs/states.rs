// SPDX-License-Identifier: Apache-2.0
//! A run's state, written as a literal and read back from it, and refused where its value is not one that this build writes, a member that it does not know among them.

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;

use graphs::{ErrorType, Name};
use kinegraph_runs::state::TokenId;
use kinegraph_runs::{
    AttemptKey, Edition, Error, Firing, JobKey, OpenJob, OpenTimer, Phase, Reached, RunId,
    SecretRead, State, Status, Tag, Taken, TimerKey, TimerName, Token,
};
use serde_json::{Map, Value, json};

use crate::literals::{ATTEMPT, TIMER, read, written};
use crate::worker::values::JOB;

/// The digest of the revision that the literal names.
const REVISION: &str = "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

/// Returns the firing of `node` under the root tag.
fn root(node: &str) -> Firing {
    Firing {
        node: Name(node.to_owned()),
        tag: Tag("[]".to_owned()),
    }
}

/// Returns a state with a firing in each of the seven phases, a token, two ids taken, an open job and an open timer, or none where a text in it is not read.
fn state() -> Option<State> {
    let declined = Error {
        error_type: ErrorType("shop.declined".to_owned()),
        message: "The card was declined.".to_owned(),
        details: None,
    };
    let main = BTreeSet::from([Name("main".to_owned())]);
    Some(State {
        edition: Edition::One,
        revision: REVISION.parse().ok()?,
        run: RunId("run-1".to_owned()),
        space: "shop".parse().ok()?,
        started_at: "2026-12-21T09:30:00Z".parse().ok()?,
        trigger: Name("on_order".to_owned()),
        input: json!({"order": "A-1"}),
        firings: BTreeMap::from([
            (root("audit"), Reached::Cancelled),
            (root("check"), Reached::Pending),
            (root("notify"), Reached::UpstreamFailed),
            (root("on_order"), Reached::Succeeded { ports: main }),
            (root("on_return"), Reached::Skipped),
            (root("pause"), Reached::Running),
            (root("refund"), Reached::Failed { error: declined }),
        ]),
        tokens: vec![Token {
            id: TokenId::Firing,
            node: Name("on_order".to_owned()),
            port: Name("main".to_owned()),
            tag: Tag("[]".to_owned()),
            payload: json!({"order": "A-1"}),
        }],
        taken: BTreeSet::from([
            Taken::AttemptSettled {
                key: AttemptKey(ATTEMPT.to_owned()),
            },
            Taken::TimerFired {
                key: TimerKey(TIMER.to_owned()),
            },
        ]),
        jobs: BTreeMap::from([(
            JobKey(JOB.to_owned()),
            OpenJob {
                firing: root("refund"),
                attempt: NonZeroU32::new(2)?,
                config: Map::from_iter([
                    ("amount".to_owned(), json!(12.5)),
                    ("token".to_owned(), Value::Null),
                ]),
                secrets: vec![SecretRead::new(
                    "shop-key".parse().ok()?,
                    "/token".parse().ok()?,
                )?],
            },
        )]),
        timers: BTreeMap::from([(
            TimerKey(TIMER.to_owned()),
            OpenTimer {
                name: TimerName::Wait,
                firing: root("pause"),
                set_at: "2026-12-21T09:30:00Z".parse().ok()?,
                at: "2026-12-21T10:30:00.5Z".parse().ok()?,
            },
        )]),
        admitted: BTreeMap::new(),
        messages: Vec::new(),
        status: Status::Running,
    })
}

/// Returns the literal that [`state`] is written as.
fn literal() -> Value {
    let firing = |node: &str, phase: &str| json!({"node": node, "tag": "[]", "phase": phase});
    let succeeded =
        json!({"node": "on_order", "tag": "[]", "phase": "succeeded", "ports": ["main"]});
    let error = json!({"type": "shop.declined", "message": "The card was declined."});
    let failed = json!({"node": "refund", "tag": "[]", "phase": "failed", "error": error});
    json!({
        "edition": 1,
        "revision": REVISION,
        "run": "run-1",
        "space": "shop",
        "started_at": "2026-12-21T09:30:00Z",
        "trigger": "on_order",
        "input": {"order": "A-1"},
        "firings": [
            firing("audit", "cancelled"),
            firing("check", "pending"),
            firing("notify", "upstream_failed"),
            succeeded,
            firing("on_return", "skipped"),
            firing("pause", "running"),
            failed,
        ],
        "tokens": [
            {"id": "firing", "node": "on_order", "port": "main", "tag": "[]", "payload": {"order": "A-1"}}
        ],
        "taken": [
            {"occurrence": "attempt_settled", "key": ATTEMPT},
            {"occurrence": "timer_fired", "key": TIMER}
        ],
        "jobs": [{
            "key": JOB,
            "node": "refund",
            "tag": "[]",
            "attempt": 2,
            "config": {"amount": 12.5, "token": null},
            "secrets": [{"name": "shop-key", "at": "/token"}]
        }],
        "timers": [{
            "key": TIMER,
            "name": "wait",
            "node": "pause",
            "tag": "[]",
            "set_at": "2026-12-21T09:30:00Z",
            "at": "2026-12-21T10:30:00.5Z"
        }],
        "status": "running"
    })
}

/// Returns the literal with the value at `at`, a JSON Pointer, put in place of what it held.
fn with(at: &str, value: Value) -> Value {
    let mut changed = literal();
    if let Some(slot) = changed.pointer_mut(at) {
        *slot = value;
    }
    changed
}

/// A state is written as its literal, and read back from it.
///
/// Scenario: a state with a firing in each of the seven phases, a token, an attempt and a timer whose ids were taken, an open job with a secret's read, and an open timer is written, and its literal is read.
///
/// Expected behavior:
/// - it is written as the literal: each list in the order of its keys, a firing's phase beside its node and tag, a token's id as `firing`, a taken id under `occurrence`, and a job and a timer beside their keys, the timer with the instant at which it was set and the instant that it is set to;
/// - the literal is read back as the state.
#[test]
fn a_state_is_written_as_its_literal_and_read_back_from_it() {
    let state = state();
    assert_eq!(state.as_ref().map(written), Some(literal()));
    assert_eq!(read::<State>(&literal()), state);
}

/// What a firing has reached is written under `phase` as the phase that it names.
///
/// Scenario: the seven firings of the literal are read, and each is asked for its phase.
///
/// Expected behavior:
/// - each phase is written as the member `phase` of its firing, and the seven are the seven phases.
#[test]
fn what_a_firing_has_reached_names_its_phase() {
    let reached: Vec<Reached> = (state().into_iter())
        .flat_map(|state| state.firings.into_values())
        .collect();
    let phases: BTreeSet<String> = (reached.iter())
        .map(|reached| written(&reached.phase()).to_string())
        .collect();
    assert_eq!(phases.len(), Phase::ALL.len());
    for reached in &reached {
        assert_eq!(written(reached)["phase"], written(&reached.phase()));
    }
}

/// A state whose member is not written so is refused.
///
/// Scenario: the literal is read with one member changed in each of the ways below.
///
/// Expected behavior:
/// - an edition that the build does not carry, a revision that is no digest and a status of the record's are refused;
/// - a phase that the build does not know, a failed firing with no error and active ports out of order or named twice are refused;
/// - a token's id of a case that the build does not know is refused;
/// - an attempt numbered 0, and a timer's name that the build does not know, are refused;
/// - a whole-number member written otherwise, an attempt's number with a fraction and an edition with an exponent, is refused.
#[test]
fn a_state_that_is_not_written_so_is_refused() {
    for (case, refused) in [
        ("an edition of 2", with("/edition", json!(2))),
        (
            "a revision that is no digest",
            with("/revision", json!("sha256:0")),
        ),
        (
            "a status of the record's",
            with("/status", json!("terminated")),
        ),
        (
            "a phase that the build does not know",
            with("/firings/0/phase", json!("terminated")),
        ),
        (
            "a failed firing with no error",
            with("/firings/1/phase", json!("failed")),
        ),
        (
            "active ports out of order",
            with("/firings/3/ports", json!(["main", "a"])),
        ),
        (
            "an active port named twice",
            with("/firings/3/ports", json!(["main", "main"])),
        ),
        (
            "a token's id that the build does not know",
            with("/tokens/0/id", json!("arrival")),
        ),
        ("an attempt numbered 0", with("/jobs/0/attempt", json!(0))),
        (
            "an attempt's number written with a fraction",
            with("/jobs/0/attempt", json!(1.0)),
        ),
        (
            "an edition written with an exponent",
            with(
                "/edition",
                serde_json::from_str("1e0").expect("an exponent is JSON"),
            ),
        ),
        (
            "a timer's name that the build does not know",
            with("/timers/0/name", json!("hold")),
        ),
    ] {
        assert_eq!(read::<State>(&refused), None, "{case}");
    }
}

/// A state whose list held by a key is out of order, or names a key twice, is refused, at the place where what it writes back first differs.
///
/// Scenario: the literal is read with each list that is held by a key put out of order, and with a key named twice in it, with equal members and with unequal ones.
///
/// Expected behavior:
/// - out of order, each is refused, in the first entry that differs, at the first member that differs in the order of the members' names: a firing's node or tag, a taken id's key though its order goes by kind first, a job's or a timer's key;
/// - a key named twice with equal members is refused at the second entry's place, which nothing is written back at;
/// - a key named twice with unequal members is refused at the first member that differs from the last, which is what is read: a job's attempt, a timer's instant.
#[test]
fn a_list_out_of_order_or_with_a_key_twice_is_refused() {
    let firing = |node: &str, tag: &str| json!({"node": node, "tag": tag, "phase": "pending"});
    let attempt = json!({"occurrence": "attempt_settled", "key": ATTEMPT});
    let timer = json!({"occurrence": "timer_fired", "key": TIMER});
    let job = |key: &str, attempt: u32| json!({"key": key, "node": "refund", "tag": "[]", "attempt": attempt, "config": {}, "secrets": []});
    let open = |key: &str, at: &str| json!({"key": key, "name": "wait", "node": "pause", "tag": "[]", "set_at": "2026-12-21T09:30:00Z", "at": at});
    let (early, late) = ("2026-12-21T09:31:00Z", "2026-12-21T09:32:00Z");
    for (case, refused, place) in [
        (
            "firings out of the order of their nodes: the first's node differs",
            with("/firings", json!([firing("b", "[]"), firing("a", "[]")])),
            "/firings/0/node",
        ),
        (
            "firings of one node out of the order of their tags: the first's tag differs",
            with(
                "/firings",
                json!([firing("a", "[\"b\"]"), firing("a", "[\"a\"]")]),
            ),
            "/firings/0/tag",
        ),
        (
            "a firing named twice, alike: one is written back, so the second's place differs",
            with("/firings", json!([firing("a", "[]"), firing("a", "[]")])),
            "/firings/1",
        ),
        (
            "taken ids out of order: the first's key differs",
            with("/taken", json!([timer, attempt])),
            "/taken/0/key",
        ),
        (
            "an id taken twice: one is written back, so the second's place differs",
            with("/taken", json!([attempt, attempt])),
            "/taken/1",
        ),
        (
            "jobs out of the order of their keys: the first's key differs",
            with("/jobs", json!([job("b", 1), job("a", 1)])),
            "/jobs/0/key",
        ),
        (
            "a job's key named twice, unlike: the last is read, so the first's attempt differs",
            with("/jobs", json!([job("a", 1), job("a", 2)])),
            "/jobs/0/attempt",
        ),
        (
            "timers out of the order of their keys: the first's key differs",
            with("/timers", json!([open("b", early), open("a", early)])),
            "/timers/0/key",
        ),
        (
            "a timer's key named twice, unlike: the last is read, so the first's instant differs",
            with("/timers", json!([open("a", early), open("a", late)])),
            "/timers/0/at",
        ),
    ] {
        let read = serde_json::from_value::<State>(refused).map_err(|refusal| refusal.to_string());
        assert_eq!(read, Err(differs_at(place)), "{case}");
    }
}

/// Returns the refusal of a state that differs first at `place`, with the place written as a JSON text.
fn differs_at(place: &str) -> String {
    format!(
        "a state that this build does not write so: it differs first at the pointer {}",
        Value::String(place.to_owned())
    )
}

/// A state is read only where its value is one that this build writes, and the refusal names the place of the first difference.
///
/// Scenario: the literal is read with a member `note` added at each depth, at the top, to a firing, to the token, to a taken id, to the job, to the timer and to the error of the failed firing; with a member whose name holds a quote, a slash and a tilde, at the top; with an error added to a pending firing; and written as the list of its members' values, in their order.
///
/// Expected behavior:
/// - each is refused, and the refusal names the place of the first difference as a pointer written as a JSON text, so that a quote in a member's name is escaped, and the whole state for the list.
#[test]
fn a_state_is_read_only_where_this_build_writes_its_value() {
    let refusal = |value: Value| {
        serde_json::from_value::<State>(value).map_err(|refusal| refusal.to_string())
    };
    let mut cases: Vec<(Value, &str)> = [
        ("", "/note"),
        ("/firings/3", "/firings/3/note"),
        ("/tokens/0", "/tokens/0/note"),
        ("/taken/1", "/taken/1/note"),
        ("/jobs/0", "/jobs/0/note"),
        ("/timers/0", "/timers/0/note"),
        ("/firings/6/error", "/firings/6/error/note"),
    ]
    .into_iter()
    .map(|(at, place)| {
        let mut noted = literal();
        if let Some(Value::Object(members)) = noted.pointer_mut(at) {
            members.insert(
                "note".to_owned(),
                json!("a member that the build does not know"),
            );
        }
        (noted, place)
    })
    .collect();
    let mut pending = literal();
    if let Some(Value::Object(check)) = pending.pointer_mut("/firings/1") {
        check.insert(
            "error".to_owned(),
            json!({"type": "shop.declined", "message": "No."}),
        );
    }
    cases.push((pending, "/firings/1/error"));
    let mut quoted = literal();
    if let Value::Object(members) = &mut quoted {
        members.insert("a\"b/c~d".to_owned(), json!(1));
    }
    cases.push((quoted, "/a\"b~1c~0d"));
    let whole = literal();
    let members = [
        "edition",
        "revision",
        "run",
        "space",
        "started_at",
        "trigger",
        "input",
        "firings",
        "tokens",
        "taken",
        "jobs",
        "timers",
        "status",
    ]
    .map(|member| whole[member].clone());
    cases.push((Value::Array(members.to_vec()), ""));
    for (value, place) in cases {
        assert_eq!(refusal(value), Err(differs_at(place)), "{place}");
    }
}

/// The value of a state is judged and not its text: the order of members, white space, how a text is spelled and how a number inside a payload is spelled are not judged, and a member named twice is read as its last.
///
/// Scenario: the literal, with a number `12.5` in its input, is written as text with the members of every object in the reverse order and on lines of their own, the input's number spelled `1.25e1`, the status `running` spelled with an escape, `\u0072unning`, and a status `failed` named before it.
///
/// Expected behavior:
/// - it is read as the state of the literal with that input, whose status is the last named.
#[test]
fn a_member_named_twice_is_read_as_its_last() {
    let mut value = literal();
    if let Some(Value::Object(input)) = value.pointer_mut("/input") {
        input.insert("total".to_owned(), json!(12.5));
    }
    let spread = spread(&value, 0)
        .replace("\"total\": 12.5", "\"total\": 1.25e1")
        .replace("\"status\": \"running\"", "\"status\": \"\\u0072unning\"");
    assert!(spread.contains("1.25e1") && spread.contains("\\u0072unning"));
    let text = format!(
        "{{ \"status\": \"failed\",{}",
        spread.trim_start_matches('{')
    );
    let twice = serde_json::from_str::<State>(&text).ok();
    assert_eq!(twice, read::<State>(&value));
    assert_eq!(twice.map(|state| state.status), Some(Status::Running));
}

/// Returns `value` as text with the members of every object in the reverse order, each on a line of its own, indented by `depth`.
fn spread(value: &Value, depth: usize) -> String {
    let indent = "  ".repeat(depth.saturating_add(1));
    match value {
        Value::Object(members) => {
            let written: Vec<String> = (members.iter().rev())
                .map(|(name, member)| {
                    let name = Value::String(name.clone());
                    format!(
                        "{indent}{name}: {}",
                        spread(member, depth.saturating_add(1))
                    )
                })
                .collect();
            format!("{{\n{}\n}}", written.join(",\n"))
        }
        Value::Array(items) => {
            let written: Vec<String> = (items.iter())
                .map(|item| spread(item, depth.saturating_add(1)))
                .collect();
            format!("[ {} ]", written.join(" , "))
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => value.to_string(),
    }
}

/// Firings come by node, then by tag, each by its text.
///
/// Scenario: the literal is read with two firings, of the nodes `a` and `b`, the first under a tag whose text comes after the second's.
///
/// Expected behavior:
/// - it is read, with the firing of `a` first.
#[test]
fn firings_come_by_node_then_by_tag() {
    let firings = json!([
        {"node": "a", "tag": "[]", "phase": "pending"},
        {"node": "b", "tag": "[\"b\",\"main\",\"x\"]", "phase": "pending"}
    ]);
    let nodes = read::<State>(&with("/firings", firings)).map(|state| {
        (state.firings.into_keys())
            .map(|firing| firing.node.0)
            .collect::<Vec<_>>()
    });
    assert_eq!(nodes, Some(vec!["a".to_owned(), "b".to_owned()]));
}
