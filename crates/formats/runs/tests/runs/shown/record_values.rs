// SPDX-License-Identifier: Apache-2.0
//! Parts of a run's record of every case that its types hold, built once for the test programs that mount them: the runs crate's asserts their JSON, the output crate's the schema's verdict on it, the rehearsals crate's puts a record in what a rehearsal gives, and the rehearsal reader's mounts them too; that program's crate has no `serde`, so nothing here may need it.

use std::collections::BTreeMap;
use std::num::{NonZeroU32, NonZeroU64};
use std::time::Duration;

use graphs::{ErrorType, KindAndVersion, Name, WorkflowName};
use kinegraph_runs::record::{
    Attempt, Firing, Message, Open, OutsideWork, Phase, Record, Run, Status, Token, TokenId,
    Worker, WrittenBy,
};
use kinegraph_runs::{
    ArrivalId, Edition, Error, Failure, Instant, JobKey, Labels, MessageFor, MessageVerdict, RunId,
    SecretRead, Sender, StartKey, Tag, TimerKey, TimerName,
};
use pointer::Pointer;
use serde_json::{Map, Value, json};

/// The key of the job that the values name: the work of `refund`'s firing under the root tag.
pub(crate) const JOB: &str = r#"["rehearsal",["refund",[]]]"#;

/// Returns the instant that `text` writes; the values write only instants that are.
pub(crate) fn instant(text: &str) -> Instant {
    text.parse().unwrap()
}

/// Returns the record's number `number`; the values name only numbers from 1.
fn number(number: u64) -> NonZeroU64 {
    NonZeroU64::new(number).unwrap()
}

/// Returns the name `name`.
pub(crate) fn name(name: &str) -> Name {
    Name(name.to_owned())
}

/// Returns an error of `error_type` with `message`, and no details.
fn error(error_type: &str, message: &str) -> Error {
    Error {
        error_type: ErrorType(error_type.to_owned()),
        message: message.to_owned(),
        details: None,
    }
}

/// Returns the run's own fields of the run `rehearsal` of `refunds`, as `status` and `open` leave them, started by `rehearsal` with the key `order-42` and the label `team` of `billing`, last changed at the record's number 3: of edition 1, or of none where it is `pending`, which takes its edition at its first step (versions §2).
pub(crate) fn run(status: Status, open: Vec<Open>) -> Run {
    let edition = match status {
        Status::Pending => None,
        Status::Running
        | Status::Completed {
            output: _,
            ended_at: _,
        }
        | Status::Failed {
            error: _,
            ended_at: _,
        }
        | Status::Cancelled { ended_at: _ } => Some(Edition::One),
    };
    Run {
        run: RunId("rehearsal".to_owned()),
        workflow: WorkflowName::written("refunds").unwrap(),
        revision: format!("sha256:{}", "a".repeat(64)).parse().unwrap(),
        edition,
        status,
        written_by: WrittenBy::Machine,
        trigger: name("start"),
        started_by: Some("rehearsal".to_owned()),
        key: StartKey::new("order-42".to_owned()),
        labels: Labels::new(BTreeMap::from([(
            "team".parse().unwrap(),
            "billing".to_owned(),
        )]))
        .unwrap(),
        input: json!({"cents": 150}),
        started_at: instant("2026-12-22T09:30:00Z"),
        open,
        changed: number(3),
    }
}

/// Returns the run's own fields of a run that is running and waits for `refund`'s job and `pause`'s timer.
pub(crate) fn running_run() -> Run {
    run(
        Status::Running,
        vec![
            Open::Job {
                node: name("refund"),
                tag: Tag("[]".to_owned()),
                key: JobKey(JOB.to_owned()),
                kind: KindAndVersion("shop.refund@1".to_owned()),
                handed_out: false,
            },
            Open::Timer {
                node: name("pause"),
                tag: Tag("[]".to_owned()),
                key: TimerKey(r#"["rehearsal",["pause",[]],"wait",1]"#.to_owned()),
                name: TimerName::Wait,
                at: instant("2026-12-22T10:30:00Z"),
            },
        ],
    )
}

/// Returns the run's own fields of each ending that the types hold: completed with an output, failed, and cancelled, each with nothing open, and of a run with no key and no `started_by`.
pub(crate) fn ended_runs() -> [Run; 4] {
    let ended_at = instant("2026-12-22T09:31:00Z");
    let mut bare = run(
        Status::Completed {
            output: json!({}),
            ended_at,
        },
        Vec::new(),
    );
    bare.key = None;
    bare.started_by = None;
    bare.labels = Labels::default();
    [
        run(
            Status::Completed {
                output: json!({"refunded": true}),
                ended_at,
            },
            Vec::new(),
        ),
        run(
            Status::Failed {
                error: error("run.unanswered_failure", "a firing failed"),
                ended_at,
            },
            Vec::new(),
        ),
        run(Status::Cancelled { ended_at }, Vec::new()),
        bare,
    ]
}

/// Returns the work of `refund`'s firing: its configuration with the position that a secret fills empty, the read of that secret, and `attempts`.
fn work(attempts: Vec<Attempt>) -> OutsideWork {
    let mut config = Map::new();
    config.insert("order".to_owned(), json!("o1"));
    config.insert("token".to_owned(), Value::Null);
    let secret = "refund_token".parse().unwrap();
    OutsideWork {
        config,
        secrets: vec![SecretRead::new(secret, Pointer::root().key("token")).unwrap()],
        attempts,
    }
}

/// Returns a firing of `node` under the root tag in `phase`, with `work` where it has some, last changed at the record's number 2.
pub(crate) fn firing(node: &str, phase: Phase, work: Option<OutsideWork>) -> Firing {
    Firing {
        node: name(node),
        tag: Tag("[]".to_owned()),
        phase,
        work,
        changed: number(2),
    }
}

/// Returns the attempts of `refund`'s firings: its first, open, ready at 09:30 and not handed out; its first, handed out to `w1` of `b1` at 09:30:00.25, which failed at 09:30:01 with a wait of 2 seconds; and its second, ready at 09:30:03, handed out to `w2` of `b1` at 09:30:04, which ended at 09:30:05.5.
fn attempts() -> [Attempt; 3] {
    let started_at = instant("2026-12-22T09:30:00Z");
    let first = NonZeroU32::MIN;
    let open = Attempt {
        attempt: first,
        worker: None,
        ready_at: started_at,
        handed_out_at: None,
        ended_at: None,
        failure: None,
    };
    let worker = |name: &str| {
        Some(Worker {
            name: name.to_owned(),
            build: "b1".to_owned(),
        })
    };
    let failed = Attempt {
        attempt: first,
        worker: worker("w1"),
        ready_at: started_at,
        handed_out_at: Some(instant("2026-12-22T09:30:00.25Z")),
        ended_at: Some(instant("2026-12-22T09:30:01Z")),
        failure: Some(Failure {
            error: error("shop.busy", "the shop is busy"),
            retryable: true,
            retry_after_seconds: Some(Duration::from_secs(2)),
        }),
    };
    let second = Attempt {
        attempt: first.saturating_add(1),
        worker: worker("w2"),
        ready_at: instant("2026-12-22T09:30:03Z"),
        handed_out_at: Some(instant("2026-12-22T09:30:04Z")),
        ended_at: Some(instant("2026-12-22T09:30:05.5Z")),
        failure: None,
    };
    [open, failed, second]
}

/// Returns a firing of each phase: pending; `refund` running with its first attempt open, ready and not handed out; `refund` succeeded on `main` after an attempt handed out to `w1` that failed with a wait, and one handed out to `w2` that ended; a transform failed; skipped; failed because of what came before it; cancelled after it had started; and cancelled before it had.
pub(crate) fn firings() -> [Firing; 8] {
    let started_at = instant("2026-12-22T09:30:00Z");
    let ended_at = instant("2026-12-22T09:30:05.5Z");
    let [open, failed, second] = attempts();
    [
        firing("pause", Phase::Pending, None),
        firing(
            "refund",
            Phase::Running { started_at },
            Some(work(vec![open])),
        ),
        firing(
            "refund",
            Phase::Succeeded {
                ports: [name("main")].into(),
                started_at,
                ended_at,
            },
            Some(work(vec![failed, second])),
        ),
        firing(
            "total",
            Phase::Failed {
                error: error("expression.failed", "an expression failed"),
                started_at,
                ended_at: started_at,
            },
            None,
        ),
        firing("notify", Phase::Skipped, None),
        firing("receipt", Phase::UpstreamFailed, None),
        firing(
            "pause",
            Phase::Cancelled {
                started_at: Some(started_at),
                ended_at,
            },
            None,
        ),
        firing(
            "notify",
            Phase::Cancelled {
                started_at: None,
                ended_at,
            },
            None,
        ),
    ]
}

/// Returns the token that `total` emitted on `main`, added at the record's number 2.
pub(crate) fn token() -> Token {
    Token {
        id: TokenId(r#"[["total",[]],"main"]"#.to_owned()),
        node: name("total"),
        tag: Tag("[]".to_owned()),
        port: name("main"),
        payload: json!({"value": 300}),
        at: instant("2026-12-22T09:30:00Z"),
        changed: number(2),
    }
}

/// Returns a message of each verdict that a live run gives, from `ana`, added at the record's number 2: `m1`, which `nudge` admitted; `m2`, for `nowhere`, no receive of the run; `m3`, whose payload does not pass; `m1` again; `m4`, for `once`, which takes one message and has taken it; and `m5`, for `nudge` at its cap, whose payload is null.
pub(crate) fn messages() -> [Message; 6] {
    let message = |id: &str, receive: &str, verdict, payload| Message {
        id: ArrivalId(id.to_owned()),
        r#for: MessageFor::Receive(name(receive)),
        sender: Sender::Principal("ana".to_owned()),
        verdict,
        at: instant("2026-12-22T09:30:00Z"),
        payload,
        changed: number(2),
    };
    let cents = Some(json!({"cents": 150}));
    [
        message("m1", "nudge", MessageVerdict::Admitted, None),
        message("m2", "nowhere", MessageVerdict::NoReceive, cents.clone()),
        message(
            "m3",
            "nudge",
            MessageVerdict::Violated,
            Some(json!({"cents": "ten"})),
        ),
        message("m1", "nudge", MessageVerdict::Duplicate, cents.clone()),
        message("m4", "once", MessageVerdict::Taken, cents),
        message("m5", "nudge", MessageVerdict::Full, Some(Value::Null)),
    ]
}

/// Returns the whole record whose run's own fields are `run`: at the number 3, with the firings of [`firings`]'s first two and [`token`], and no message.
pub(crate) fn record(run: Run) -> Record {
    let [pending, running, ..] = firings();
    Record {
        number: number(3),
        run,
        firings: vec![pending, running],
        tokens: vec![token()],
        messages: Vec::new(),
    }
}
