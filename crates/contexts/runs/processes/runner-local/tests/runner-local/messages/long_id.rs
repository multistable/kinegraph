// SPDX-License-Identifier: Apache-2.0
//! A message whose id is long: no bound of an id is stated, and the id is a part of the names of what the run keeps of an admitted message (machine §4). An index of Postgres holds a row of 2,704 bytes at most, as `runs-postgres` says, and one of `SQLite` holds any. The case over Postgres is in `ended/on_postgres.rs`.

use kept_live_runs::KeptLiveRuns as _;
use kinegraph_runner_local::NotAnswered;
use runs::record::Status;
use runs::{MessageReply, MessageVerdict, Occurrence, hashed};

use super::{asking, judged, nudge, sent, server};
use crate::kept::Over;
use crate::limits::after;
use crate::plants::Method;
use crate::shop;

/// Returns an id of 4,096 digits and letters, which no compression shortens past half: the SHA-256 of one number after another.
pub(crate) fn long_id() -> String {
    (0..64).map(|number| hashed(&number.to_string())).collect()
}

/// A message of a long id is admitted as any other, over a store in `SQLite`.
///
/// Scenario: a run is sent a message whose id is that of [`long_id`], and then one of a short id.
///
/// Expected behavior:
/// - each is answered `admitted`, and the record holds both, each with its id.
#[test]
fn a_message_of_a_long_id_is_admitted() {
    let over = Over::Sqlite;
    let server = server(over.store());
    over.run(async {
        let (runner, _task) = server.going();
        let run = server.start(&runner, &asking()).await;
        let _ = runner.idle().await.unwrap();
        let long = long_id();
        for id in [long.as_str(), "m2"] {
            let answer = sent(&runner, &run, nudge(id, "o1")).await;
            assert_eq!(answer, Ok(MessageReply::Admitted), "{id}");
        }
        let record = server.record_read(&run).await;
        let admitted = MessageVerdict::Admitted;
        assert_eq!(
            judged(&record),
            [(long.as_str(), admitted), ("m2", admitted)]
        );
    });
}

/// Holds, on a server whose store `over` gives, that a message of a long id is recorded as the run's next occurrence, and that the step which takes it is refused each time that it is made: as the message is sent, as the next is, and a minute after, when the task reads the run again. Each of the two messages is answered unavailable, both stay recorded and not taken, and the record an hour on, past the end of the run's wait, is the one from before the first.
pub(crate) fn a_long_id_holds_its_run_up(over: &Over<'_>) {
    let server = server(over.store());
    over.run(async {
        let (runner, _task) = server.going();
        let run = server.start(&runner, &asking()).await;
        let _ = runner.idle().await.unwrap();
        let before = server.record_read(&run).await;
        let mut steps = server.store.calls(Method::Step);
        let mut refused_again = || {
            let refused = server.store.calls(Method::Step) - steps;
            steps += refused;
            refused
        };
        for id in [long_id().as_str(), "m2"] {
            let answer = sent(&runner, &run, nudge(id, "o1")).await;
            assert_eq!(answer, Err(NotAnswered::Unavailable), "{id}");
            assert_eq!(refused_again(), 1, "{id}");
        }
        for seconds in [60, 3_540] {
            server.move_to(after(server.now(), seconds));
            let _ = runner.idle().await.unwrap();
            assert!(refused_again() > 0, "{seconds}");
        }
        let kept = server.store.tables().occurrences(&shop(), &run).await;
        let sent: Vec<_> = (kept.unwrap().recorded.iter())
            .filter(|recorded| matches!(recorded.occurrence, Occurrence::Message(_)))
            .map(|recorded| recorded.number.get())
            .collect();
        assert_eq!(sent, [2, 3]);
        let record = server.record_read(&run).await;
        assert_eq!(record.run.status, Status::Running);
        assert_eq!(record, before);
    });
}
