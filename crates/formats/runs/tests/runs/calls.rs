// SPDX-License-Identifier: Apache-2.0
//! Values of every type of the worker's calls, each with what may be left out left out and each with every field given, and how a value is written as JSON, built once for the two crates whose tests write them: the runs crate asserts their JSON, and the output crate the schema's verdict on it.

use std::num::NonZeroU32;
use std::time::Duration;

use access::Space;
use found::Found;
use graphs::{ErrorType, KindAndVersion, KindName, KindVersion, Name, One};
use kinegraph_runs::{
    Beat, BeatReply, BeatVerdict, Error, Failure, Job, JobKey, MaxJobs, RunId, SecretRead, Settle,
    SettleReply, Settlement, Tag, Take, TakeReply, Violation, WaitSeconds, Work,
};
use pointer::Pointer;
use serde_json::{Map, json};

/// The key of the job that the values name: the work of `refund`'s firing under the root tag. The literals of the commands and of the state name it too.
pub(crate) const JOB: &str = r#"["run-1",["refund",[]]]"#;

/// Returns what a value writes as JSON, or null where it cannot be written.
pub(crate) fn written<T: serde::Serialize>(value: &T) -> serde_json::Value {
    serde_json::to_value(value).unwrap_or(serde_json::Value::Null)
}

/// Returns the first attempt's number.
fn first() -> NonZeroU32 {
    NonZeroU32::MIN
}

/// Returns a `take` that waits for no job.
pub(crate) fn bare_take() -> Take {
    Take {
        protocol: One,
        name: "refunds-1".to_owned(),
        build: "4fc4313".to_owned(),
        kinds: vec![KindAndVersion("shop.refund@1".to_owned())],
        max_jobs: MaxJobs::FEWEST,
        wait_seconds: None,
    }
}

/// Returns a `take` with every field given: two kinds, and a wait.
pub(crate) fn take() -> Take {
    Take {
        kinds: vec![
            KindAndVersion("shop.refund@1".to_owned()),
            KindAndVersion("shop.refund@2".to_owned()),
        ],
        max_jobs: MaxJobs::MOST,
        wait_seconds: Some(WaitSeconds::MOST),
        ..bare_take()
    }
}

/// Returns an attempt at an effect's work in a space, with the connection and the secrets given or not.
fn job(space: Space, connection: Option<&str>, secrets: Vec<SecretRead>) -> Job {
    let config = json!({"order": "A-1", "amount": 12.5, "key": null});
    Job {
        key: JobKey(JOB.to_owned()),
        attempt: first(),
        space,
        work: Work::Effect {
            kind: KindName("shop.refund".to_owned()),
            version: KindVersion("1".to_owned()),
            run: RunId("run-1".to_owned()),
            node: Name("refund".to_owned()),
            tag: Tag("[]".to_owned()),
            config: config.as_object().cloned().unwrap_or_else(Map::new),
            connection: connection.and_then(|name| name.parse().ok()),
            secrets,
        },
        deadline: "2026-12-20T23:00:30Z".parse().unwrap(),
        trace: "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01".to_owned(),
    }
}

/// Returns an attempt at an effect's work in a space that names no connection and reads no secret.
pub(crate) fn bare_job(space: Space) -> Job {
    job(space, None, Vec::new())
}

/// Returns an attempt at an effect's work in a space with every field given: a connection, and one secret read. A name that is no secret's would leave the list empty, which the tests of what it writes would see.
pub(crate) fn full_job(space: Space) -> Job {
    let secret = "shop_key"
        .parse()
        .ok()
        .and_then(|name| SecretRead::new(name, Pointer::root().key("key")));
    job(space, Some("shop-eu"), secret.into_iter().collect())
}

/// Returns what `take` answers with two attempts in a space: one bare, and one with every field given.
pub(crate) fn take_reply(space: &Space) -> TakeReply {
    TakeReply {
        jobs: vec![bare_job(space.clone()), full_job(space.clone())],
    }
}

/// Returns a `beat` for the first attempt.
pub(crate) fn beat() -> Beat {
    Beat {
        protocol: One,
        key: JobKey(JOB.to_owned()),
        attempt: first(),
    }
}

/// Returns what `beat` answers, one of each verdict.
pub(crate) fn beat_replies() -> [BeatReply; 3] {
    [BeatVerdict::GoOn, BeatVerdict::Stop, BeatVerdict::Unknown]
        .map(|verdict| BeatReply { verdict })
}

/// Returns a failure with what may be left out left out.
pub(crate) fn bare_failure() -> Failure {
    Failure {
        error: Error {
            error_type: ErrorType("attempt.crashed".to_owned()),
            message: "the kind's code ended in an error".to_owned(),
            details: None,
        },
        retryable: true,
        retry_after_seconds: None,
    }
}

/// Returns a failure with every field given.
pub(crate) fn full_failure() -> Failure {
    Failure {
        error: Error {
            error_type: ErrorType("shop.busy".to_owned()),
            message: "the shop asked to wait".to_owned(),
            details: json!({"queue": 3}).as_object().cloned(),
        },
        retryable: true,
        retry_after_seconds: Some(Duration::from_millis(1500)),
    }
}

/// Returns a `settle` of the first attempt with each settlement: a result, a bare failure, and a failure with every field given.
pub(crate) fn settles() -> [Settle; 3] {
    [
        Settlement::Result(json!({"refund": "R-9"})),
        Settlement::Failure(bare_failure()),
        Settlement::Failure(full_failure()),
    ]
    .map(|settlement| Settle {
        key: JobKey(JOB.to_owned()),
        attempt: first(),
        settlement,
    })
}

/// Returns a violation.
pub(crate) fn violation() -> Violation {
    Violation {
        at: Pointer::root().key("refund"),
        expected: "text".to_owned(),
        found: Found::Number,
    }
}

/// Returns what `settle` answers, one of each verdict.
pub(crate) fn settle_replies() -> [SettleReply; 4] {
    [
        SettleReply::Accepted,
        SettleReply::Ended,
        SettleReply::Unknown,
        SettleReply::Violated(violation()),
    ]
}
