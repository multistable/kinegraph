// SPDX-License-Identifier: Apache-2.0
//! The events of a leaf that stays against command line §1 item 5, against the definition `Event` of the line's schema, and against the bound of §10.

use std::collections::BTreeMap;
use std::num::NonZeroU32;

use kinegraph_output::{
    CheckedEvent, Code, Deployed, DeployedEvent, DevReady, DocumentRefused, End, Ended, Event,
    EventName, HEARTBEAT, Heartbeat, Line, Named, NextAction, ProgramRefusal, Readied, Ready,
    Refused, RefusedEvent, ReloadedEvent, SaidEvent, SaidStream, ServeReady, ServerAsked,
    ServerUnreachable, Source, SpaceAsked, Unmade, UnreachableWhy, Unwritten, WorkerEvent,
};
use serde_json::{Value, json};

use crate::line::aids::keys;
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

/// The page that states `dev`'s own events, as the repository holds it.
const PROJECT: &str = include_str!("../../../../../../docs/spec/project.md");

/// Returns `ready` of `dev`, with `start`, a server and a space asked by no one, and its events untrusted.
fn dev_ready() -> Event {
    let start = NextAction {
        command: "kinegraph runs start refunds --server http://127.0.0.1:5463 --space dev"
            .to_owned(),
        description: "Start a run of `refunds` on the server that `dev` serves.".to_owned(),
    };
    Event::Ready(Ready {
        command: "kinegraph dev".to_owned(),
        server: None,
        space: None,
        untrusted: true,
        readied: Readied::Dev(DevReady {
            url: "http://127.0.0.1:5463".to_owned(),
            start: Some(start),
        }),
    })
}

/// Returns one of each of `dev`'s own six events, in the order of project §5's table, `deployed` whole and then cut, `worker` with its status and then with none, and `said` whole and then cut.
fn dev_events() -> Vec<Event> {
    let refused = Refused::from(&ProgramRefusal::NoSpace);
    let worker = NonZeroU32::MIN;
    let read = NextAction {
        command: "kinegraph releases deployment 2 --server http://127.0.0.1:5463 --space dev"
            .to_owned(),
        description: "Read the deployment that it made.".to_owned(),
    };
    let said = |text: &str, text_cut| {
        Event::Said(SaidEvent {
            untrusted: true,
            worker,
            stream: SaidStream::Err,
            text: text.to_owned(),
            text_cut,
        })
    };
    vec![
        Event::Checked(CheckedEvent {
            untrusted: true,
            found: DocumentRefused {
                count: 0,
                findings: Vec::new(),
            },
        }),
        Event::Deployed(DeployedEvent {
            untrusted: true,
            number: NonZeroU32::MIN.saturating_add(1),
            deployed: Deployed::Changes(vec![json!({"change": "added", "workflow": "refunds"})]),
        }),
        Event::Deployed(DeployedEvent {
            untrusted: true,
            number: NonZeroU32::MIN.saturating_add(1),
            deployed: Deployed::Cut {
                counts: BTreeMap::from([("added".to_owned(), 3)]),
                read,
            },
        }),
        Event::Reloaded(ReloadedEvent {
            untrusted: true,
            workers: 1,
        }),
        Event::Refused(RefusedEvent {
            untrusted: true,
            error: refused.error,
            fix: refused.fix,
        }),
        Event::Worker(WorkerEvent {
            untrusted: true,
            worker,
            status: Some(1),
        }),
        Event::Worker(WorkerEvent {
            untrusted: true,
            worker,
            status: None,
        }),
        said("refunding o1", false),
        said("refund", true),
    ]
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
/// - the first event is `ready` and the last `end`, as the item says, and the names are `ready`, `heartbeat`, `dev`'s own six in the order of project §5's table, and `end`;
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
    assert_eq!(
        names,
        [
            "ready",
            "heartbeat",
            "checked",
            "deployed",
            "reloaded",
            "refused",
            "worker",
            "said",
            "end"
        ]
    );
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

/// The line's schema names each event once in the description of its case, though the sense of each case opens with its name.
///
/// Scenario: the description of each case of the definition `Event` of the line's schema is read.
///
/// Expected behavior:
/// - the first gives the sense of `ready` as its case says it;
/// - no name of an event stands twice in a row before its sense.
#[test]
fn the_description_of_event_names_each_event_once() {
    let schema = schema_at(SCHEMA).unwrap();

    let cases = (schema.pointer("/$defs/Event/anyOf"))
        .and_then(Value::as_array)
        .unwrap();
    let said: Vec<&str> = (cases.iter())
        .filter_map(|case| case.get("description").and_then(Value::as_str))
        .collect();

    assert!(
        said[0].starts_with("`ready`: the line's version and command"),
        "{said:?}"
    );
    for name in EventName::ALL.map(EventName::name) {
        let twice = format!("`{name}`: `{name}`");
        assert!(said.iter().all(|one| !one.contains(&twice)), "{said:?}");
    }
}

/// Each text of `heartbeat` that says for how long nothing else was written says `HEARTBEAT`, in whole seconds.
///
/// Scenario: the sentence that `EventName::description` gives `heartbeat`, and the description that the schema of `EventName` gives its case `heartbeat`, are read.
///
/// Expected behavior:
/// - the sentence says `HEARTBEAT`'s whole seconds;
/// - the schema's description says them too.
#[test]
fn each_text_of_heartbeat_says_its_bound() {
    let seconds = format!("{} seconds", HEARTBEAT.as_secs());
    let schema = serde_json::to_value(schemars::schema_for!(EventName)).unwrap();

    let sentence = EventName::Heartbeat.description();
    let cases = schema["oneOf"].as_array().unwrap();
    let case = (cases.iter())
        .find(|case| case["const"] == "heartbeat")
        .unwrap();
    let described = case["description"].as_str().unwrap();

    assert!(sentence.contains(&seconds), "{sentence}");
    assert!(described.contains(&seconds), "{described}");
}

/// `dev`'s `ready` holds `url`, as `serve`'s does, and `start`, and each of `dev`'s own events writes `event`, `untrusted`, and then the members that project §5's table gives it, in its order: `checked` as `document_refused` holds its findings, `deployed` its `changes` or, past the bound, `counts` and `read`, `worker` its `status` only where it ended with one, and `said` its `text_cut` only where its text is cut.
///
/// Scenario: `dev`'s `ready` and one of each of its own events are written, `deployed`, `worker` and `said` twice each; and the table's rows are read for the names that they give.
///
/// Expected behavior:
/// - `ready` writes `event`, `format_version`, `command`, `untrusted`, `url` and `start`;
/// - each row of the table names its event, in the order of `EventName`;
/// - `checked` writes `count` and `findings`; `deployed` `number` and `changes`, or `number`, `counts` and `read`; `reloaded` `workers`; `refused` `error` and `fix`; `worker` `worker` and `status`, or `worker` alone; `said` `worker`, `stream` and `text`, and `text_cut` where it is cut.
#[test]
fn dev_s_events_write_the_members_of_its_table() {
    let rows: Vec<String> = (PROJECT.lines())
        .filter(|line| line.starts_with("| `"))
        .skip_while(|line| !line.starts_with("| `checked`"))
        .take(6)
        .map(|line| quoted(line)[0].clone())
        .collect();

    let ready = keys(&dev_ready());
    let written: Vec<Vec<String>> = dev_events().iter().map(keys).collect();

    assert_eq!(
        ready,
        [
            "event",
            "format_version",
            "command",
            "untrusted",
            "url",
            "start"
        ]
    );
    assert_eq!(
        rows,
        EventName::ALL
            .into_iter()
            .skip(2)
            .take(6)
            .map(|name| name.name().to_owned())
            .collect::<Vec<_>>()
    );
    let head = |name: &str, members: &[&str]| {
        let mut all = vec!["event".to_owned(), "untrusted".to_owned()];
        all.extend(members.iter().map(|member| (*member).to_owned()));
        (name.to_owned(), all)
    };
    let expected = [
        head("checked", &["count", "findings"]),
        head("deployed", &["number", "changes"]),
        head("deployed", &["number", "counts", "read"]),
        head("reloaded", &["workers"]),
        head("refused", &["error", "fix"]),
        head("worker", &["worker", "status"]),
        head("worker", &["worker"]),
        head("said", &["worker", "stream", "text"]),
        head("said", &["worker", "stream", "text", "text_cut"]),
    ];
    let named: Vec<(String, Vec<String>)> = (dev_events().iter())
        .map(|event| {
            serde_json::to_value(event).unwrap()["event"]
                .as_str()
                .unwrap()
                .to_owned()
        })
        .zip(written)
        .collect();
    assert_eq!(named, expected);
}

/// `dev`'s `ready` and each of its own events pass the definition `Event` of the line's schema; one that lacks a member that its row gives, or holds a value of another form, is refused.
///
/// Scenario: `dev`'s `ready` and one of each of its own events are validated against `Event`; then `ready` with `start` that is no next action, `deployed` with neither `changes` nor `counts`, `said` with no `text`, and `worker` with a `worker` of 0 are validated.
///
/// Expected behavior:
/// - each event passes;
/// - each fault is refused.
#[test]
fn dev_s_events_pass_the_lines_schema() {
    let ready = serde_json::to_value(dev_ready()).unwrap();
    let written: Vec<Value> = (dev_events().iter())
        .map(|event| serde_json::to_value(event).unwrap())
        .collect();

    for event in std::iter::once(&ready).chain(&written) {
        assert_eq!(
            complaints_of_at(SCHEMA, "Event", event),
            Ok(Vec::new()),
            "{event}"
        );
    }
    for planted in [
        with(
            &ready,
            "",
            "start",
            Some(json!("kinegraph runs start refunds")),
        ),
        with(&written[1], "", "changes", None),
        with(&written[7], "", "text", None),
        with(&written[5], "", "worker", Some(json!(0))),
    ] {
        assert_ne!(
            complaints_of_at(SCHEMA, "Event", &planted),
            Ok(Vec::new()),
            "{planted}"
        );
    }
}
