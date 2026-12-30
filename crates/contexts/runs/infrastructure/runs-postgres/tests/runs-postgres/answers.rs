// SPDX-License-Identifier: Apache-2.0
//! What each call of the port that keeps the runs and of the one that reads starts back answers, written so that the answers of every call compare as one.

use kept_runs::KeptRuns;
use kept_starts::KeptStarts;
use kinegraph_runs_postgres::Tables;

use crate::answer::Answer;
use crate::made::{key, orders, part, shop, start, write};
use crate::store::run_of;

/// Returns how `answer` reads, whichever port's it is.
pub(crate) fn answered<T, E: Into<Answer>>(answer: Result<T, E>) -> Answer {
    answer.map_or_else(Into::into, |_| Answer::Answered)
}

/// Returns what `tables` answers of `shop`, in which the run `a` was started with the key `order-42`: the run that the key names, the record of `a`, what the start of `a` was kept with, the starts of pending runs, a start of `b` with the same key, and a write of `a` numbered 2 with a firing.
pub(crate) async fn answers(tables: &Tables) -> [Answer; 6] {
    let (space, a) = (shop(), run_of("a"));
    let firing = part("firings", "pay []", "pay []", 2);
    [
        answered(tables.named(&space, &orders(), &key("order-42")).await),
        answered(tables.parts(&space, &a, None).await),
        answered(tables.written(&space, &a).await),
        answered(tables.pending().await),
        answered(tables.start(&space, &start("b", Some("order-42"))).await),
        answered(tables.write(&space, &a, &write(2, vec![firing])).await),
    ]
}
