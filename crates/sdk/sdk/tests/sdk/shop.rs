// SPDX-License-Identifier: Apache-2.0
//! The shop whose kinds the tests write: the example kind of manifest §1, `shop.refund@1`, as the Python package's tests write it too, and what the tests share. It stands once, here, and the program's tests include it by its path, naming the SDK's crate `kinegraph_sdk`.

use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

use kinegraph_sdk::{Effect, Failed, Job, Retry, StatedFailure, effect};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// What a refund takes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Refund {
    /// The order to refund.
    #[schemars(transform = kinegraph_sdk::takes::expression)]
    pub(crate) order_id: String,
    /// How much to refund, in cents.
    #[schemars(range(min = 1), transform = kinegraph_sdk::takes::expression)]
    pub(crate) cents: u32,
    /// A note for the customer, which is empty where a node writes none.
    #[serde(default)]
    #[schemars(transform = kinegraph_sdk::takes::template)]
    pub(crate) note: String,
}

/// What a refund gives.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub(crate) struct Receipt {
    /// The refund's id at the payment desk.
    pub(crate) refund_id: String,
}

/// The payment desk is closed, and opens again.
pub(crate) const BUSY: StatedFailure =
    StatedFailure::new("shop.busy", "The payment desk is closed, and opens again.");

/// Refunds an order at the shop's payment desk, by the job's key and the order.
pub(crate) async fn refunds(job: Job, config: Refund) -> Result<Receipt, Failed> {
    Ok(Receipt {
        refund_id: format!("{}/{}", job.key(), config.order_id),
    })
}

/// Returns the configuration of the kind's one example.
pub(crate) fn order() -> Refund {
    Refund {
        order_id: "o1".to_owned(),
        cents: 500,
        note: String::new(),
    }
}

/// Returns the kind `shop.refund@1`: its handler, its failure, its retry and its example.
pub(crate) fn refund() -> Effect<Refund, Receipt> {
    effect(
        "shop.refund@1",
        "Refund an order at the shop's payment desk.",
        refunds,
    )
    .example(
        order(),
        Receipt {
            refund_id: "r1".to_owned(),
        },
    )
    .failure(&BUSY)
    .retry(Retry {
        attempts: Some(3),
        ..Retry::default()
    })
}

/// Returns the manifest of a kind, read back as JSON.
pub(crate) fn manifest_of<C, O>(kind: &Effect<C, O>) -> Value
where
    C: Serialize + serde::de::DeserializeOwned + JsonSchema + Send + Sync + 'static,
    O: Serialize + JsonSchema + Send + Sync + 'static,
{
    serde_json::from_str(&kind.manifest().unwrap()).unwrap()
}

/// Returns each text of a JSON value, each key of an object among them.
pub(crate) fn texts(value: &Value) -> Vec<String> {
    match value {
        Value::String(text) => vec![text.clone()],
        Value::Array(items) => items.iter().flat_map(texts).collect(),
        Value::Object(members) => members
            .iter()
            .flat_map(|(key, member)| std::iter::once(key.clone()).chain(texts(member)))
            .collect(),
        Value::Null | Value::Bool(_) | Value::Number(_) => Vec::new(),
    }
}

/// How many times [`ready`] polls a future before it gives up.
const POLLS: u32 = 1_000;

/// Returns what a future gives once it is ready, polling it with a waker that wakes nothing: for work that waits on nothing, as a test's handler does. A future that is not ready after a thousand polls fails the test, which would otherwise wait for ever.
pub(crate) fn ready<T>(work: impl Future<Output = T>) -> T {
    let mut work = pin!(work);
    let mut context = Context::from_waker(Waker::noop());
    for _ in 0..POLLS {
        if let Poll::Ready(given) = work.as_mut().poll(&mut context) {
            return given;
        }
    }
    panic!("the work was not ready after {POLLS} polls: a test's handler waits on nothing");
}
