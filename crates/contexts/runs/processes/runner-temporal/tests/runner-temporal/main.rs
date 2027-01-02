// SPDX-License-Identifier: Apache-2.0
//! The Temporal runner's own values, with no Temporal server and no runtime: the ids that it gives Temporal (`ids.rs`), what it issues for each command of a step (`issued.rs`), what it takes of Temporal's outcome of an activity (`outcomes.rs`), and of the failure of a job of a type that its worker does not name (`unnamed.rs`), and a value as it crosses Temporal (`values.rs`). Each mapping is held by a table, a row for each of its cases.
//!
//! The program, on Temporal's development server (`carried.rs`), what it asks Temporal for, read from its history (`history.rs`), and what the server's activities say of a try that fails (`lines.rs`), over what `temporal.rs` hands a test: the server, which `dev/server.rs` starts, its process as `dev/process.rs` starts it, with no type of Temporal's, for the host's tests too, its client, the time limit of each test, which says the step where it passed (`dev/limits.rs`), the ports' adapters in memory, each included by its path, behind `stored.rs`, which can lose a write of the record, and `deployed.rs`, which can fail a reading of revisions; the lines said, which starting's tests keep (`said.rs`); and the server's own worker. What the rig itself holds: a server's port, which stays its test's own (`dev/ports.rs`), and what a test that fails says (`dev/failing.rs`).
//!
//! The runner made from plain values, and its serving, on one thread (`serving.rs`), on a clock that the test moves, which the runner port's tests keep (`moved.rs`); and what the serving says of a try that fails, with no Temporal server, over what stands in for one that refuses (`serving/`).
//!
//! The runners' suite and their suite of messages on the development server (`suite.rs`), through `driver.rs`, which runs each case on a server of its own, settles each attempt as the case says, and hands the run each message at the case's place.

extern crate access as kinegraph_access;
extern crate deployments as kinegraph_deployments;
extern crate graphs as kinegraph_graphs;
extern crate kept_deployments as kinegraph_kept_deployments;
extern crate kept_runs as kinegraph_kept_runs;
extern crate kept_starts as kinegraph_kept_starts;
extern crate releases as kinegraph_releases;
extern crate runner as kinegraph_runner;
extern crate runs as kinegraph_runs;
extern crate starting as kinegraph_starting;

#[cfg(test)]
mod carried;
#[cfg(test)]
mod deployed;
#[cfg(test)]
#[path = "dev/failing.rs"]
mod dev_failing;
#[cfg(test)]
#[path = "dev/ports.rs"]
mod dev_ports;
#[cfg(test)]
#[path = "dev/process.rs"]
#[expect(
    dead_code,
    reason = "these tests find the server ready by a client of Temporal's, and wait on no connection alone"
)]
mod dev_process;
#[cfg(test)]
#[path = "dev/server.rs"]
mod dev_server;
#[cfg(test)]
mod driver;
#[cfg(test)]
mod history;
#[cfg(test)]
mod ids;
#[cfg(test)]
mod issued;
#[cfg(test)]
#[path = "../../../../../releases/ports/kept-deployments/tests/kept-deployments/keeping.rs"]
#[expect(
    dead_code,
    reason = "these tests keep deployments with none of its faults"
)]
mod keeping_deployments;
#[cfg(test)]
#[path = "../../../../ports/kept-starts/tests/kept-starts/keeping.rs"]
#[expect(dead_code, reason = "these tests keep starts with none of its faults")]
mod keeping_starts;
#[cfg(test)]
#[path = "../../../../../releases/domain/deployments/tests/deployments/kept_texts.rs"]
#[expect(
    dead_code,
    reason = "these tests keep the revisions of the runners' cases, whose texts are written already"
)]
mod kept_texts;
#[cfg(test)]
#[path = "dev/limits.rs"]
mod limits;
#[cfg(test)]
mod lines;
#[cfg(test)]
#[path = "../../../../ports/runner/tests/runner/moved.rs"]
mod moved;
#[cfg(test)]
mod outcomes;
#[cfg(test)]
#[path = "../../../../ports/kept-runs/tests/kept-runs/keeping.rs"]
mod records;
#[cfg(test)]
#[path = "../../../../application/starting/tests/starting/said.rs"]
mod said;
#[cfg(test)]
mod serving;
#[cfg(test)]
mod stored;
#[cfg(test)]
mod suite;
#[cfg(test)]
mod temporal;
#[cfg(test)]
mod unnamed;
#[cfg(test)]
mod values;

#[cfg(test)]
use std::num::NonZeroU32;

#[cfg(test)]
use access::Space;
#[cfg(test)]
use graphs::{KindName, KindVersion, Name};
#[cfg(test)]
use kinegraph_runner_temporal::Encoded;
#[cfg(test)]
use runs::{Attempt, AttemptKey, Instant, JSON_PLAIN, JobKey, Pointer, RunId, SecretRead, Tag};
#[cfg(test)]
use serde_json::json;

/// Returns the space `shop`.
#[cfg(test)]
pub(crate) fn shop() -> Space {
    "shop".parse().unwrap()
}

/// Returns the id of a run.
#[cfg(test)]
pub(crate) fn run() -> RunId {
    RunId("0193f0a1-7c2e-7d4a-9b1e-2f6c8d0e4a51".to_owned())
}

/// Returns the instant that `text` writes.
#[cfg(test)]
pub(crate) fn instant(text: &str) -> Instant {
    text.parse().unwrap()
}

/// Returns the first attempt at the refund of the thin workflow, of the kind `kind`: 150 cents, the key `shop_key` read into `/key`, 30 seconds to take, and not to start before 09:30.
#[cfg(test)]
pub(crate) fn attempt_of(kind: &str) -> Attempt {
    let secret = SecretRead::new("shop_key".parse().unwrap(), Pointer::root().key("key"));
    let config = json!({"cents": 150, "key": null});
    Attempt {
        key: AttemptKey("refund/main/1".to_owned()),
        job: JobKey("refund/main".to_owned()),
        attempt: NonZeroU32::new(1).unwrap(),
        node: Name("refund".to_owned()),
        tag: Tag("main".to_owned()),
        kind: KindName(kind.to_owned()),
        version: KindVersion("1".to_owned()),
        config: config.as_object().unwrap().clone(),
        secrets: vec![secret.unwrap()],
        timeout_seconds: NonZeroU32::new(30).unwrap(),
        not_before: instant("2026-12-25T09:30:00Z"),
    }
}

/// The encoding by which Temporal's libraries name bytes that are not JSON: `binary/plain`.
#[cfg(test)]
pub(crate) const BINARY: &[u8] = b"binary/plain";

/// Returns the text `text` as it crosses Temporal, encoded as plain JSON.
#[cfg(test)]
pub(crate) fn plain(text: &str) -> Encoded {
    encoded_as(JSON_PLAIN, text)
}

/// Returns the text `text` as it crosses Temporal, encoded as `encoding`.
#[cfg(test)]
pub(crate) fn encoded_as(encoding: &[u8], text: &str) -> Encoded {
    Encoded {
        encoding: encoding.to_vec(),
        data: text.as_bytes().to_vec(),
    }
}
