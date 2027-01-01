// SPDX-License-Identifier: Apache-2.0
//! The messages that the local runner hands a run (local §2): what each is answered and what the record then holds of it (`verdicts`), beside the run's other occurrences and other runs (`beside`), where there is no answer (`unanswered`), where another server over the store goes on with the run (`elsewhere`), where the message's id is as long as one may be (`long_id`), and where the server is ended at one of a message's writes (`ended`). Every test here starts a run of [`asking`], which waits a minute of itself, and so takes messages until then.

mod beside;
mod elsewhere;
pub(crate) mod ended;
pub(crate) mod long_id;
mod unanswered;
pub(crate) mod verdicts;

use std::future::Future;
use std::pin::pin;
use std::sync::LazyLock;

use at_once::at_once;
use futures_util::future::{Either, select};
use graphs::Name;
use kinegraph_runner::{Case, Runner as _};
use kinegraph_runner_local::{LocalRunner, NotAnswered};
use runs::record::Record;
use runs::{
    ArrivalId, Job, Message, MessageFor, MessageReply, MessageVerdict, RunId, Sender, Settlement,
};
use serde_json::{Value, json};

use crate::driver::settle_of;
use crate::kept::Store;
use crate::{Server, case, revision, shop};

/// The space of every run here, held for as long as a message sent to one is waited for.
static SHOP: LazyLock<access::Space> = LazyLock::new(shop);

/// A start, and after it `hold`, a wait of a minute; a receive named `nudge` of messages that hold a text `order`, and after it `refund`, the refund of the message's order, tried once, which a worker has 300 seconds to take; a receive named `once`, which takes one message of any payload; and one named `twice`, which takes two.
const ASKING: &str = r#"{
  "kinegraph": 1,
  "name": "asking",
  "nodes": [
    {"id": "start", "kind": "on_start@1"},
    {"id": "hold", "kind": "wait@1", "with": {"duration_seconds": 60}},
    {"id": "asked", "kind": "receive@1", "with": {"name": "nudge", "data_schema": {
      "type": "object",
      "properties": {"order": {"type": "string"}},
      "required": ["order"]
    }}},
    {
      "id": "refund",
      "kind": "shop.refund@1",
      "with": {"order_id": {"$expr": "steps.asked.output.order"}},
      "retry": {"attempts": 1},
      "timeout_seconds": 300
    },
    {"id": "first", "kind": "receive@1", "with": {"name": "once", "cap": 1}},
    {"id": "second", "kind": "receive@1", "with": {"name": "twice", "cap": 2}}
  ],
  "edges": [{"from": "start", "to": "hold"}, {"from": "asked", "to": "refund"}]
}"#;

/// The manifest of the effect `shop.refund@1`, whose `order_id` takes an expression.
const REFUND: &str = r#"{
  "manifest": 1,
  "kind": "shop.refund",
  "version": "1",
  "shape": "effect",
  "description": "Refund an order.",
  "config": {
    "type": "object",
    "properties": {"order_id": {"type": "string", "x-takes": "expression"}},
    "required": ["order_id"],
    "additionalProperties": false
  },
  "ports": {"main": {"schema": {
    "type": "object",
    "properties": {"refund_id": {"type": "string"}},
    "required": ["refund_id"]
  }}}
}"#;

/// Returns the case of [`ASKING`], which is started with no event.
fn asking() -> Case {
    Case {
        name: "asking",
        document: ASKING,
        manifests: &[REFUND],
        event: json!({}),
        // Its settlements are those of `thin_big`, and so is what it expects, which is not true of it, and which nothing here reads.
        ..case("thin_big")
    }
}

/// Returns a server over `store`, in whose space `shop` [`asking`] is live.
fn server(store: Store) -> Server {
    let server = Server::over(store);
    server.deployments.deploy(&shop(), &[revision(&asking())]);
    server
}

/// Returns a server whose run of [`asking`] waits, with its runner and the run.
async fn waiting() -> (Server, LocalRunner, RunId) {
    let server = server(Store::default());
    let (runner, _task) = server.going();
    let run = server.start(&runner, &asking()).await;
    let _ = runner.idle().await.unwrap();
    (server, runner, run)
}

/// Returns the message `id` for the receive named `receive`, which carries `payload`, sent by `sender`.
fn message(id: &str, receive: &str, payload: Value, sender: &str) -> Message {
    Message {
        id: ArrivalId(id.to_owned()),
        r#for: MessageFor::Receive(Name(receive.to_owned())),
        payload,
        sender: Sender::Principal(sender.to_owned()),
    }
}

/// Returns the message `id` for `nudge`, of the order `order`, sent by `ci-bot`.
pub(crate) fn nudge(id: &str, order: &str) -> Message {
    message(id, "nudge", json!({"order": order}), "ci-bot")
}

/// Returns what `runner` answers `message`, sent to `run` of `shop`: it is on the task's queue as this is called, before the future is first polled.
///
/// # Panics
///
/// Where the task comes to have nothing to do, and the message has no answer.
pub(crate) fn sent(
    runner: &LocalRunner,
    run: &RunId,
    message: Message,
) -> impl Future<Output = Result<MessageReply, NotAnswered>> + Send {
    let answer = runner.message(&SHOP, run, message);
    let idle = runner.idle();
    async move {
        match select(pin!(answer), pin!(idle)).await {
            Either::Left((answered, _)) => answered,
            Either::Right((_, answer)) => at_once(answer).expect("the message has an answer"),
        }
    }
}

/// Settles `job` through `runner` with a refund's result, and returns what it is answered.
async fn refunded(runner: &LocalRunner, job: &Job) -> Result<runs::SettleReply, NotAnswered> {
    let result = Settlement::Result(json!({"refund_id": "r-1"}));
    let body = settle_of(&job.key, job.attempt, result);
    runner.settle(&shop(), &body).await
}

/// Returns each message that `record` holds, in its order: its id and its verdict.
fn judged(record: &Record) -> Vec<(&str, MessageVerdict)> {
    (record.messages.iter())
        .map(|message| (message.id.0.as_str(), message.verdict))
        .collect()
}

/// Returns how many firings of `refund` `record` holds: one for each message that `nudge` admitted.
fn refunds(record: &Record) -> usize {
    (record.firings.iter())
        .filter(|firing| firing.node.0 == "refund")
        .count()
}
