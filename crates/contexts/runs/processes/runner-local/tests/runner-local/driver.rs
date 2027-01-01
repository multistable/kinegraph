// SPDX-License-Identifier: Apache-2.0
//! A worker and the server's clock around a runner, as the tests drive a run to its end: the worker takes with a wait of a minute and settles each job that it is handed as the case says, and the clock is moved to each instant at which the runner says that it next wakes of itself.
//!
//! While a `take` is held, the clock is moved to the runner's next wake where that comes before the `take`'s wait is up. Where it does not, the worker leaves the `take`, and the clock is moved to the wake that the runner gives with no `take` held, which is the next timer's. So an attempt that may start more than a minute after the last that was handed, and before the next timer, is never handed: none of the runners' cases holds one, since the refund tries again after 1.5 seconds and then 3.

use std::fmt::Write as _;
use std::num::NonZeroU32;
use std::time::Duration;

use at_once::at_once;
use kinegraph_runner::{Case, Driver, Place, Ran, Runner, Unfinished};
use kinegraph_runner_local::LocalRunner;
use log::Level;
use machine::{attempt_key, finish_key};
use runs::record::{Record, Status};
use runs::{
    Attempt, Command, Ended, Job, JobKey, MessageReply, RunId, Settle, SettleReply, Settled,
    Settlement, Take, Work,
};
use serde_json::json;
use sha2::{Digest as _, Sha256};

use crate::kept::Over;
use crate::plants::Method;
use crate::said::said_with;
use crate::{Server, shop};

/// How long the worker asks that a `take` is held, in seconds.
const WAIT: u8 = 60;

/// The most times that the driver moves the clock for one run before it says that the run did not end.
pub(crate) const MOVES: usize = 500;

/// The body of a worker's `take` of `shop.refund@1`, of as many as 10 jobs, held for `wait` seconds where it is given.
pub(crate) fn take(wait: Option<u8>) -> Take {
    take_of(wait, 10)
}

/// The body of a worker's `take` of `shop.refund@1`, of as many as `jobs` jobs, held for `wait` seconds where it is given.
pub(crate) fn take_of(wait: Option<u8>, jobs: u8) -> Take {
    let mut body = json!({
        "protocol": 1,
        "name": "refunds-1",
        "build": "4fc4313",
        "kinds": ["shop.refund@1"],
        "max_jobs": jobs,
    });
    if let Some(wait) = wait {
        body["wait_seconds"] = json!(wait);
    }
    serde_json::from_value(body).unwrap()
}

/// Drives each case on a server of its own, over the store of the kind that it holds, which nothing ends. A case's messages are handed to the runner at their places: that of a run with no step as [`started`] says, those of a run that is open once it is started, those of an attempt at work once a worker holds the first job, before it settles it, and those of a run that ended once its record says so.
pub(crate) struct Local<'o>(pub(crate) &'o Over<'o>);

impl Driver for Local<'_> {
    async fn drive(&self, case: &Case) -> Result<Ran, Unfinished> {
        let server = Server::over(self.0.store());
        let (runner, _task) = server.going();
        let (run, mut replies) = started(&server, &runner, case).await?;
        replies.extend(replied(&runner, case, &run, Place::Open).await?);
        let mut in_hand = Vec::new();
        if case.sent_at(Place::AtWork).next().is_some() {
            in_hand = handed(&runner).await;
            if in_hand.is_empty() {
                return Err(Unfinished);
            }
            replies.extend(replied(&runner, case, &run, Place::AtWork).await?);
        }
        go_on(&server, &runner, case, &run, &mut in_hand).await?;
        replies.extend(replied(&runner, case, &run, Place::Ended).await?);
        Ok(Ran {
            replies,
            ..ran_read(&server, &run).await
        })
    }
}

/// Starts the run of `case` on `server`, which `runner` carries out, and returns its id, with what the message that comes before its first step is answered, where the case has one. Such a run is started through a runner whose task has ended, so that its start is written and nothing carries it out; and the message is then on the queue of `runner`'s task before the run is.
///
/// # Errors
///
/// [`Unfinished`] where the task has ended, or the message has no answer.
async fn started(
    server: &Server,
    runner: &LocalRunner,
    case: &Case,
) -> Result<(RunId, Vec<MessageReply>), Unfinished> {
    let Some(message) = case.sent_at(Place::Pending).next() else {
        return Ok((server.start(runner, case).await, Vec::new()));
    };
    runner.idle().await.map_err(|_| Unfinished)?;
    let (ended, task) = server.runner();
    drop(task);
    let run = server.start(&ended, case).await;
    let space = shop();
    let answer = runner.message(&space, &run, message.clone());
    let carried = runner.carry_out(&space, &run).await;
    carried.map_err(|_| Unfinished)?;
    let reply = answer.await.map_err(|_| Unfinished)?;
    Ok((run, vec![reply]))
}

/// Hands `runner` each message that `case` hands its run `run` at `place`, one after another, and returns what it answers each.
async fn replied(
    runner: &LocalRunner,
    case: &Case,
    run: &RunId,
    place: Place,
) -> Result<Vec<MessageReply>, Unfinished> {
    let mut replies = Vec::new();
    for message in case.sent_at(place) {
        let reply = runner.message(&shop(), run, message.clone()).await;
        replies.push(reply.map_err(|_| Unfinished)?);
    }
    Ok(replies)
}

/// Drives the run `run` of `case` on `server`, through `runner`, until it has ended. The worker holds `in_hand`, the jobs that it was handed and whose settlement was not answered, which a server before this one handed it: it settles each of those first, and it is answered `accepted`, or `ended` where the server before kept the settlement. It holds each job that it is handed in `in_hand` until its settlement is answered.
///
/// # Errors
///
/// [`Unfinished`] where the runner fails a call or says that it never wakes while the run is live, a job is one that the case does not settle, a settlement is answered otherwise, or the run has not ended after [`MOVES`] moves of the clock.
pub(crate) async fn go_on(
    server: &Server,
    runner: &LocalRunner,
    case: &Case,
    run: &RunId,
    in_hand: &mut Vec<Job>,
) -> Result<(), Unfinished> {
    while let Some(job) = in_hand.first().cloned() {
        match answer(runner, case, &job).await? {
            SettleReply::Accepted | SettleReply::Ended => {
                in_hand.remove(0);
            }
            SettleReply::Unknown | SettleReply::Violated(_) => return Err(Unfinished),
        }
    }
    let mut moves = 0;
    while is_live(&(server.record_at_rest(runner, run).await).map_err(|_| Unfinished)?) {
        let until = server.now().later_by(Duration::from_secs(u64::from(WAIT)));
        let mut asked = Box::pin(runner.take(&shop(), &take(Some(WAIT))));
        let reply = loop {
            let wake = runner.idle().await.map_err(|_| Unfinished)?;
            if let Some(reply) = at_once(asked.as_mut()) {
                break Some(reply.map_err(|_| Unfinished)?);
            }
            moves += 1;
            match wake {
                Some(wake) if wake < until && moves < MOVES => server.move_to(wake),
                Some(_) | None => break None,
            }
        };
        let Some(reply) = reply else {
            drop(asked);
            let wake = runner.idle().await.map_err(|_| Unfinished)?;
            if !is_live(&server.record_read(run).await) {
                break;
            }
            moves += 1;
            match wake {
                Some(wake) if moves < MOVES => server.move_to(wake),
                Some(_) | None => return Err(Unfinished),
            }
            continue;
        };
        in_hand.extend(reply.jobs.iter().cloned());
        for job in &reply.jobs {
            settle(runner, case, job).await?;
            in_hand.retain(|held| held != job);
        }
    }
    Ok(())
}

/// Settles each of `jobs` through `runner` as `case` says, and asks that each is accepted.
pub(crate) async fn settle_each(runner: &LocalRunner, case: &Case, jobs: &[Job]) {
    for job in jobs {
        assert_eq!(settle(runner, case, job).await, Ok(()), "{job:?}");
    }
}

/// Settles `job` through `runner` as `case` says, and asks that it is accepted.
async fn settle(runner: &LocalRunner, case: &Case, job: &Job) -> Result<(), Unfinished> {
    match answer(runner, case, job).await? {
        SettleReply::Accepted => Ok(()),
        SettleReply::Ended | SettleReply::Unknown | SettleReply::Violated(_) => Err(Unfinished),
    }
}

/// Settles `job` through `runner` as `case` says of its node and its attempt, a worker's settlement alone, and returns what the runner answers.
async fn answer(runner: &LocalRunner, case: &Case, job: &Job) -> Result<SettleReply, Unfinished> {
    let body = settled(case, job).ok_or(Unfinished)?;
    runner.settle(&shop(), &body).await.map_err(|_| Unfinished)
}

/// Returns the body of the `settle` that `case` says of `job`'s node and its attempt, a worker's settlement alone; none where the case says none.
pub(crate) fn settled(case: &Case, job: &Job) -> Option<Settle> {
    let Work::Effect {
        kind: _,
        version: _,
        run: _,
        node,
        tag: _,
        config: _,
        connection: _,
        secrets: _,
    } = &job.work;
    let Some(Settled::Given(settlement)) = case.settlement(node, job.attempt) else {
        return None;
    };
    Some(settle_of(&job.key, job.attempt, settlement.clone()))
}

/// Returns a worker's `settle` of the attempt `attempt` of the job `key`, with `settlement`.
pub(crate) fn settle_of(key: &JobKey, attempt: NonZeroU32, settlement: Settlement) -> Settle {
    Settle {
        key: key.clone(),
        attempt,
        settlement,
    }
}

/// Returns the SHA-256 of the key of the attempt `attempt` of the job `job`, in lower-case hexadecimal, as the server's lines name an attempt (security §4).
pub(crate) fn hashed(job: &JobKey, attempt: NonZeroU32) -> String {
    let key = attempt_key(job, attempt);
    (Sha256::digest(key.0.as_bytes()).iter()).fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// Asserts that two lines were said at `error` that hold the SHA-256 of the key of the attempt `attempt` of the job `job`, as [`hashed`] writes it, each naming the space `shop` and ending with the case that the store cannot read back what it holds of the attempt; and that no line holds that key as it is (security §4).
pub(crate) fn said_unreadable_attempt(job: &JobKey, attempt: NonZeroU32) {
    let said: Vec<String> = (said_with(&hashed(job, attempt)).into_iter())
        .filter(|(level, _)| *level == Level::Error)
        .map(|(_, line)| line)
        .collect();
    assert_eq!(said.len(), 2, "{said:?}");
    for line in &said {
        assert!(line.contains("of the space shop"), "{line}");
        let case = "the store cannot read back what it holds of the attempt";
        assert!(line.ends_with(case), "{line}");
    }
    assert_eq!(said_with(&attempt_key(job, attempt).0), Vec::new());
}

/// Returns each attempt that a step of `run` kept on `server` asked for, in the order asked.
pub(crate) fn asked(server: &Server, run: &RunId) -> Vec<Attempt> {
    (server.store.written().into_iter())
        .filter(|written| written.method == Method::Step && written.run == *run)
        .flat_map(|written| written.commands)
        .filter_map(|command| match command {
            Command::Run(attempt) => Some(attempt),
            Command::Cancel { key: _ }
            | Command::SetTimer { key: _, at: _ }
            | Command::Finish { key: _, ended: _ } => None,
        })
        .collect()
}

/// Returns what [`ran_read`] does, of a server whose store answers at once.
pub(crate) fn ran(server: &Server, run: &RunId) -> Ran {
    at_once(ran_read(server, run)).unwrap()
}

/// Returns what was seen of `run`, which has ended on `server` or on the servers before it over its store: its record, and the commands of each step that the store kept, in the order kept, with the finish of the step that ended it; and no reply, whether or not it was handed a message.
pub(crate) async fn ran_read(server: &Server, run: &RunId) -> Ran {
    let record = server.record_read(run).await;
    let mut commands = Vec::new();
    for written in server.store.written() {
        if written.method != Method::Step || written.run != *run {
            continue;
        }
        commands.extend(written.commands);
        if written.ends {
            commands.push(Command::Finish {
                key: finish_key(run),
                ended: ended(&record),
            });
        }
    }
    Ran {
        run: run.clone(),
        record,
        replies: Vec::new(),
        commands: Some(commands),
    }
}

/// Returns how the run whose record is `record`, which has ended, ended.
fn ended(record: &Record) -> Ended {
    match &record.run.status {
        Status::Completed {
            output,
            ended_at: _,
        } => Ended::Completed {
            output: output.clone(),
        },
        Status::Failed { error, ended_at: _ } => Ended::Failed {
            error: error.clone(),
        },
        Status::Cancelled { ended_at: _ } | Status::Pending | Status::Running => Ended::Cancelled,
    }
}

/// Returns whether the run whose record is `record` has not ended.
pub(crate) fn is_live(record: &Record) -> bool {
    !record.run.status.has_ended()
}

/// Returns the jobs that a worker's `take` held for no time is handed in `shop` through `runner`, once the runner is idle.
pub(crate) async fn handed(runner: &LocalRunner) -> Vec<Job> {
    let _ = runner.idle().await.unwrap();
    runner.take(&shop(), &take(None)).await.unwrap().jobs
}
