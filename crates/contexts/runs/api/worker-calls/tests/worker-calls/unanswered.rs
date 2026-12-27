// SPDX-License-Identifier: Apache-2.0
//! What a call is replied to where the runner gives it no reply (API §4, local §7): `unavailable` where asking again may be answered, and `internal_error` where what the call needs of the attempt cannot be read back, planted by SQL in runs' tables in memory, as runs' adapter's own tests plant a row that it could not have written.

use std::num::NonZeroU32;

use machine::attempt_key;
use runs::JobKey;
use serde_json::json;
use sqlite::params;

use crate::{Going, HELD, Server, beating, moved, on_one_thread, settling, taken};

/// The key of the job whose attempt is planted, as a job's key is written.
const PLANTED: &str = "[\"k\"]";

/// A digest of deployments §1's form, of the revision of the run that the plant holds.
const DIGEST: &str = "sha256:0707070707070707070707070707070707070707070707070707070707070707";

/// An instant as a statement compares it, a day after the server's clock: the first limit of the planted attempt, which has not come.
const LATER: &str = "2026-12-25T21:00:00.000000000Z";

/// Each of the three calls is `unavailable` where the runner's task has ended, so that it gives no reply.
///
/// Scenario: of a server whose runner's task was dropped before it was spawned, a worker takes `shop.refund@1` with no wait, beats a job, and settles it with the refund's result.
///
/// Expected behavior:
/// - each is `unavailable`, with status 503, no details and no `Retry-After`.
#[test]
fn a_call_that_the_runner_cannot_serve_is_unavailable() {
    on_one_thread(async {
        let server = Server::over(moved(&[runs_sqlite::MAKE_TABLES]), HELD, Going::Ended).await;
        let job = json!({"key": PLANTED, "attempt": 1});

        for reply in [
            server.take(&taken(None)).await,
            server.beat(&beating(&job)).await,
            server
                .settle(&settling(&job, &json!({"result": {"refund_id": "r1"}})))
                .await,
        ] {
            assert_eq!(reply.status, 503);
            assert_eq!(reply.problem(), ("unavailable".to_owned(), json!({})));
            assert_eq!(reply.headers.get("retry-after"), None);
        }
    });
}

/// A `beat` and a `settle` whose attempt runs' tables cannot read back are `internal_error`: the store answers it unreadable, and asking again is answered the same until it is mended (API §4, local §7).
///
/// Scenario: runs' tables in memory hold, by SQL, a run `a` of `shop` and the first attempt of the job `["k"]`, handed out at an instant written `noon`, which no instant reads; a server over them beats the attempt, and settles it with the refund's result.
///
/// Expected behavior:
/// - each is `internal_error`, with status 500 and no details.
#[test]
fn a_beat_or_settle_whose_attempt_cannot_be_read_back_is_internal_error() {
    on_one_thread(async {
        let planted = moved(&[runs_sqlite::MAKE_TABLES]);
        let key = attempt_key(&JobKey(PLANTED.to_owned()), NonZeroU32::MIN);
        planted
            .execute(
                &format!("INSERT INTO runs_records VALUES ('shop', 'a', '{DIGEST}', 1, 0)"),
                [],
            )
            .unwrap();
        planted
            .execute(
                &format!(
                    "INSERT INTO runs_attempts VALUES \
                     ('shop', ?1, 'a', 'shop.refund', '1', '{LATER}', 'noon', 0, 'lost', '{LATER}', '{{}}')"
                ),
                params![key.0],
            )
            .unwrap();
        let server = Server::over(planted, HELD, Going::Spawned).await;
        let job = json!({"key": PLANTED, "attempt": 1});

        for reply in [
            server.beat(&beating(&job)).await,
            server
                .settle(&settling(&job, &json!({"result": {"refund_id": "r1"}})))
                .await,
        ] {
            assert_eq!(reply.status, 500);
            assert_eq!(reply.problem(), ("internal_error".to_owned(), json!({})));
        }
    });
}
