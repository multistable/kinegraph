// SPDX-License-Identifier: Apache-2.0
//! While it is not known whether a live write was kept, no call of the ports is served: neither after a write that its caller dropped or that was given up at the pool's limit, nor by an adapter that is made while a write of another's is in flight. A write whose commit nobody gave up holds nothing up.

use std::future::{Future, poll_fn};
use std::num::NonZeroU64;
use std::pin::pin;
use std::sync::Arc;
use std::task::Poll;
use std::time::Duration;

use kept_live_runs::{KeptLiveRuns, LiveRun};
use kept_runs::{KeptRuns, NotKept};
use kinegraph_runs_postgres::Tables;
use postgres::Pool;

use super::{WRITES, Write, kept};
use crate::answer::Answer;
use crate::answers::answers;
use crate::made::{key, numbered, orders, shop, start};
use crate::place::{Place, both, database, run, said_to};
use crate::store::{placed, planted, run_of, store};
use crate::waiting::{committed, standing, waited_on};
use crate::walked::{Walking, at, begin, kit};

/// What locks the table on which a commit waits that [`commits_wait`] makes wait.
const HELD: &str = "LOCK TABLE @held";

/// Makes each transaction that wrote a row of any of `tables` wait, as it commits, until nobody holds the table `held`, and then do `then`, in the schema of `place`.
async fn commits_wait(place: &Place, pool: &Pool, tables: &[&str], then: &str) {
    let waits = format!(
        "CREATE FUNCTION @waits() RETURNS trigger LANGUAGE plpgsql \
         AS $$ BEGIN LOCK TABLE @held IN SHARE MODE; {then} RETURN NULL; END $$"
    );
    planted(place, pool, &["CREATE TABLE @held ()", &waits]).await;
    for table in tables {
        let waited = format!(
            "CREATE CONSTRAINT TRIGGER waited AFTER INSERT OR UPDATE OR DELETE ON @{table} \
             DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION @waits()"
        );
        planted(place, pool, &[&waited]).await;
    }
}

/// Waits until every transaction that wrote an attempt or a timer in the schema of `place` has ended.
async fn all_over(place: &Place, pool: &Pool) {
    let locking = placed(place, "LOCK TABLE @runs_attempts, @runs_timers");
    said_to(pool, &[&locking]).await;
}

/// Polls `call` until `until` gives, drops it there, unanswered, and returns what `until` gave.
async fn dropped<T>(call: impl Future, until: impl Future<Output = T>) -> T {
    let (mut call, mut until) = (pin!(call), pin!(until));
    poll_fn(|context| match until.as_mut().poll(context) {
        Poll::Ready(given) => Poll::Ready(given),
        Poll::Pending => {
            assert!(call.as_mut().poll(context).is_pending());
            Poll::Pending
        }
    })
    .await
}

/// A live write whose caller drops it while the database commits it lets no call through until it is over, whichever write of the port it is.
///
/// Scenario: for each write of the port, in a schema of its own as `kept` leaves it, a transaction of another's holds what the write's commit waits for; the write is made and dropped as it waits there; each read of the port is asked for; the other lets go, and once the write is over, each read is asked for again.
///
/// Expected behavior:
/// - while the write is in flight each read is unavailable;
/// - once it is over each is answered.
#[test]
fn a_live_write_dropped_at_its_commit_lets_no_call_through_until_it_is_over() {
    for write in WRITES {
        let Some(place) = database("live_dropped") else {
            return;
        };
        run(async {
            let (pool, tables) = store(&place).await;
            let asks = kept(&tables, &kit()).await;
            commits_wait(&place, &pool, &["runs_attempts", "runs_timers"], "").await;
            let apart = Pool::new(&place).unwrap();
            let holder = standing(&apart, &[&placed(&place, HELD)]).await;

            let holder = dropped(asks.made(&tables, write), waited_on(holder, 1)).await;
            let meanwhile = asks.reads(&tables).await;
            committed(holder, &[]).await.unwrap();
            all_over(&place, &pool).await;

            assert_eq!(meanwhile, [Answer::Unavailable; 6], "{write:?}");
            let after = asks.reads(&tables).await;
            assert_eq!(after, [Answer::Answered; 6], "{write:?}");
        });
    }
}

/// Has the first step of the run `a` given up at an adapter's limit while the database commits it, in the schema of `place`, where the commit then does `then`; asks that adapter for each call of the port that keeps the runs and of the one that reads starts back while the step is in flight, a start of `b` with a key among them, and for a start of `c` with none; and, once the step is over, returns the number of `a`'s record and the live runs, as the adapter reads them, with the live run as the start left it and as the step leaves it.
///
/// It holds that the step and each call meanwhile are unavailable, and that nothing of the two starts is kept.
async fn given_up(place: &Place, then: &str) -> (NonZeroU64, Vec<LiveRun>, [LiveRun; 2]) {
    let mut hurried = (*place).clone();
    hurried.limit = Duration::from_secs(1);
    let (pool, tables) = store(place).await;
    let (space, kit) = (shop(), kit());
    let (mut a, started) = begin(&kit.both, "a", at(0));
    tables.start(&space, &started).await.unwrap();
    let before = a.live();
    commits_wait(place, &pool, &["runs_attempts"], then).await;
    let apart = Pool::new(place).unwrap();
    let holder = standing(&apart, &[&placed(place, HELD)]).await;
    let hurried = Tables::new(Arc::new(Pool::new(&hurried).unwrap()));

    let step = Answer::from(hurried.step(&space, &a.step()).await.unwrap_err());
    let meanwhile = answers(&hurried).await;
    let keyless = hurried.start(&space, &start("c", None)).await;
    committed(holder, &[]).await.unwrap();
    all_over(place, &pool).await;

    assert_eq!(
        (step, meanwhile, keyless),
        (
            Answer::Unavailable,
            [Answer::Unavailable; 6],
            Err(NotKept::Unavailable)
        )
    );
    assert_eq!(
        (
            hurried.named(&space, &orders(), &key("order-42")).await,
            hurried.parts(&space, &run_of("c"), None).await,
        ),
        (Ok(None), Ok(None))
    );
    let record = hurried.parts(&space, &a.run, None).await.unwrap().unwrap();
    let live = hurried.live().await.unwrap();
    (record.number, live, [before, a.live()])
}

/// After a live write that was given up at the pool's limit and that the database keeps in the end, no call is served until it is kept, and every one after sees it.
///
/// Scenario: a step is given up as [`given_up`] has it, and its commit, let go, is made.
///
/// Expected behavior:
/// - the step and each call while it is in flight are unavailable, and nothing of a start asked for then is kept, as [`given_up`] holds;
/// - the record and the live run are as the step leaves them.
#[test]
fn a_live_write_given_up_at_the_limit_and_kept_is_seen_by_every_call_that_is_served() {
    let Some(place) = database("live_kept_after") else {
        return;
    };
    run(async {
        let (number, live, [_, stepped]) = given_up(&place, "").await;

        assert_eq!((number, live), (numbered(2), vec![stepped]));
    });
}

/// After a live write that was given up at the pool's limit and that the database refuses in the end, no call is served until it is refused, and none after sees it.
///
/// Scenario: a step is given up as [`given_up`] has it, and its commit, let go, raises an error.
///
/// Expected behavior:
/// - the step and each call while it is in flight are unavailable, and nothing of a start asked for then is kept, as [`given_up`] holds;
/// - the record and the live run are as the start left them.
#[test]
fn a_live_write_given_up_at_the_limit_and_refused_is_seen_by_no_call_that_is_served() {
    let Some(place) = database("live_refused_after") else {
        return;
    };
    run(async {
        let (number, live, [started, _]) = given_up(&place, "RAISE EXCEPTION 'refused';").await;

        assert_eq!((number, live), (numbered(1), vec![started]));
    });
}

/// An adapter that is made while a live write of another's is in flight serves no call until it is over: a server that starts reads what stays of the one before it.
///
/// Scenario: in a schema as `kept` leaves it, a step is made while a transaction of another's holds what its commit waits for; once it waits there, a second adapter is made over a pool of its own, and asked for each read of the port and for a hand-out of another run, which the store would keep; the other lets go, the step is answered, and the second adapter is asked again.
///
/// Expected behavior:
/// - each read of the second adapter, and its hand-out, is unavailable while the step is in flight, and answered after it;
/// - the step is made.
#[test]
fn an_adapter_made_while_a_live_write_is_in_flight_serves_no_call_until_it_is_over() {
    let Some(place) = database("live_second") else {
        return;
    };
    run(async {
        let (pool, tables) = store(&place).await;
        let asks = kept(&tables, &kit()).await;
        commits_wait(&place, &pool, &["runs_timers"], "").await;
        let apart = Pool::new(&place).unwrap();
        let holder = standing(&apart, &[&placed(&place, HELD)]).await;

        let (step, (second, meanwhile, hand_out)) = both(
            Box::pin(asks.made(&tables, Write::Step)),
            Box::pin(async {
                let holder = waited_on(holder, 1).await;
                let second = Tables::new(Arc::new(Pool::new(&place).unwrap()));
                let meanwhile = asks.reads(&second).await;
                let hand_out = asks.made(&second, Write::HandOut).await;
                committed(holder, &[]).await.unwrap();
                (second, meanwhile, hand_out)
            }),
        )
        .await;

        assert_eq!(
            (step, meanwhile, hand_out),
            (
                Answer::Answered,
                [Answer::Unavailable; 6],
                Answer::Unavailable
            )
        );
        assert_eq!(asks.reads(&second).await, [Answer::Answered; 6]);
        let hand_out = asks.made(&second, Write::HandOut).await;
        assert_eq!(hand_out, Answer::Answered);
    });
}

/// A live write whose commit nobody gave up holds no other call up: a request that reads a run meanwhile is served, and so is another live write.
///
/// Scenario: in a schema as `kept` leaves it, over a pool whose limit is four seconds, a step is made while a transaction of another's holds what its commit waits for; once it waits there, each read of the port and the record of the step's run are asked of the same adapter, and a hand-out of another run is made; then the other lets go.
///
/// Expected behavior:
/// - each read is answered, the record as it was before the step, and the hand-out is made;
/// - the step is made.
#[test]
fn a_live_write_whose_commit_nobody_gave_up_holds_no_other_call_up() {
    let Some(mut place) = database("live_beside") else {
        return;
    };
    place.limit = Duration::from_secs(4);
    run(async {
        let (pool, tables) = store(&place).await;
        let asks = kept(&tables, &kit()).await;
        commits_wait(&place, &pool, &["runs_timers"], "").await;
        let apart = Pool::new(&place).unwrap();
        let holder = standing(&apart, &[&placed(&place, HELD)]).await;

        let (step, (reads, record, hand_out)) = both(
            Box::pin(asks.made(&tables, Write::Step)),
            Box::pin(async {
                let holder = waited_on(holder, 1).await;
                let reads = asks.reads(&tables).await;
                let record = tables.parts(&shop(), &run_of("d"), None).await;
                let hand_out = asks.made(&tables, Write::HandOut).await;
                committed(holder, &[]).await.unwrap();
                (reads, record.unwrap().unwrap().number, hand_out)
            }),
        )
        .await;

        assert_eq!((step, hand_out), (Answer::Answered, Answer::Answered));
        assert_eq!((reads, record), ([Answer::Answered; 6], numbered(1)));
    });
}
