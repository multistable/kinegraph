// SPDX-License-Identifier: Apache-2.0
//! Each token as a record holds it (record §2.4).

use runs::record::Record;
use runs::{Instant, Settlement};
use serde_json::json;

use super::{hour, records, seen};
use crate::settlements::refunds;
use crate::{attempt_settled, started};

/// Each token is written with its firing's key and its port as its id, at the instant at which the machine took it, and never changes (law 3).
///
/// Scenario: a run of `refunding` starts at 09:30; at 10:30 attempt 1 of `refund` settles with a result that passes, and `after` fires; at 11:30 the same settlement arrives again.
///
/// Expected behavior:
/// - after the run's first step, the record holds `start`'s token, `[["start",[]],"main"]`, taken at 09:30 and added at 2;
/// - after the settlement, it holds that token as it was, and then `[["refund",[]],"main"]` and `[["after",[]],"main"]`, each taken at 10:30 and added at 3;
/// - after the settlement that arrives again, the tokens are the same.
#[test]
fn each_token_is_written_with_its_id_and_the_instant_at_which_it_was_taken() {
    let graph = refunds(&json!({}));
    let result = Settlement::Result(json!({"refund_id": "x1"}));
    let written = records(
        &graph,
        &[
            started("start", json!({})),
            attempt_settled("refund", 1, result.clone()),
            attempt_settled("refund", 1, result),
        ],
        &seen(),
    );
    let tokens = |record: &Record| -> Vec<(String, Instant, u64)> {
        (record.tokens.iter())
            .map(|token| (token.id.0.clone(), token.at, token.changed.get()))
            .collect()
    };
    let first = (r#"[["start",[]],"main"]"#.to_owned(), hour(0), 2);
    assert_eq!(tokens(&written[0]), std::slice::from_ref(&first));
    assert_eq!(
        tokens(&written[1]),
        [
            first,
            (r#"[["refund",[]],"main"]"#.to_owned(), hour(1), 3),
            (r#"[["after",[]],"main"]"#.to_owned(), hour(1), 3),
        ]
    );
    assert_eq!(written[1].tokens[..1], written[0].tokens[..]);
    assert_eq!(written[2].tokens, written[1].tokens);
}
