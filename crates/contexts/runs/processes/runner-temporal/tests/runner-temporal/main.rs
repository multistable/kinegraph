// SPDX-License-Identifier: Apache-2.0
//! The Temporal runner's own values, with no Temporal server and no runtime: the ids that it gives Temporal (`ids.rs`), what it issues for each command of a step (`issued.rs`), what it takes of Temporal's outcome of an activity (`outcomes.rs`), and a value as it crosses Temporal (`values.rs`). Each mapping is held by a table, a row for each of its cases.

#[cfg(test)]
mod ids;
#[cfg(test)]
mod issued;
#[cfg(test)]
mod outcomes;
#[cfg(test)]
mod values;

#[cfg(test)]
use std::num::NonZeroU32;

#[cfg(test)]
use access::Space;
#[cfg(test)]
use graphs::{KindName, KindVersion, Name};
#[cfg(test)]
use kinegraph_runner_temporal::{Encoded, JSON_PLAIN};
#[cfg(test)]
use runs::{Attempt, AttemptKey, Instant, JobKey, Pointer, RunId, SecretRead, Tag};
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
