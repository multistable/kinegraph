// SPDX-License-Identifier: Apache-2.0
//! Generated occurrences, commands and states, and the replies of the worker's calls, each read back from what it writes as itself.

use std::fmt::Debug;
use std::num::NonZeroU32;
use std::str::FromStr;
use std::time::Duration;

use graphs::{EngineErrorType, ErrorType, KindName, KindVersion, Name};
use kinegraph_runs::state::TokenId;
use kinegraph_runs::{
    ArrivalId, Attempt, AttemptKey, Command, Edition, Emitted, Ended, Error, Failure, FinishKey,
    Firing, Found, Instant, JobKey, JudgedMessage, Made, Message, MessageFor, MessageVerdict,
    Occurrence, OpenJob, OpenTimer, Pointer, Reached, RunId, SecretRead, Sender, Settled,
    Settlement, Started, State, Status, Tag, Taken, TimerKey, TimerName, Token, Violation,
};
use proptest::collection::{btree_map, btree_set, vec};
use proptest::option::of;
use proptest::prelude::{Just, Strategy, any, prop_oneof};
use proptest::prop_assert_eq;
use proptest::sample::select;
use proptest::test_runner::TestRunner;
use serde_json::{Map, Value};

use crate::literals::{read, written};

mod replies;

/// Returns JSON values of every kind, two deep.
fn values() -> impl Strategy<Value = Value> {
    let leaf = prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::Bool),
        any::<i64>().prop_map(Value::from),
        (-1e9f64..1e9).prop_map(Value::from),
        "\\PC{0,6}".prop_map(Value::String),
    ];
    leaf.prop_recursive(2, 12, 3, |inner| {
        prop_oneof![
            vec(inner.clone(), 0..4).prop_map(Value::Array),
            objects(inner).prop_map(Value::Object),
        ]
    })
}

/// Returns objects of up to three keys, each holding a value of `inner`.
fn objects(inner: impl Strategy<Value = Value>) -> impl Strategy<Value = Map<String, Value>> {
    vec(("\\PC{0,4}", inner), 0..4).prop_map(|pairs| pairs.into_iter().collect())
}

/// Returns texts of any characters, as a key or an id may be.
fn texts() -> impl Strategy<Value = String> {
    "\\PC{0,12}"
}

/// Returns instants from the year 0 to the year 9999, to the nanosecond, each read from its text, which the reader must read.
fn instants() -> impl Strategy<Value = Instant> {
    let date = (0..=9999u16, 1..=12u8, 1..=28u8);
    let time = (
        0..24u8,
        0..60u8,
        0..60u8,
        prop_oneof![Just(0u32), 0..1_000_000_000u32],
    );
    let text = (date, time).prop_map(|((year, month, day), (hour, minute, second, nanos))| {
        let fraction = format!(".{nanos:09}");
        let fraction = fraction.trim_end_matches('0').trim_end_matches('.');
        format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}{fraction}Z")
    });
    text.prop_map(|text| text.parse().unwrap())
}

/// Returns names of the form of a space's, read as `T`, a space's name or a secret's, which the reader must read.
fn named_as_a_space<T: FromStr<Err: Debug> + Debug>() -> impl Strategy<Value = T> {
    "[a-z0-9]{1,4}([-_][a-z0-9]{1,4}){0,2}".prop_map(|text| text.parse().unwrap())
}

/// Returns error types of two or three parts.
fn error_types() -> impl Strategy<Value = ErrorType> {
    "[a-z][a-z0-9_]{0,3}(\\.[a-z][a-z0-9_]{0,3}){1,2}".prop_map(ErrorType)
}

/// Returns failures, with and without details and a wait, the wait in milliseconds, as seconds write it exactly enough.
fn failures() -> impl Strategy<Value = Failure> {
    let wait = of((0..86_400_000u64).prop_map(Duration::from_millis));
    (errors(), any::<bool>(), wait).prop_map(|(error, retryable, retry_after_seconds)| Failure {
        error,
        retryable,
        retry_after_seconds,
    })
}

/// Returns failures that the engine makes of an attempt: one of the error types that such a failure may name, which [`EngineErrorType::in_a_made_failure`] says, with a violation as its details or none, and either word on another attempt and a wait or none, of which [`Made::new`] keeps those that errors §3.1 states.
fn made() -> impl Strategy<Value = Made> {
    let types = select(
        (EngineErrorType::ALL.into_iter())
            .filter(|engine_type| engine_type.in_a_made_failure())
            .collect::<Vec<_>>(),
    );
    let violation = (texts(), texts()).prop_map(|(key, expected)| {
        Violation {
            at: Pointer::root().key(&key),
            expected,
            found: Found::Missing,
        }
        .details()
    });
    let wait = of((0..86_400_000u64).prop_map(Duration::from_millis));
    (types, texts(), of(violation), any::<bool>(), wait).prop_filter_map(
        "a failure that errors §3.1 states",
        |(engine_type, message, details, retryable, retry_after_seconds)| {
            Made::new(Failure {
                error: Error {
                    error_type: engine_type.error_type(),
                    message,
                    details,
                },
                retryable,
                retry_after_seconds,
            })
            .ok()
        },
    )
}

/// Returns errors, with and without details.
fn errors() -> impl Strategy<Value = Error> {
    (error_types(), texts(), of(objects(values()))).prop_map(|(error_type, message, details)| {
        Error {
            error_type,
            message,
            details,
        }
    })
}

/// Returns occurrences of the five kinds.
fn occurrences() -> impl Strategy<Value = Occurrence> {
    let started = (
        texts(),
        "[A-Za-z0-9_-]{1,8}",
        values(),
        values(),
        named_as_a_space(),
    )
        .prop_map(|(run, trigger, event, input, space)| {
            Occurrence::Started(Started {
                run: RunId(run),
                trigger: Name(trigger),
                event,
                input,
                space,
            })
        });
    let settlements = prop_oneof![
        values().prop_map(|result| Settled::Given(Settlement::Result(result))),
        failures().prop_map(|failure| Settled::Given(Settlement::Failure(failure))),
        made().prop_map(Settled::Made),
        Just(Settled::Nothing),
    ];
    let settled = (texts(), settlements).prop_map(|(key, settlement)| Occurrence::AttemptSettled {
        key: AttemptKey(key),
        settlement,
    });
    let fired = texts().prop_map(|key| Occurrence::TimerFired { key: TimerKey(key) });
    let emitted =
        (texts(), firings(), names(), values()).prop_map(|(id, firing, port, payload)| {
            Occurrence::Emitted(Emitted {
                id: ArrivalId(id),
                firing,
                port,
                payload,
            })
        });
    let message =
        (texts(), names(), values(), texts()).prop_map(|(id, receive, payload, principal)| {
            Occurrence::Message(Message {
                id: ArrivalId(id),
                r#for: MessageFor::Receive(receive),
                payload,
                sender: Sender::Principal(principal),
            })
        });
    prop_oneof![started, settled, fired, emitted, message]
}

/// Returns reads of a secret, each at a key of the configuration.
fn secrets() -> impl Strategy<Value = SecretRead> {
    (named_as_a_space(), "/[a-z]{1,4}")
        .prop_filter_map("a position inside the configuration", |(name, at)| {
            SecretRead::new(name, at.parse().ok()?)
        })
}

/// Returns attempts at a firing's work, each read of a secret at a key of the configuration.
fn attempts() -> impl Strategy<Value = Attempt> {
    let firing = (
        texts(),
        texts(),
        any::<NonZeroU32>(),
        "[A-Za-z0-9_-]{1,8}",
        texts(),
    );
    let kind = ("[a-z]{1,4}\\.[a-z]{1,6}", "[A-Za-z0-9_.-]{1,6}");
    let work = (
        objects(values()),
        vec(secrets(), 0..3),
        any::<NonZeroU32>(),
        instants(),
    );
    (firing, kind, work).prop_map(
        |((key, job, attempt, node, tag), (kind, version), (config, secrets, timeout, at))| {
            Attempt {
                key: AttemptKey(key),
                job: JobKey(job),
                attempt,
                node: Name(node),
                tag: Tag(tag),
                kind: KindName(kind),
                version: KindVersion(version),
                config,
                secrets,
                timeout_seconds: timeout,
                not_before: at,
            }
        },
    )
}

/// Returns commands of the four kinds, and a run's end of each of its three statuses.
fn commands() -> impl Strategy<Value = Command> {
    let timer = (texts(), instants()).prop_map(|(key, at)| Command::SetTimer {
        key: TimerKey(key),
        at,
    });
    let error = errors().prop_map(|error| Ended::Failed { error });
    let ended = prop_oneof![
        values().prop_map(|output| Ended::Completed { output }),
        error,
        Just(Ended::Cancelled),
    ];
    let finish = (texts(), ended).prop_map(|(key, ended)| Command::Finish {
        key: FinishKey(key),
        ended,
    });
    let cancel = texts().prop_map(|key| Command::Cancel { key: JobKey(key) });
    prop_oneof![attempts().prop_map(Command::Run), cancel, timer, finish]
}

/// Each occurrence is read back from what it writes as itself.
///
/// Scenario: 256 generated occurrences of the four kinds, with texts of any characters, values of every kind, and failures with and without details and a wait, are written as JSON and read back.
///
/// Expected behavior:
/// - each reads back as the occurrence that was written.
#[test]
fn each_occurrence_reads_back_as_it_was_written() {
    TestRunner::default()
        .run(&occurrences(), |occurrence| {
            prop_assert_eq!(read::<Occurrence>(&written(&occurrence)), Some(occurrence));
            Ok(())
        })
        .unwrap();
}

/// Each command is read back from what it writes as itself.
///
/// Scenario: 256 generated commands of the four kinds, with instants from the year 0 to 9999 to the nanosecond, and a run's end of each of its three statuses, are written as JSON and read back.
///
/// Expected behavior:
/// - each reads back as the command that was written.
#[test]
fn each_command_reads_back_as_it_was_written() {
    TestRunner::default()
        .run(&commands(), |command| {
            prop_assert_eq!(read::<Command>(&written(&command)), Some(command));
            Ok(())
        })
        .unwrap();
}

/// Returns node's names, as a document writes them.
fn names() -> impl Strategy<Value = Name> {
    "[A-Za-z0-9_-]{1,8}".prop_map(Name)
}

/// Returns firings of three nodes, so that firings share a node, whose names hold an upper-case letter, a digit, `-` and `_` among them, each under a tag that is a text which looks like a written list: a flat list of up to three names and indexes. The format holds a tag as text and does not know its form.
fn firings() -> impl Strategy<Value = Firing> {
    let step = prop_oneof![
        "[a-z]{1,4}".prop_map(Value::from),
        (0_u32..20).prop_map(Value::from),
    ];
    let tag = vec(step, 0..4).prop_map(|steps| Value::Array(steps).to_string());
    let node = select(vec!["Check_2", "a-b", "z"]);
    (node, tag).prop_map(|(node, tag)| Firing {
        node: Name(node.to_owned()),
        tag: Tag(tag),
    })
}

/// Returns what a firing has reached, in each of the seven phases, with up to three active ports and with errors with and without details.
fn reached() -> impl Strategy<Value = Reached> {
    prop_oneof![
        Just(Reached::Pending),
        Just(Reached::Running),
        btree_set(names(), 0..4).prop_map(|ports| Reached::Succeeded { ports }),
        errors().prop_map(|error| Reached::Failed { error }),
        Just(Reached::Skipped),
        Just(Reached::UpstreamFailed),
        Just(Reached::Cancelled),
    ]
}

/// Returns messages as a state holds them, of a few ids, so that two share one, each with one of the seven verdicts.
fn judged() -> impl Strategy<Value = JudgedMessage> {
    let verdict = select(vec![
        MessageVerdict::RunEnded,
        MessageVerdict::NoReceive,
        MessageVerdict::Violated,
        MessageVerdict::Duplicate,
        MessageVerdict::Taken,
        MessageVerdict::Full,
        MessageVerdict::Admitted,
    ]);
    ("[ab]?", verdict).prop_map(|(id, verdict)| JudgedMessage {
        id: ArrivalId(id),
        verdict,
    })
}

/// Returns ids that a state holds as taken, of the three kinds, each of any text.
fn taken() -> impl Strategy<Value = Taken> {
    prop_oneof![
        texts().prop_map(|key| Taken::AttemptSettled {
            key: AttemptKey(key)
        }),
        texts().prop_map(|key| Taken::TimerFired { key: TimerKey(key) }),
        texts().prop_map(|id| Taken::Arrival { id: ArrivalId(id) }),
    ]
}

/// Returns states, with up to three of each part that is held by a key, and up to three tokens, each made from texts of any characters, a revision's digest read from its text, which the reader must read, and a status of each of the four that a state holds.
fn states() -> impl Strategy<Value = State> {
    let run = (
        "[0-9a-f]{64}",
        texts(),
        named_as_a_space(),
        instants(),
        names(),
        values(),
    );
    let id = prop_oneof![
        Just(TokenId::Firing),
        texts().prop_map(|id| TokenId::Arrival(ArrivalId(id))),
    ];
    let token = (id, firings(), names(), values()).prop_map(|(id, firing, port, payload)| Token {
        id,
        node: firing.node,
        port,
        tag: firing.tag,
        payload,
    });
    let job = (
        firings(),
        any::<NonZeroU32>(),
        objects(values()),
        vec(secrets(), 0..3),
    )
        .prop_map(|(firing, attempt, config, secrets)| OpenJob {
            firing,
            attempt,
            config,
            secrets,
        });
    let timer = (firings(), instants(), instants()).prop_map(|(firing, set_at, at)| OpenTimer {
        name: TimerName::Wait,
        firing,
        set_at,
        at,
    });
    let status = prop_oneof![
        Just(Status::Running),
        Just(Status::Completed),
        Just(Status::Failed),
        Just(Status::Cancelled),
    ];
    let held = (
        btree_map(firings(), reached(), 0..9),
        vec(token, 0..9),
        btree_set(taken(), 0..9),
        btree_map(texts().prop_map(JobKey), job, 0..9),
        btree_map(texts().prop_map(TimerKey), timer, 0..9),
        btree_map(names(), any::<NonZeroU32>(), 0..4),
        vec(judged(), 0..5),
        status,
    );
    (run, held).prop_map(
        |(
            (digits, id, space, started_at, trigger, input),
            (firings, tokens, taken, jobs, timers, admitted, messages, status),
        )| {
            State {
                edition: Edition::One,
                revision: format!("sha256:{digits}").parse().unwrap(),
                run: RunId(id),
                space,
                started_at,
                trigger,
                input,
                firings,
                tokens,
                taken,
                jobs,
                timers,
                admitted,
                messages,
                status,
            }
        },
    )
}

/// Each state is read back from what it writes as itself.
///
/// Scenario: 256 generated states are written as JSON text and read back from it. Each holds up to eight firings, of three nodes so that firings share a node, in any phase, under tags that are texts which look like written lists of names and indexes; up to eight tokens, with a firing's id or an arrival's, taken ids, open jobs and open timers, keys of any characters; how many messages up to three receives admitted, and up to four messages with their verdicts, two of one id among them; and one of the four statuses that a state holds.
///
/// Expected behavior:
/// - each is read back from its text, which the exact reader takes, as the state that was written.
#[test]
fn each_state_reads_back_as_it_was_written() {
    TestRunner::default()
        .run(&states(), |state| {
            let text = serde_json::to_string(&state).ok();
            let read = text.and_then(|text| serde_json::from_str::<State>(&text).ok());
            prop_assert_eq!(read, Some(state));
            Ok(())
        })
        .unwrap();
}
