// SPDX-License-Identifier: Apache-2.0
//! `runs message`, run as the program runs it against a server that answers its one call: the whole line of a message that the run admitted, of one that it refused by its payload and of one whose run is not there; what the call is asked; and how `--payload` is judged.

use cli_runtime::Expected;
use kinegraph_cli_runs::{Forms, Leaf};
use serde_json::{Value, json};

use crate::aids::line_of;
use crate::answering::{Answer, Answering};
use crate::waits::problem;

/// The id of the run that the messages are for.
const RUN: &str = "0194b0a8-6c1e-7cc2-9b44-5a1f0f6b2e3d";

/// Returns the line that the program makes of `runs message` of [`RUN`] in `shop`, for `paid`, with the id `m-1` and the payload `payload`, asked of a server that answers `answer`, with the server's address and the body that it was asked.
fn sent(payload: &str, answer: Answer) -> (Value, String, Value) {
    let answering = Answering::each(vec![answer]);
    let args = json!({
        "run": RUN,
        "id": "m-1",
        "receive": "paid",
        "payload": payload,
        "server": answering.address,
        "space": "shop",
    });
    let line = line_of(Leaf::Message, &Leaf::Message.description().unwrap(), &args);
    let server = answering.address.clone();
    (line, server, answering.asked())
}

/// Returns the line of `runs message` of [`RUN`] with `payload`, asked of `server`, whose result is `result`.
fn whole(payload: &str, server: &str, result: &Value) -> Value {
    json!({
        "format_version": 1,
        "ok": true,
        "command": "kinegraph runs message",
        "args": {
            "run": RUN,
            "id": "m-1",
            "receive": "paid",
            "payload": payload,
            "server": server,
            "space": "shop",
        },
        "server": {"value": server, "source": "option"},
        "space": {"value": "shop", "source": "option"},
        "result": result,
        "next_actions": [{
            "command": format!("kinegraph runs read {RUN} --server {server} --space shop"),
            "description": "Read the run's record.",
        }],
    })
}

/// A message that is given a verdict is a line whose result is the reply, whatever the verdict, and whose next action reads the run's record.
///
/// Scenario: a server answers `runs message` with `admitted`, of a payload that is an object, and another with `violated` and its violation, of a payload that is a text.
///
/// Expected behavior:
/// - each line is the one written here, whole: `ok`, its arguments as they were written, its server and its space, the reply as its result, and one next action, `runs read` of the run, of the same server and space;
/// - each server was asked the four members, the payload as the JSON value that its text writes.
#[test]
fn a_message_that_is_given_a_verdict_is_a_line_with_the_reply() {
    let admitted = json!({"verdict": "admitted"});
    let violated = json!({
        "verdict": "violated",
        "violation": {"at": "", "expected": "an object", "found": "string"},
    });
    for (payload, value, reply) in [
        (r#"{"cents": 5}"#, json!({"cents": 5}), admitted),
        (r#""paid""#, json!("paid"), violated),
    ] {
        let (line, server, asked) = sent(payload, Answer::Reply(reply.clone()));

        assert_eq!(line, whole(payload, &server, &reply));
        assert_eq!(
            asked,
            json!({"run": RUN, "id": "m-1", "receive": "paid", "payload": value})
        );
    }
}

/// A message whose run is not in the space is the line of the server's problem.
///
/// Scenario: a server answers `runs message` with the problem `not_found`.
///
/// Expected behavior:
/// - the line is the one written here, whole: not `ok`, the problem's code, reason, title and details as its error, the problem's `fix`, and two next actions, which describe the leaf and then the program.
#[test]
fn a_message_whose_run_is_not_there_is_the_server_s_problem() {
    let (line, server, _) = sent(
        "null",
        Answer::Problem(problem("not_found", "not_found", 404)),
    );

    let args = whole("null", &server, &Value::Null)["args"].take();
    assert_eq!(
        line,
        json!({
            "format_version": 1,
            "ok": false,
            "command": "kinegraph runs message",
            "args": args,
            "server": {"value": server, "source": "option"},
            "space": {"value": "shop", "source": "option"},
            "error": {
                "code": "not_found",
                "reason": "not_found",
                "answers": "caller",
                "message": "The sentence of not_found.",
                "details": {},
            },
            "fix": "The fix of not_found.",
            "next_actions": [
                {
                    "command": "kinegraph describe runs message",
                    "description": "Describe `runs message`: its arguments, its options and its examples.",
                },
                {
                    "command": "kinegraph describe",
                    "description": "Describe the program: its version, and every leaf of its tree.",
                },
            ],
        })
    );
}

/// `--payload` is judged by its form as its word is read: JSON text or an `@` form.
///
/// Scenario: `runs message`'s `--payload` is read as `"paid"`, as `@paid.json`, as `@-` and as `paid`, which is no JSON text; and its `--id` as `m-1`.
///
/// Expected behavior:
/// - each but `paid` is taken as it is written;
/// - `paid` is refused, saying a JSON value and the three ways to give it.
#[test]
fn a_payload_is_judged_as_json_text_or_an_at_form() {
    let mut forms = Forms::default();
    let mut judged = |member: &str, word: &str| forms.judged(Leaf::Message, member, word);

    for (member, word) in [
        ("payload", r#""paid""#),
        ("payload", "@paid.json"),
        ("payload", "@-"),
        ("id", "m-1"),
    ] {
        assert_eq!(judged(member, word), Ok(json!(word)));
    }
    assert_eq!(
        judged("payload", "paid"),
        Err(Expected(
            "a JSON value: its JSON text, `@` and the path of a file that holds it, or `@-` to read it from standard input".to_owned()
        ))
    );
}
