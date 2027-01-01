// SPDX-License-Identifier: Apache-2.0
//! [`read`]: a run's record, or what changed in it after a number, written as runs' `read` replies, and held until there is something where the caller asks to wait (API §6, §7.1; record §7).

use std::num::NonZeroU64;
use std::pin::pin;

use access::Space;
use futures_util::future::select;
use kept_runs::{KeptParts, KeptRuns, NotRead};
use runner::Clock;
use runs::{Read, ReadReply, RunId};

use crate::Waiters;

/// Why `read` or `message` answers no reply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotReplied {
    /// No run of the id is kept in the space.
    NotFound,
    /// What keeps the runs did not serve the call, as its [`NotRead::Unavailable`] says; or, of a message, what keeps the deployments or the runner did not, as [`NotAnswered::Unavailable`](runner::NotAnswered::Unavailable) says, where the message may have been taken.
    Unavailable,
    /// What keeps the runs holds what cannot be read back as it was kept, as its [`NotRead::Unreadable`] says, or a part's text from which no reply is written; or, of a message, the run's record or its revision's graph cannot be read, or the runner answers so, as [`NotAnswered::Unreadable`](runner::NotAnswered::Unreadable) says.
    Unreadable,
}

/// Returns the reply of runs' `read` to `body` in `space`, as the text that it is written as: the record of `body.run` that `kept` keeps where `after` is left out, and the update after `after` where it is given (record §7), each written from the kept texts by [`ReadReply::written_from`].
///
/// A `read` whose `wait_seconds` is more than 0, which comes with `after` alone, is held (API §6): its waiter is registered with `waiters` before the record is read, so that no write told between the two is missed. Where the record's number is then past `after`, the update is answered at once. Where it is not, the read waits until `waiters` is told of a write of the run past `after`, or until `clock` reaches the instant `wait_seconds` after the one that it gave as the read began, whichever is first, and then reads again and answers what changed then, which may be nothing. It reads the clock once, so a clock that goes back holds it that much longer; dropped, it ends at once.
///
/// # Errors
///
/// [`NotReplied::NotFound`] where `kept` keeps no run of the id in the space, at either read; [`NotReplied::Unavailable`] and [`NotReplied::Unreadable`] as `kept` answers; and [`NotReplied::Unreadable`] where a kept part's text writes no reply.
pub async fn read(
    kept: &impl KeptRuns,
    waiters: &Waiters,
    clock: &impl Clock,
    space: &Space,
    body: &Read,
) -> Result<String, NotReplied> {
    let wait = body.wait_seconds.unwrap_or_default().duration();
    let Some(after) = body.after.filter(|_| !wait.is_zero()) else {
        return written(&parts(kept, space, &body.run, body.after).await?);
    };
    let waiter = waiters.wait(space, &body.run, after);
    let until = clock.now().later_by(wait);
    let first_read = parts(kept, space, &body.run, Some(after)).await?;
    if first_read.number > after {
        return written(&first_read);
    }
    let _ = select(pin!(waiter), pin!(clock.until(until))).await;
    written(&parts(kept, space, &body.run, Some(after)).await?)
}

/// Returns what `kept` keeps of the record of `run` in `space` after `after`, or all of it where `after` is none; or why it gives none, `NotFound` where no such run is kept.
pub(crate) async fn parts(
    kept: &impl KeptRuns,
    space: &Space,
    run: &RunId,
    after: Option<NonZeroU64>,
) -> Result<KeptParts, NotReplied> {
    match kept.parts(space, run, after).await {
        Ok(Some(parts)) => Ok(parts),
        Ok(None) => Err(NotReplied::NotFound),
        Err(NotRead::Unavailable) => Err(NotReplied::Unavailable),
        Err(NotRead::Unreadable) => Err(NotReplied::Unreadable),
    }
}

/// Returns the reply written from `kept`.
fn written(kept: &KeptParts) -> Result<String, NotReplied> {
    ReadReply::written_from(kept.number, &kept.parts).map_err(|_| NotReplied::Unreadable)
}
