// SPDX-License-Identifier: Apache-2.0
//! `runs message`, run as the program runs it against a server that answers its one call: the whole line of a message that the run admitted, of one that it refused by its payload and of one whose run is not there; a verdict past the bound of a line, in part and in the file of `--out`; what the call is asked; and how `--payload` is judged.

use std::ffi::OsString;
use std::path::Path;

use cli_runtime::{Asked, Expected, Tree, read};
use kinegraph_cli_runs::{FIRST_WORD, Forms, Leaf};
use runs::Violation;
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

/// Returns the reply `violated` with a violation at `at` that expected `expected` and found a text.
fn violated(at: &str, expected: &str) -> Value {
    json!({
        "verdict": "violated",
        "violation": {"at": at, "expected": expected, "found": "string"},
    })
}

/// A verdict whose line would be past its bound is given in part: the verdict, and the violation with `at` and `expected` each cut to its first 128 characters, `at` before an escape that the cut would part, and no other member of the reply or of its violation.
///
/// Scenario: a server answers `runs message` with `violated` and an `expected` of 9,000 characters, each of two bytes, at `/order`; then with an `at` of 9,001 characters whose 128th is the `~` of an escape, and with one of 9,002 whose 128th ends one, each with an `expected` of 9,000. Each reply holds one member more beside its `verdict`, and its violation one more too, each a `note`, which the reply's form names in neither, of 9,000 characters, too long for a line by itself.
///
/// Expected behavior:
/// - each line is no longer than 8,192 bytes, with `result_cut`, its next actions the read of the run's record, then the descriptions of the leaf and of the program;
/// - its result is the verdict and the violation, with neither `note`; the violation is read by its type, so `at` is a JSON Pointer: `/order` whole; 127 characters and `…`; and 128 and `…`; `expected` its first 128 characters and `…`; and `found` whole.
#[test]
fn a_verdict_past_the_bound_of_a_line_is_given_in_part() {
    let expected = "é".repeat(9_000);
    let cut = format!("{}…", "é".repeat(128));
    for (at, kept) in [
        ("/order".to_owned(), "/order".to_owned()),
        (
            format!("/{}", "~1".repeat(4_500)),
            format!("/{}…", "~1".repeat(63)),
        ),
        (
            format!("/a{}", "~1".repeat(4_500)),
            format!("/a{}…", "~1".repeat(63)),
        ),
    ] {
        let mut reply = violated(&at, &expected);
        reply["note"] = json!(expected);
        reply["violation"]["note"] = json!(expected);
        let (line, server, _) = sent("null", Answer::Reply(reply));

        let part = violated(&kept, &cut);
        assert!(line.to_string().len() <= 8_192);
        assert_eq!(
            (&line["result"], &line["result_cut"]),
            (&part, &json!(true))
        );
        let read: Violation = serde_json::from_value(line["result"]["violation"].clone()).unwrap();
        assert_eq!(read.at.to_string(), kept);
        let commands: Vec<&str> = (line["next_actions"].as_array().unwrap().iter())
            .map(|action| action["command"].as_str().unwrap())
            .collect();
        assert_eq!(
            commands,
            [
                &format!("kinegraph runs read {RUN} --server {server} --space shop"),
                "kinegraph describe runs message",
                "kinegraph describe"
            ]
        );
    }
}

/// `runs message` takes `--out`, and the program writes the whole reply to the file that it names, a violation past the bound of a line among it.
///
/// Scenario: a server answers `runs message` with `violated` and an `expected` of 9,000 characters, and the leaf is run with the arguments that the program's tree reads from its words, `--out` and a path among them.
///
/// Expected behavior:
/// - the file holds the reply as it came;
/// - the line is a result that is no part: the file, by its path and its bytes, with one next action, which reads the run's record.
#[test]
fn a_verdict_is_written_whole_to_the_file_of_out() {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("runs-message-verdict.json");
    let _ = std::fs::remove_file(&path);
    let reply = violated("/order", &"e".repeat(9_000));
    let answering = Answering::with(&reply);
    let description = Leaf::Message.description().unwrap();
    let tree = Tree::new(vec![vec![description.clone()]], &[FIRST_WORD]).unwrap();
    let words = [
        "runs",
        "message",
        RUN,
        "--id",
        "m-1",
        "--receive",
        "paid",
        "--payload",
        "null",
        "--out",
        path.to_str().unwrap(),
        "--server",
        &answering.address,
        "--space",
        "shop",
    ]
    .map(OsString::from);
    let asked = read(&tree, &words).unwrap();
    let Asked::Run {
        leaf: _,
        args: Ok(args),
    } = asked.asked()
    else {
        panic!("the words do not run the leaf");
    };

    let line = line_of(Leaf::Message, &description, &Value::Object(args.clone()));

    let written = std::fs::read(&path).unwrap();
    assert_eq!(serde_json::from_slice::<Value>(&written).unwrap(), reply);
    assert_eq!(
        (&line["ok"], line.get("result_cut")),
        (&json!(true), None),
        "{line}"
    );
    assert_eq!(
        (&line["result"]["out"], &line["result"]["bytes"]),
        (&json!(path), &json!(written.len()))
    );
    assert_eq!(line["next_actions"].as_array().map(Vec::len), Some(1));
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
