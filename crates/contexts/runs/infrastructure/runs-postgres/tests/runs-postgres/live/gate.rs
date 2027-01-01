// SPDX-License-Identifier: Apache-2.0
//! While it is not known whether a live write was kept, no call of the ports is served: neither after a write that its caller dropped or that was given up at the pool's limit, as it commits or amid its statements, nor by an adapter that is made while a write of another's is in flight; and an ask takes away the doubts that stood as it was sent, and none that was left since, and none where the database refuses it. A write of the port that keeps the runs leaves no doubt; and while none stands, a live write holds no call up at the gate.

use std::future::{Future, poll_fn};
use std::num::NonZeroU64;
use std::pin::pin;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::task::Poll;
use std::time::Duration;

use kept_live_runs::{KeptLiveRuns, LiveRun};
use kept_runs::{KeptRuns, NotKept};
use kinegraph_runs_postgres::Tables;
use postgres::Pool;
use tokio::sync::oneshot;

use super::asking::ASK;
use super::{WRITES, Write, kept};
use crate::answer::Answer;
use crate::answers::answers;
use crate::made::{key, numbered, orders, shop, start, write};
use crate::place::{Place, both, database, run, said_to};
use crate::relay::{Way, relayed};
use crate::store::{placed, planted, run_of, store};
use crate::waiting::{committed, standing, waited_on};
use crate::walked::{Walking, at, begin, kit};

/// What locks the table for which [`waits`] has a commit or a statement wait.
const HELD: &str = "LOCK TABLE @held";

/// Makes the table `held`, and the function of a trigger that waits until nobody holds it and then does `then`, in the schema of `place`.
async fn waits(place: &Place, pool: &Pool, then: &str) {
    let waits = format!(
        "CREATE FUNCTION @waits() RETURNS trigger LANGUAGE plpgsql \
         AS $$ BEGIN LOCK TABLE @held IN SHARE MODE; {then} RETURN NULL; END $$"
    );
    planted(place, pool, &["CREATE TABLE @held ()", &waits]).await;
}

/// Makes each transaction that wrote a row of any of `tables` wait, as it commits, until nobody holds the table `held`, and then do `then`, in the schema of `place`.
async fn commits_wait(place: &Place, pool: &Pool, tables: &[&str], then: &str) {
    waits(place, pool, then).await;
    for table in tables {
        let waited = format!(
            "CREATE CONSTRAINT TRIGGER waited AFTER INSERT OR UPDATE OR DELETE ON @{table} \
             DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION @waits()"
        );
        planted(place, pool, &[&waited]).await;
    }
}

/// Makes the statement by which a step sets its timer wait until nobody holds the table `held`, for as long as it is held: the statement before it, which writes the step's attempts, takes the database's own limit off those after it. In the schema of `place`.
async fn timers_wait(place: &Place, pool: &Pool) {
    waits(place, pool, "").await;
    let unhurried = "CREATE FUNCTION @unhurried() RETURNS trigger LANGUAGE plpgsql \
         AS $$ BEGIN SET LOCAL statement_timeout = 0; RETURN NULL; END $$";
    let after = |name: &str, table: &str| {
        format!(
            "CREATE TRIGGER {name} AFTER INSERT ON @{table} \
             FOR EACH STATEMENT EXECUTE FUNCTION @{name}()"
        )
    };
    let (attempts, timers) = (
        after("unhurried", "runs_attempts"),
        after("waits", "runs_timers"),
    );
    planted(place, pool, &[unhurried, &attempts, &timers]).await;
}

/// Waits until every live write of the store in the schema of `place` is over, by the lock that each holds until it is, taken alone.
async fn all_over(place: &Place, pool: &Pool) {
    let class = i32::from_be_bytes(*b"kglw");
    let schema = place.schema.name();
    let alone = format!("SELECT pg_advisory_xact_lock({class}, hashtext('{schema}'))");
    said_to(pool, &[&alone]).await;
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

/// Tables of which each write of the port writes a row of one: an attempt, a timer, or, of a message, the progress.
const WRITTEN: [&str; 3] = ["runs_attempts", "runs_timers", "runs_progress"];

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
            commits_wait(&place, &pool, &WRITTEN, "").await;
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

/// Where the first step of a run waits until its caller has given it up, and what the database makes of it after.
#[derive(Clone, Copy)]
enum GivenUp {
    /// As it commits, and it is kept.
    Kept,
    /// As it commits, and it is refused.
    Refused,
    /// At the statement that sets its timer. The database makes that one and those after it, and keeps the step, or it ends the step where it finds its caller gone as it answers.
    Midway,
}

/// Has the first step of the run `a` given up at an adapter's limit of three seconds, in the schema of `place`, as `how` says; asks that adapter for each call of the port that keeps the runs and of the one that reads starts back while the step is in flight, a start of `b` with a key among them, and for a start of `c` with none; and, once the step is over, returns the number of `a`'s record and the live runs, as the adapter reads them, with the live run as the start left it and as the step leaves it.
///
/// It holds that the step and each call meanwhile are unavailable, and that nothing of the two starts is kept.
///
/// It rests on those three seconds, since a limit has to pass. The step sends the call that commits only once its first call was answered: a test's process that is not run for about three seconds before then has the step given up with nothing sent to commit. No write is in flight then, each call meanwhile is answered, and the test fails. Each call after the step has the three seconds too.
async fn given_up(place: &Place, how: GivenUp) -> (NonZeroU64, Vec<LiveRun>, [LiveRun; 2]) {
    let mut hurried = (*place).clone();
    hurried.limit = Duration::from_secs(3);
    let (pool, tables) = store(place).await;
    let (space, kit) = (shop(), kit());
    let (mut a, started) = begin(&kit.both, "a", at(0));
    tables.start(&space, &started).await.unwrap();
    let before = a.live();
    let refuses = "RAISE EXCEPTION 'refused';";
    match how {
        GivenUp::Kept => commits_wait(place, &pool, &["runs_attempts"], "").await,
        GivenUp::Refused => commits_wait(place, &pool, &["runs_attempts"], refuses).await,
        GivenUp::Midway => timers_wait(place, &pool).await,
    }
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
        let (number, live, [_, stepped]) = given_up(&place, GivenUp::Kept).await;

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
        let (number, live, [started, _]) = given_up(&place, GivenUp::Refused).await;

        assert_eq!((number, live), (numbered(1), vec![started]));
    });
}

/// After a live write that was given up at the pool's limit amid its statements, no call is served until it is over, and every one after sees it, or none does.
///
/// Scenario: a step is given up as [`given_up`] has it, while the statement that sets its timer waits; let go, the database makes that statement and those after it, the commit among them, or it ends the step where it finds its caller gone as it answers.
///
/// Expected behavior:
/// - the step and each call while it is in flight are unavailable, and nothing of a start asked for then is kept, as [`given_up`] holds;
/// - the record and the live run are both as the step leaves them, or both as the start left them.
#[test]
fn a_live_write_given_up_amid_its_statements_is_seen_by_every_call_that_is_served_or_by_none() {
    let Some(place) = database("live_midway") else {
        return;
    };
    run(async {
        let (number, live, [started, stepped]) = given_up(&place, GivenUp::Midway).await;

        let stays = (number, live);
        let kept = (numbered(2), vec![stepped]);
        let ended = (numbered(1), vec![started]);
        assert!(stays == kept || stays == ended, "{stays:?}");
    });
}

/// A doubt that a live write leaves while an ask is out stands after that ask's answer, which was given before the write; and a call that comes while another's ask is out sends its own.
///
/// Scenario: in a schema as `kept` leaves it, an adapter is made whose connections go through a relay that counts the asks and holds the first one's answer back; its first call, for the live runs, sends that ask. While the answer is held, a step is made by the same adapter, and dropped as its commit waits for what a transaction of another's holds; the asks are counted there; then the answer is let go, and the first call ends. Each read of the port is asked for; the other lets go, and once the step is over, each read is asked for again.
///
/// Expected behavior:
/// - two asks were sent by the time that the step is dropped, the first call's and the step's own;
/// - the first call is answered, since no write was in flight as it asked;
/// - each read after it is unavailable while the step is in flight, and answered once it is over.
#[test]
fn a_doubt_left_while_an_ask_is_out_stands_after_its_answer() {
    let Some(place) = database("live_since") else {
        return;
    };
    let (told, held) = oneshot::channel();
    let (let_go, going) = mpsc::channel::<()>();
    let sent = Arc::new(AtomicUsize::new(0));
    let asked = Arc::clone(&sent);
    let holding = Arc::new(Mutex::new(Some((told, going))));
    let not_held = Arc::clone(&holding);
    let through = relayed(&place, move |way, piece| {
        if way == Way::Asked {
            let asks = piece
                .windows(ASK.len())
                .any(|bytes| bytes == ASK.as_bytes());
            asked.fetch_add(usize::from(asks), Ordering::SeqCst);
        } else if asked.load(Ordering::SeqCst) > 0 {
            let held = holding.lock().unwrap().take();
            if let Some((told, going)) = held {
                told.send(()).unwrap();
                let _ = going.recv();
            }
        }
    });
    run(async {
        let (pool, tables) = store(&place).await;
        let asks = kept(&tables, &kit()).await;
        commits_wait(&place, &pool, &["runs_timers"], "").await;
        let apart = Pool::new(&place).unwrap();
        let holder = standing(&apart, &[&placed(&place, HELD)]).await;
        let through = Tables::new(Arc::new(Pool::new(&through).unwrap()));

        let (first, (asks_sent, holder)) = both(
            Box::pin(async {
                let first = through.live().await;
                drop(not_held.lock().unwrap().take());
                first
            }),
            Box::pin(async {
                held.await.unwrap();
                let step = asks.made(&through, Write::Step);
                let holder = dropped(step, waited_on(holder, 1)).await;
                let asks_sent = sent.load(Ordering::SeqCst);
                let_go.send(()).unwrap();
                (asks_sent, holder)
            }),
        )
        .await;
        let meanwhile = asks.reads(&through).await;
        committed(holder, &[]).await.unwrap();
        all_over(&place, &pool).await;

        assert_eq!(asks_sent, 2);
        assert!(first.is_ok());
        assert_eq!(meanwhile, [Answer::Unavailable; 6]);
        assert_eq!(asks.reads(&through).await, [Answer::Answered; 6]);
    });
}

/// A call whose ask the database refuses is unavailable, though no live write is in flight, and the doubt stands after it.
///
/// Scenario: in a schema as `kept` leaves it, where every write is over, an adapter is made whose connections go through a relay that writes another name for the view that the ask reads; each read of the port is asked for, one after another; then the relay changes nothing, and each is asked for again.
///
/// Expected behavior:
/// - each read is unavailable while its ask is refused: the first is not served without an answer, and each after it asks again;
/// - each is answered once the ask is, so nothing but the refusal kept them from it.
#[test]
fn a_call_whose_ask_is_refused_is_not_served() {
    let Some(place) = database("live_unasked") else {
        return;
    };
    let refused = Arc::new(AtomicBool::new(true));
    let refusing = Arc::clone(&refused);
    let through = relayed(&place, move |_, piece| {
        let word = piece.windows(ASK.len()).position(|at| at == ASK.as_bytes());
        if let Some(start) = word.filter(|_| refusing.load(Ordering::SeqCst)) {
            piece[start + ASK.len() - 1] = b'_';
        }
    });
    run(async {
        let (_, tables) = store(&place).await;
        let asks = kept(&tables, &kit()).await;
        let through = Tables::new(Arc::new(Pool::new(&through).unwrap()));

        let unasked = asks.reads(&through).await;
        refused.store(false, Ordering::SeqCst);

        assert_eq!(unasked, [Answer::Unavailable; 6]);
        assert_eq!(asks.reads(&through).await, [Answer::Answered; 6]);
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

/// A start and a write of the port that keeps the runs, each dropped by its caller while the database commits it, leave no doubt: a call after them is served, though a live write is in flight.
///
/// Scenario: in a schema as `kept` leaves it, one transaction of another's holds the lock of the live writes, as one that is in flight does, and a second holds what a commit that wrote a run's row waits for; the adapter that wrote the schema, in which no doubt stands, is asked for a start and then for a write of the record of `d`, each dropped as it waits there; then each read of the port is asked for, and the two let go.
///
/// Expected behavior:
/// - each read is answered.
#[test]
fn a_start_and_a_write_dropped_at_their_commits_leave_no_doubt() {
    let Some(place) = database("live_undoubted") else {
        return;
    };
    run(async {
        let (pool, tables) = store(&place).await;
        let asks = kept(&tables, &kit()).await;
        commits_wait(&place, &pool, &["runs_records"], "").await;
        let apart = Pool::new(&place).unwrap();
        let class = i32::from_be_bytes(*b"kglw");
        let schema = place.schema.name();
        let own = format!("SELECT pg_advisory_xact_lock_shared({class}, hashtext('{schema}'))");
        let live = standing(&apart, &[&own]).await;
        let holder = standing(&apart, &[&placed(&place, HELD)]).await;
        let (space, z, d) = (shop(), start("z", None), run_of("d"));
        let second = write(2, vec![]);

        let holder = dropped(tables.start(&space, &z), waited_on(holder, 1)).await;
        let holder = dropped(tables.write(&space, &d, &second), waited_on(holder, 2)).await;
        let reads = asks.reads(&tables).await;
        committed(holder, &[]).await.unwrap();
        live.rollback().await.unwrap();

        assert_eq!(reads, [Answer::Answered; 6]);
    });
}

/// While no doubt stands, a live write holds no other call up at the gate: a request that reads a run meanwhile is served, and so is another live write.
///
/// Scenario: in a schema as `kept` leaves it, the adapter that wrote it, in which no doubt stands, makes a step while a transaction of another's holds what its commit waits for; once it waits there, each read of the port and the record of the step's run are asked of the same adapter, and a hand-out of another run is made; then the other lets go.
///
/// Expected behavior:
/// - each read is answered, the record as it was before the step, and the hand-out is made;
/// - the step is made.
#[test]
fn while_no_doubt_stands_a_live_write_holds_no_other_call_up() {
    let Some(place) = database("live_beside") else {
        return;
    };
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
