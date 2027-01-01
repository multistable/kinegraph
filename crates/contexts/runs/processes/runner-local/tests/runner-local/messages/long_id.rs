// SPDX-License-Identifier: Apache-2.0
//! A message whose id is as long as one may be: the id is a part of the names of what the run keeps of an admitted message (machine §4), and an index of Postgres holds a row of 2,704 bytes at most, as `runs-postgres` says, so an id's bound (API §7.1) is what lets every one be kept. The case is run over Postgres, by `ended/on_postgres.rs`; an index of `SQLite` holds a row of any length.

use std::sync::LazyLock;

use kinegraph_runner::Case;
use runs::record::Status;
use runs::{MessageBody, MessageReply, MessageVerdict, SettleReply, Work, hashed};
use serde_json::json;

use super::{asking, judged, message, refunded, sent};
use crate::driver::handed;
use crate::kept::Over;
use crate::limits::after;
use crate::{Server, revision, shop};

/// Returns the name `word` made as long as a name in a document may be, 63 characters, by digits that no compression shortens past half.
fn long(word: &str) -> String {
    let mut name = format!("{word}_{}", hashed(word));
    name.truncate(63);
    name
}

/// The document of [`asking`] with the names of its nodes and of its receive each as long as one may be: a start, and after it a wait of a minute; and a receive of messages that hold a text `order`, and after it the refund of the message's order.
static LONG_NAMES: LazyLock<String> = LazyLock::new(|| {
    let [start, hold, asked, refund] = ["start", "hold", "asked", "refund"].map(long);
    json!({
        "kinegraph": 1,
        "name": "long-names",
        "nodes": [
            {"id": start, "kind": "on_start@1"},
            {"id": hold, "kind": "wait@1", "with": {"duration_seconds": 60}},
            {"id": asked, "kind": "receive@1", "with": {"name": long("nudge"), "data_schema": {
                "type": "object",
                "properties": {"order": {"type": "string"}},
                "required": ["order"],
            }}},
            {
                "id": refund,
                "kind": "shop.refund@1",
                "with": {"order_id": {"$expr": format!("steps.{asked}.output.order")}},
                "retry": {"attempts": 1},
                "timeout_seconds": 300,
            },
        ],
        "edges": [{"from": start, "to": hold}, {"from": asked, "to": refund}],
    })
    .to_string()
});

/// Returns an id of as many characters as a message's may hold, each one of those that JSON writes in six bytes, U+0000 among them, which is the most that it writes one in, and in an order that does not repeat, since an index's row is counted once Postgres has compressed its texts.
fn longest_id() -> String {
    let written_in_six: Vec<char> = ('\u{0}'..'\u{20}')
        .filter(|character| json!(character).to_string().len() == 8)
        .collect();
    let digits = (0_u32..).flat_map(|number| hashed(&number.to_string()).into_bytes());
    digits
        .take(MessageBody::MOST_ID_CHARACTERS)
        .map(|digit| written_in_six[usize::from(digit) % written_in_six.len()])
        .collect()
}

/// Holds, on a server whose store `over` gives, that a run of [`LONG_NAMES`] admits a message whose id is [`longest_id`]'s, that a worker is handed the refund after the receive and settles it, and that the run then completes as its wait ends, with the message in its record by its id.
pub(crate) fn a_longest_id_is_taken_to_the_run_s_end(over: &Over<'_>) {
    let case = Case {
        document: &LONG_NAMES,
        ..asking()
    };
    let server = Server::over(over.store());
    server.deployments.deploy(&shop(), &[revision(&case)]);
    over.run(async {
        let (runner, _task) = server.going();
        let run = server.start(&runner, &case).await;
        let _ = runner.idle().await.unwrap();
        let id = longest_id();
        let nudge = message(&id, &long("nudge"), json!({"order": "o1"}), "ci-bot");
        assert_eq!(sent(&runner, &run, nudge).await, Ok(MessageReply::Admitted));
        let jobs = handed(&runner).await;
        assert_eq!(jobs.len(), 1);
        let Work::Effect {
            kind: _,
            version: _,
            run: _,
            node: _,
            tag: _,
            config,
            connection: _,
            secrets: _,
        } = &jobs[0].work;
        assert_eq!(config["order_id"], "o1");
        assert_eq!(refunded(&runner, &jobs[0]).await, Ok(SettleReply::Accepted));
        server.move_to(after(server.now(), 60));
        let _ = runner.idle().await.unwrap();

        let record = server.record_read(&run).await;
        assert!(
            matches!(
                record.run.status,
                Status::Completed {
                    output: _,
                    ended_at: _
                }
            ),
            "{:?}",
            record.run.status
        );
        assert_eq!(judged(&record), [(id.as_str(), MessageVerdict::Admitted)]);
    });
}
