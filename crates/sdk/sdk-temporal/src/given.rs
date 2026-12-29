// SPDX-License-Identifier: Apache-2.0
//! What the tests beside the modules share: a job as Temporal hands it over, an instant, a runtime of one thread, a folder for a test's files, and the lines that the worker said, which the tests of `kinegraph-sdk` keep.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use serde_json::{Value, json};
use temporalio_common::data_converters::RawValue;
use temporalio_common::protos::temporal::api::common::v1::Payload;

#[path = "../../sdk/tests/sdk/aids/said.rs"]
mod said;

pub(crate) use said::said;

/// Returns what a future gives, run to its end on a runtime of one thread whose clock stands still, and moves to the next wait's end wherever nothing else is to be done.
pub(crate) fn ran<F: Future>(work: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .start_paused(true)
        .build()
        .unwrap()
        .block_on(work)
}

/// Returns the job `key` of `shop.order@1` as Temporal hands it over: with no `deadline`.
pub(crate) fn job(key: &str) -> Value {
    json!({
        "key": key,
        "attempt": 1,
        "kind": "shop.order",
        "version": "1",
        "run": "r1",
        "node": "n1",
        "tag": "t1",
        "space": "shop",
        "given": {"config": {"order_id": "o1"}},
        "secrets": [],
        "trace": format!("00-{}-{}-01", "1".repeat(32), "2".repeat(16)),
    })
}

/// Returns a payload of the encoding and the data given.
pub(crate) fn payload(encoding: &str, data: &str) -> Payload {
    Payload {
        metadata: HashMap::from([("encoding".to_owned(), encoding.as_bytes().to_vec())]),
        data: data.as_bytes().to_vec(),
        ..Payload::default()
    }
}

/// Returns `value` as an activity's one argument, in plain JSON.
pub(crate) fn argument(value: &Value) -> RawValue {
    RawValue::new(vec![payload("json/plain", &value.to_string())])
}

/// Returns the instant `2026-12-21T10:00:30.25Z`, at which an attempt of the tests must end.
pub(crate) fn ends() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_millis(1_797_847_230_250)
}

/// Returns an empty folder of the test `test`'s own, in the system's folder for temporary files, since cargo names the build's to the integration tests alone.
pub(crate) fn folder(test: &str) -> PathBuf {
    let folder = std::env::temp_dir()
        .join(format!("kinegraph-sdk-temporal-{}", std::process::id()))
        .join(test);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}
