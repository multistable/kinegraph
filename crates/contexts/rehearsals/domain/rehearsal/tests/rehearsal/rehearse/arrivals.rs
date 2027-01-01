// SPDX-License-Identifier: Apache-2.0
//! What a scenario's arrivals do in a rehearsal (scenario §3, §4, §6): a message for a receive is given to the machine at its instant, before what a step calls for there, and is answered as its call would be, and what follows the receive, a mounted process among it, fires for it; one that comes after the run's end is answered too; and the rehearsal waits for each before it stops as `waiting`.

use kinegraph_rehearsal::{NotRehearsed, Uncarried};
use kinegraph_rehearsals::Rehearsed;
use serde_json::{Value, json};

use super::aids::{START, record_of, rehearsed};
use super::steps::{Shown, instant, made};
use crate::pointer;

/// Returns what rehearsing the scenario of the suite named `name` gives, as a value.
#[cfg(test)]
fn given(name: &str) -> Value {
    serde_json::to_value(rehearsed(name).unwrap()).unwrap()
}

/// Returns a step of `kind` at `at`, which asked for `commands`, as [`made`] writes it.
#[cfg(test)]
fn shown(kind: &'static str, at: &str, commands: &[&str]) -> Shown {
    let commands = commands.iter().map(|word| (*word).to_owned()).collect();
    (kind, instant(at), commands)
}

/// Returns the tag and the payload of each token of `node` in `record`, in its order.
#[cfg(test)]
fn emitted(record: &Value, node: &str) -> Vec<Value> {
    (record["tokens"].as_array().unwrap().iter())
        .filter(|token| token["node"] == node)
        .map(|token| json!([token["tag"], token["payload"]]))
        .collect()
}

/// A scenario whose document holds a receive and that sends it nothing is rehearsed as any other, and no node after the receive fires (foundations §2.1, scenario §6).
///
/// Scenario: a run starts a wait of a minute, beside the receive `asked`, which the transform `told` follows, and nothing arrives.
///
/// Expected behavior:
/// - the rehearsal stops as `ended`, with no arrival and no message in its record, and with the firings of the start and of the wait alone.
#[test]
fn a_receive_that_gets_no_message_fires_no_node_after_it() {
    let given = given("no arrival");
    assert_eq!(
        [
            &given["stopped"],
            &given["arrivals"],
            &given["record"]["messages"]
        ],
        [&json!("ended"), &json!([]), &json!([])]
    );
    let fired: Vec<&Value> = (given["record"]["firings"].as_array().unwrap().iter())
        .map(|firing| &firing["node"])
        .collect();
    assert_eq!(fired, [&json!("pause"), &json!("start")]);
}

/// Each arrival that was made is answered as its call would be, in the order of the scenario's list and not in that of their instants: a message by its verdict, with the violation beside `violated` alone; and the record holds each but one that came after the run's end, with the arrival's number as its id where the scenario gives none, and `rehearsal` as who sent it (scenario §3, §6, API §7.1).
///
/// Scenario: a run that ends after a minute has a receive `nudge` of up to two messages, each of which holds a text `by`. Its scenario lists: a message after 90 seconds; one after 10; one for the receive `hurry`, which the document does not have, after 5; one whose `by` is a number, after 20; one whose id is `2`, after 25; one whose id is `second`, after 30; and one after 40. And a receive of one message gets two.
///
/// Expected behavior:
/// - the rehearsal stops as `ended`;
/// - the seven are answered `run_ended`, `admitted`, `no_receive`, `violated` at `/by`, `duplicate`, since the second of the list has the id `2`, `admitted`, and `full`;
/// - the record holds six messages in the order of their instants, by the ids `3`, `2`, `4`, `2`, `second` and `7`, each sent by `rehearsal`, and the payload of each that no receive admitted;
/// - the second of the two messages for the receive of one is answered `taken`.
#[test]
fn each_arrival_is_answered_by_its_verdict_in_the_order_of_the_list() {
    let given = given("an arrival of each verdict of a cap of two");
    let violation = json!({"at": "/by", "expected": "text", "found": "number"});
    assert_eq!(given["stopped"], "ended");
    assert_eq!(
        given["arrivals"],
        json!([
            {"verdict": "run_ended"},
            {"verdict": "admitted"},
            {"verdict": "no_receive"},
            {"verdict": "violated", "violation": violation},
            {"verdict": "duplicate"},
            {"verdict": "admitted"},
            {"verdict": "full"}
        ])
    );
    let messages: Vec<Value> = (given["record"]["messages"].as_array().unwrap().iter())
        .map(|message| {
            assert_eq!(message["sender"], json!({"principal": "rehearsal"}));
            json!([
                message["id"],
                message["for"]["receive"],
                message["verdict"],
                message["at"],
                message["payload"]
            ])
        })
        .collect();
    assert_eq!(
        messages,
        [
            json!(["3", "hurry", "no_receive", "2000-01-01T00:00:05Z", {"by": "Ann"}]),
            json!(["2", "nudge", "admitted", "2000-01-01T00:00:10Z", null]),
            json!(["4", "nudge", "violated", "2000-01-01T00:00:20Z", {"by": 5}]),
            json!(["2", "nudge", "duplicate", "2000-01-01T00:00:25Z", {"by": "Ann"}]),
            json!(["second", "nudge", "admitted", "2000-01-01T00:00:30Z", null]),
            json!(["7", "nudge", "full", "2000-01-01T00:00:40Z", {"by": "Cy"}]),
        ]
    );
    assert_eq!(
        self::given("two messages for a receive of one")["arrivals"],
        json!([{"verdict": "admitted"}, {"verdict": "taken"}])
    );
}

/// Two messages that are due at one instant are given in the order of the list, each a step of its own, and what follows the receive fires once for each; an expectation of a token reads the tokens of every tag, in the record's order (scenario §4, §5).
///
/// Scenario: two messages arrive 5 seconds after a run's start, by `Bob` and then by `Ann`, and `told`, after the receive, emits each one's `by`. The scenario expects `told`'s token of `Bob` and then that of `Ann`; and a second one expects them the other way round.
///
/// Expected behavior:
/// - four steps are made: the start, the two messages at the one instant, and the wait's end;
/// - `told` emitted `Bob` under the tag of the message `1`, and then `Ann` under that of the message `2`;
/// - the first finds no difference, and the second one at `/expect/tokens/1`, with nothing found, since no token of `told` comes after `Ann`'s.
#[test]
fn two_messages_at_one_instant_are_given_in_the_order_of_the_list() {
    let (rehearsed, steps) = made("two messages at one instant");
    let arrived = "2000-01-01T00:00:05Z";
    assert_eq!(
        steps,
        [
            shown("started", START, &["set_timer"]),
            shown("message", arrived, &[]),
            shown("message", arrived, &[]),
            shown("timer_fired", "2000-01-01T00:01:00Z", &["finish"]),
        ]
    );
    assert_eq!(
        emitted(&record_of(&rehearsed), "told"),
        [
            json!([r#"["asked","main",["arrival","1"]]"#, {"value": "Bob"}]),
            json!([r#"["asked","main",["arrival","2"]]"#, {"value": "Ann"}]),
        ]
    );
    assert_eq!(
        given("two messages at one instant")["differences"],
        json!([])
    );
    assert_eq!(
        given("two messages at one instant, expected the other way round")["differences"],
        json!([{"at": "/expect/tokens/1", "expected": {"node": "told", "holds": {"/value": "Bob"}}}])
    );
}

/// Every arrival is owed before anything that a step calls for, the start's own step too, so at one instant it goes first (scenario §4).
///
/// Scenario: a run starts a wait of a minute and `pack`, a mounted process that emits as it starts; and the scenario lists a message after 60 seconds and one with no `after_seconds`, which is due at the start (scenario §3).
///
/// Expected behavior:
/// - at the start's instant the message comes before the emission, and a minute later the other message before the wait's timer, so both are admitted, and the timer's step ends the run.
#[test]
fn an_arrival_goes_before_what_a_step_calls_for_at_its_instant() {
    let name = "arrivals at the instants at which a step's work is due";
    let (_, steps) = made(name);
    let due = "2000-01-01T00:01:00Z";
    assert_eq!(
        steps,
        [
            shown("started", START, &["set_timer", "run pack 1"]),
            shown("message", START, &[]),
            shown("emitted", START, &["cancel"]),
            shown("message", due, &[]),
            shown("timer_fired", due, &["finish"]),
        ]
    );
    assert_eq!(
        given(name)["arrivals"],
        json!([{"verdict": "admitted"}, {"verdict": "admitted"}])
    );
}

/// Where the run ends while arrivals are due, each is made at its instant, which is counted from the run's own start, and answered as of a run that has ended, and then the rehearsal stops; what a step called for is given to no step after the end, and the record stands as the run ended (scenario §3, §6).
///
/// Scenario: a run starts at the scenario's `at`, `2026-12-21T09:30:00+00:00`, and ends after a minute, while `pack`, which has closed, owes an emission after 120 seconds. The scenario lists a message after 200 seconds, one after 10.5 and one after 90; and a second scenario, with the same `at`, lists the one after 10.5 alone, with the same id.
///
/// Expected behavior:
/// - the three are answered `run_ended`, `admitted` and `run_ended`;
/// - the run starts at that instant, and the one that is admitted is given 10.5 seconds after it;
/// - after the step that asks `finish`, two steps are made, of the messages after 90 seconds and after 200, each of which asks for nothing, and none of the emission;
/// - the record is the one that the second scenario gives.
#[test]
fn an_arrival_after_the_run_s_end_is_made_and_answered_as_of_an_ended_run() {
    let name = "one arrival, and two after the end";
    let (rehearsed, steps) = made(name);
    assert_eq!(
        given(name)["arrivals"],
        json!([{"verdict": "run_ended"}, {"verdict": "admitted"}, {"verdict": "run_ended"}])
    );
    let start = "2026-12-21T09:30:00Z";
    assert_eq!(
        steps,
        [
            shown("started", start, &["set_timer", "run pack 1"]),
            shown("emitted", start, &["cancel"]),
            shown("message", "2026-12-21T09:30:10.5Z", &[]),
            shown("timer_fired", "2026-12-21T09:31:00Z", &["finish"]),
            shown("message", "2026-12-21T09:31:30Z", &[]),
            shown("message", "2026-12-21T09:33:20Z", &[]),
        ]
    );
    let alone = self::rehearsed("one arrival, and none after the end").unwrap();
    assert_eq!(record_of(&rehearsed), record_of(&alone));
}

/// A mounted process that follows a receive fires once for each message, under that message's tag, and each of its firings is answered from its node's stand-in, by an emission whose id names the firing by its node and its tag (scenario §2, §4, foundations §2.1).
///
/// Scenario: a run waits a minute, and has `pack`, a mounted process, after its receive; `pack`'s stand-in emits on `packed` 15 seconds after a firing starts, and messages arrive after 10 seconds and after 20, so that both firings are at work at one time.
///
/// Expected behavior:
/// - six steps are made: the start; each message at its instant, asking `run` of `pack`; each firing's emission 15 seconds after its message, asking `cancel`; and the wait's end, asking `finish`;
/// - `pack` emitted two tokens on `packed`, `{"boxes": 2}` each: the first under the tag of the message `1` and the second under that of the message `2`, each with an id that names `pack`, that tag and the entry 1;
/// - both messages are admitted, and the run completes.
#[test]
fn a_mounted_process_after_a_receive_emits_once_for_each_message() {
    let name = "two messages, each packed";
    let (rehearsed, steps) = made(name);
    assert_eq!(
        steps,
        [
            shown("started", START, &["set_timer"]),
            shown("message", "2000-01-01T00:00:10Z", &["run pack 1"]),
            shown("message", "2000-01-01T00:00:20Z", &["run pack 1"]),
            shown("emitted", "2000-01-01T00:00:25Z", &["cancel"]),
            shown("emitted", "2000-01-01T00:00:35Z", &["cancel"]),
            shown("timer_fired", "2000-01-01T00:01:00Z", &["finish"]),
        ]
    );
    let record = record_of(&rehearsed);
    let packed: Vec<Value> = (record["tokens"].as_array().unwrap().iter())
        .filter(|token| token["node"] == "pack")
        .map(|token| json!([token["port"], token["tag"], token["payload"], token["id"]]))
        .collect();
    let of_the_message = |number: &str| {
        let tag = format!(r#"["asked","main",["arrival","{number}"]]"#);
        let emission = format!(r#"[["pack",{tag}],1]"#);
        let id = json!(["arrival", emission]).to_string();
        json!(["packed", tag, {"boxes": 2}, id])
    };
    assert_eq!(packed, [of_the_message("1"), of_the_message("2")]);
    let given = given(name);
    assert_eq!(
        [&given["stopped"], &given["arrivals"]],
        [
            &json!("ended"),
            &json!([{"verdict": "admitted"}, {"verdict": "admitted"}])
        ]
    );
    assert_eq!(record["run"]["status"], "completed");
}

/// A rehearsal stops as `waiting` only once nothing more is due, a timer and an arrival among it, and gives each step that it made on the way (scenario §6).
///
/// Scenario: a run starts a wait of a minute and `pack`, a mounted process whose stand-in is `{"emits": []}`; once with no arrival, and once with a message after two minutes.
///
/// Expected behavior:
/// - the first stops as `waiting` after two steps, the start and the wait's `timer_fired`, with a token of the wait, and `pack`'s job alone open;
/// - the second after a third step, the message's, which is admitted, with a token of `told`, and `pack`'s job alone open.
#[test]
fn a_rehearsal_waits_once_neither_a_timer_nor_an_arrival_is_due() {
    let timed = [
        shown("started", START, &["set_timer", "run pack 1"]),
        shown("timer_fired", "2000-01-01T00:01:00Z", &[]),
    ];
    let mut arrived = timed.to_vec();
    arrived.push(shown("message", "2000-01-01T00:02:00Z", &[]));
    for (name, expected, answered, told) in [
        ("nothing closed beside a wait", timed.to_vec(), json!([]), 0),
        (
            "nothing closed beside a wait and an arrival after it",
            arrived,
            json!([{"verdict": "admitted"}]),
            1,
        ),
    ] {
        assert_eq!(made(name).1, expected, "{name}");
        let given = given(name);
        assert_eq!(
            [&given["stopped"], &given["arrivals"]],
            [&json!("waiting"), &answered],
            "{name}"
        );
        let record = &given["record"];
        assert_eq!(emitted(record, "pause").len(), 1, "{name}");
        assert_eq!(emitted(record, "told").len(), told, "{name}");
        let open: Vec<Value> = (record["run"]["open"].as_array().unwrap().iter())
            .map(|open| json!([open["open"], open["node"]]))
            .collect();
        assert_eq!(open, [json!(["job", "pack"])], "{name}");
    }
}

/// A rehearsal that stops as `unanswered` says what each arrival that it had made was answered, and makes none after (scenario §6).
///
/// Scenario: a run starts a wait of a minute, and then `pack`, a mounted process with neither a stand-in nor an example; the scenario lists a message after two minutes, and one after 10 seconds.
///
/// Expected behavior:
/// - the rehearsal stops as `unanswered` at `pack`, with one answer, `admitted`, and one message in its record, whose id is `2`.
#[test]
fn an_unanswered_rehearsal_answers_the_arrivals_that_it_made() {
    let given = given("nothing that packs between two arrivals");
    assert_eq!(
        [&given["stopped"], &given["node"], &given["arrivals"]],
        [
            &json!("unanswered"),
            &json!("pack"),
            &json!([{"verdict": "admitted"}])
        ]
    );
    let messages = given["record"]["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0]["id"], "2");
}

/// An arrival that is no message for a receive is not carried out, and is named at its place in the scenario's list, whatever stands beside it (scenario §3).
///
/// Scenario: a scenario lists an approval's answer, a message for the receive `nudge`, a message for a process, a held firing's answer, and a request to stop.
///
/// Expected behavior:
/// - it is not rehearsed, for the arrivals at `/arrivals/0`, `/arrivals/2`, `/arrivals/3` and `/arrivals/4`, in that order, and for nothing more.
#[test]
fn an_arrival_that_is_no_message_for_a_receive_is_named_at_its_place() {
    let arrival = |at: &str| Uncarried::Arrival { at: pointer(at) };
    let rehearsed: Result<Rehearsed, NotRehearsed> = rehearsed("an arrival of each kind");
    assert_eq!(
        rehearsed,
        Err(NotRehearsed::NotCarriedOut(vec![
            arrival("/arrivals/0"),
            arrival("/arrivals/2"),
            arrival("/arrivals/3"),
            arrival("/arrivals/4"),
        ]))
    );
}
