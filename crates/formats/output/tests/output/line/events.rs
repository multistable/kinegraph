// SPDX-License-Identifier: Apache-2.0
//! The events of a leaf that stays against command line §1 item 5, against the definition `Event` of the line's schema, and against the bound of §10.

use kinegraph_output::{
    Code, End, Ended, Event, EventName, Heartbeat, Line, Named, NextAction, ProgramRefusal,
    Readied, Ready, Refused, ServeReady, ServerAsked, ServerUnreachable, Source, SpaceAsked,
    Unmade, UnreachableWhy, Unwritten,
};
use serde_json::{Value, json};

use crate::schemas::{complaints_of_at, schema_at, with};
use crate::tables::quoted;

/// The page that states the events, as the repository holds it.
const CLI: &str = include_str!("../../../../../../docs/spec/cli.md");

/// Where the crate writes the schema of the line, under whose `$defs` the events stand.
const SCHEMA: &str = "contracts/schemas/line.v1.json";

/// Returns the next action that describes `serve`.
fn describe_serve() -> NextAction {
    NextAction {
        command: "kinegraph describe serve".to_owned(),
        description: "Describe `serve`: what it takes and what it writes.".to_owned(),
    }
}

/// Returns `ready` of `serve`, with a server and a space asked and its events untrusted, so that it holds every member.
fn ready() -> Ready {
    Ready {
        command: "kinegraph serve".to_owned(),
        server: Some(ServerAsked {
            value: "http://127.0.0.1:5463".to_owned(),
            source: Source::Default,
        }),
        space: Some(SpaceAsked {
            value: "team-a".parse().unwrap(),
            source: Named::Option,
        }),
        untrusted: true,
        readied: Readied::Serve(ServeReady {
            url: "http://127.0.0.1:5463".to_owned(),
        }),
    }
}

/// Returns `end` of a leaf that ended badly, as the server stopped answering.
fn ended_badly() -> End {
    let refused = Refused::from(&ProgramRefusal::ServerUnreachable(ServerUnreachable {
        server: "http://127.0.0.1:5463".to_owned(),
        why: UnreachableWhy::Silent,
    }));
    let badly = Ended::Badly {
        error: refused.error,
        fix: refused.fix,
    };
    End::new(badly, vec![describe_serve()]).unwrap().untrusted()
}

/// Returns an event of each kind, and `end` twice: well and badly.
fn every_event() -> Vec<Event> {
    vec![
        Event::Ready(ready()),
        Event::Heartbeat(Heartbeat { untrusted: true }),
        Event::End(End::new(Ended::Well, vec![describe_serve()]).unwrap()),
        Event::End(ended_badly()),
    ]
}

/// Returns the keys that an event writes, in its order.
fn keys(event: &Event) -> Vec<String> {
    let Ok(Value::Object(keys)) = serde_json::to_value(event) else {
        return Vec::new();
    };
    keys.keys().cloned().collect()
}

/// Returns the words in backticks of the sentence of §1 item 5 that opens with `opening`, up to its end.
fn sentence(opening: &str) -> Vec<String> {
    let after = CLI.split(opening).nth(1).unwrap();
    quoted(after.split(". ").next().unwrap())
}

/// Each event writes `event` first, then the members that §1 item 5 gives it, and the names are the item's.
///
/// Scenario: `ready` with a server and a space, `heartbeat`, and `end` well and badly are written, all of a leaf whose events are untrusted but the `end` that ended well; and the item's sentences on `ready` and `end` are read.
///
/// Expected behavior:
/// - the first event is `ready` and the last `end`, as the item says, and the names are those three, in that order;
/// - `ready` writes `event`, the members that the item gives it, `untrusted`, and then `serve`'s `url`;
/// - `heartbeat` writes `event` and `untrusted`;
/// - `end` writes `ok` and `next_actions`, with `error` and `fix` where it ended badly, as the item gives them.
#[test]
fn each_event_writes_the_members_of_section_1() {
    let first = sentence("Its first event is ");
    let last = sentence("Its last event is ");
    let of_ready = sentence("`ready` holds ");
    let names: Vec<&str> = EventName::ALL.into_iter().map(EventName::name).collect();

    let written: Vec<Vec<String>> = every_event().iter().map(keys).collect();

    assert_eq!(first[0], "ready");
    assert_eq!(last[..4], ["end", "ok", "error", "fix"]);
    assert_eq!(names, ["ready", "heartbeat", "end"]);
    let mut ready = vec!["event".to_owned()];
    ready.extend(of_ready);
    ready.extend(["untrusted".to_owned(), "url".to_owned()]);
    assert_eq!(written[0], ready);
    assert_eq!(written[1], ["event", "untrusted"]);
    assert_eq!(written[2], ["event", "ok", "next_actions"]);
    assert_eq!(
        written[3],
        ["event", "ok", "untrusted", "error", "fix", "next_actions"]
    );
    assert!(last.contains(&"next_actions".to_owned()));
}

/// `end` holds its next actions as the line does: one that ended badly holds at least one, and the exit is its code's.
///
/// Scenario: `end` is made badly with no next action, badly with one, and well with none.
///
/// Expected behavior:
/// - the first is refused as having no next action;
/// - the second ends with the exit class of `transient`;
/// - the third ends with `0`.
#[test]
fn an_end_that_ended_badly_holds_a_next_action() {
    let refused = Refused::from(&ProgramRefusal::NoSpace);
    let badly = Ended::Badly {
        error: refused.error,
        fix: refused.fix,
    };

    let none = End::new(badly, Vec::new());
    let well = End::new(Ended::Well, Vec::new()).unwrap();

    assert_eq!(none, Err(Unmade::NoNextAction));
    assert_eq!(ended_badly().exit_class(), Code::Transient.exit_class());
    assert_eq!(well.exit_class(), 0);
}

/// Each event passes the definition `Event` of the line's schema, and so does the `ready` of every leaf that stays, which holds what its own leaf states, and an event that a later build of version 1 may write: one of a name that this build does not know, and one with a member more (command line §3). What no build of version 1 writes is refused: a `ready` with no `command` or of another version, `serve`'s with no `url` (§1 item 5), and an `end` that ended well with an `error`.
///
/// Scenario: each event of the test is validated against `Event`, `serve`'s `ready` among them; then the `ready` of `runs follow`, with a server, a space and `untrusted` and no `url`, the `ready` of `worker` with no member of its own, and the same with a member `worker`; then an event `progress` with a member `done`, a `heartbeat` with a member `seq`, and an `end` with a member `took_ms`; then each fault is planted in turn, `serve`'s `ready` with no `url` among them.
///
/// Expected behavior:
/// - each event passes, each `ready` of another leaf, and each of a later build;
/// - each fault is refused.
#[test]
fn each_event_passes_the_lines_schema() {
    let written: Vec<Value> = every_event()
        .iter()
        .map(|event| serde_json::to_value(event).unwrap())
        .collect();
    let follow = with(&written[0], "", "url", None);
    let worker = json!({"event": "ready", "format_version": 1, "command": "kinegraph worker"});
    let later = [
        with(&follow, "", "command", Some(json!("kinegraph runs follow"))),
        worker.clone(),
        with(&worker, "", "worker", Some(json!("w1"))),
        json!({"event": "progress", "done": 3}),
        with(&written[1], "", "seq", Some(json!(7))),
        with(&written[2], "", "took_ms", Some(json!(12))),
    ];

    for event in written.iter().chain(&later) {
        assert_eq!(
            complaints_of_at(SCHEMA, "Event", event),
            Ok(Vec::new()),
            "{event}"
        );
    }
    let error = written[3]["error"].clone();
    for planted in [
        with(&written[0], "", "command", None),
        with(&written[0], "", "url", None),
        with(&written[0], "", "format_version", Some(json!(2))),
        with(&written[2], "", "error", Some(error)),
    ] {
        assert_ne!(
            complaints_of_at(SCHEMA, "Event", &planted),
            Ok(Vec::new()),
            "{planted}"
        );
    }
}

/// An event is printed with the line's escapes and within a result's bound.
///
/// Scenario: `ready` is printed with U+2028 in its address, and again with an address that makes it one byte past a result's bound.
///
/// Expected behavior:
/// - the first is one line, U+2028 written as its escape;
/// - the second is not written, past the bound of a result's line.
#[test]
fn an_event_is_printed_as_a_line_is() {
    let mut escaped = ready();
    escaped.readied = Readied::Serve(ServeReady {
        url: "http://127.0.0.1:5463/\u{2028}".to_owned(),
    });
    let text = Event::Ready(escaped).text().unwrap();
    let mut long = ready();
    let short = Event::Ready(ready()).text().unwrap().len();
    let url = "a".repeat(Line::RESULT_BYTES - short + "http://127.0.0.1:5463".len() + 1);
    long.readied = Readied::Serve(ServeReady { url });

    let past = Event::Ready(long).text();

    assert!(text.ends_with("/\\u2028\"}\n"), "{text}");
    assert_eq!(text.matches('\n').count(), 1);
    assert_eq!(
        past,
        Err(Unwritten::PastBound {
            bytes: Line::RESULT_BYTES + 1,
            bound: Line::RESULT_BYTES,
        })
    );
}

/// The line's schema names each event once in the description of `event`, though the sense of each case opens with its name.
///
/// Scenario: the description of `event` in the definition `Event` of the line's schema is read.
///
/// Expected behavior:
/// - it gives the sense of `ready` as its case says it;
/// - no name of an event stands twice in a row before its sense.
#[test]
fn the_description_of_event_names_each_event_once() {
    let schema = schema_at(SCHEMA).unwrap();

    let said = schema
        .pointer("/$defs/Event/properties/event/description")
        .and_then(Value::as_str)
        .unwrap();

    assert!(
        said.contains("`ready`: the line's version and command"),
        "{said}"
    );
    for name in EventName::ALL.map(EventName::name) {
        assert!(!said.contains(&format!("`{name}`: `{name}`")), "{said}");
    }
}
