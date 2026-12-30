// SPDX-License-Identifier: Apache-2.0
//! What the adapter asks of the database to know whether a live write is in flight: when it asks, in how many round trips beside a call's own, and which locks it takes for a live write's.

use std::sync::{Arc, Mutex, PoisonError};

use kept_live_runs::KeptLiveRuns;
use kept_runs::KeptRuns;
use kept_starts::KeptStarts;
use kinegraph_runs_postgres::Tables;
use postgres::Pool;

use crate::all_or_none::{REFUSING, Refuses, refusing};
use crate::answer::Answer;
use crate::answers::answered;
use crate::made::{shop, start, write};
use crate::place::{Place, database, run};
use crate::relay::{Way, relayed};
use crate::store::{planted, run_of, store};
use crate::waiting::standing;
use crate::walked::{Walking, at, begin, kit};

/// The word by which the ask is told apart from every other statement of the adapter.
pub(super) const ASK: &str = "FROM pg_catalog.pg_locks";

/// The words by which a call's messages are told apart, each with what the test calls it: the beginning and the ends of a transaction, the taking of the live writes' lock, and the ask for it.
const WORDS: [(&str, &str); 5] = [
    ("BEGIN ISOLATION", "begin"),
    ("pg_advisory_xact_lock_shared", "lock"),
    (ASK, "ask"),
    ("COMMIT\0", "commit"),
    ("ROLLBACK\0", "rollback"),
];

/// Returns which of [`WORDS`] stand in `bytes`, in their order there.
fn words(bytes: &[u8]) -> String {
    let mut found: Vec<(usize, &str)> = (WORDS.iter())
        .flat_map(|(word, called)| {
            (bytes.windows(word.len()).enumerate())
                .filter(|(_, bytes)| *bytes == word.as_bytes())
                .map(|(place, _)| (place, *called))
        })
        .collect();
    found.sort_unstable();
    let called: Vec<&str> = found.into_iter().map(|(_, called)| called).collect();
    called.join(" ")
}

/// What went through a relay: each run of bytes that went one way before any came the other.
type Turns = Arc<Mutex<Vec<(Way, Vec<u8>)>>>;

/// Returns the round trips that went through the relay of `turns` since it was last asked, each as [`words`] writes what was asked in it; the making of a connection holds none of them, and is left out.
fn asked(turns: &Turns) -> Vec<String> {
    let turns = std::mem::take(&mut *turns.lock().unwrap_or_else(PoisonError::into_inner));
    (turns.iter())
        .filter(|(way, _)| *way == Way::Asked)
        .map(|(_, bytes)| words(bytes))
        .filter(|words| !words.is_empty())
        .collect()
}

/// Returns an adapter over the database of `place`, reached through a relay that notes what goes through it, and the notes.
fn noted(place: &Place) -> (Tables, Turns) {
    let turns = Turns::default();
    let noting = Arc::clone(&turns);
    let through = relayed(place, move |way, piece| {
        let mut turns = noting.lock().unwrap_or_else(PoisonError::into_inner);
        match turns.last_mut() {
            Some((last, bytes)) if *last == way => bytes.extend_from_slice(piece),
            _ => turns.push((way, piece.to_vec())),
        }
    });
    (Tables::new(Arc::new(Pool::new(&through).unwrap())), turns)
}

/// The first call of an adapter asks whether a live write is in flight, in one round trip and one transaction of its own before the call's; no call after it asks, since every commit is settled, and each takes the round trips of its own alone.
///
/// Scenario: through a relay that notes what is asked in each round trip, a new adapter is asked for the starts of pending runs, for the start of `b`, for a write of `b` and for the record of `b`; then for the first step of `a`, which is made, for its second, which the store refuses as not the next, and for the live runs; and then, where a table refuses every write, for a hand-out, whose commit the database refuses, and for the live runs again.
///
/// Expected behavior:
/// - the first call is two round trips, the ask, begun and committed, and then its own;
/// - a read and a start with no key are one round trip after it, and a write two;
/// - each live write takes the lock in the first of its two;
/// - after the write that was refused, no call asks.
#[test]
fn the_first_call_asks_once_and_no_later_one_while_every_commit_is_settled() {
    let Some(place) = database("live_asked") else {
        return;
    };
    run(async {
        let (pool, tables) = store(&place).await;
        planted(&place, &pool, &[REFUSING]).await;
        let (space, kit) = (shop(), kit());
        let (mut a, started) = begin(&kit.thin, "a", at(0));
        tables.start(&space, &started).await.unwrap();
        let (tables, turns) = noted(&place);

        tables.pending().await.unwrap();
        assert_eq!(asked(&turns), ["begin ask commit", "begin commit"]);
        let b = run_of("b");
        tables.start(&space, &start("b", None)).await.unwrap();
        tables.write(&space, &b, &write(2, vec![])).await.unwrap();
        tables.parts(&space, &b, None).await.unwrap();
        assert_eq!(
            asked(&turns),
            ["begin commit", "begin", "commit", "begin commit"]
        );

        let step = a.step();
        tables.step(&space, &step).await.unwrap();
        let again = answered(tables.step(&space, &step).await);
        tables.live().await.unwrap();
        assert_eq!(again, Answer::Answered);
        assert_eq!(
            asked(&turns),
            [
                "begin lock",
                "commit",
                "begin lock",
                "rollback",
                "begin commit"
            ]
        );

        let hand_out = a.handing(&kit.worker, at(0));
        refusing(&place, &pool, "runs_attempts", Refuses::Every).await;
        let refused = answered(tables.hand_out(&space, &hand_out).await);
        tables.live().await.unwrap();
        assert_eq!(refused, Answer::Unavailable);
        assert_eq!(asked(&turns), ["begin lock", "commit", "begin commit"]);
    });
}

/// The lock of the live writes is known by its whole key: a lock that differs in one thing of it is not taken for it.
///
/// Scenario: a transaction of another's holds, one after another, the store's own lock, as a live write holds it; one whose first key is another; one whose second is another schema's; one of a single key made of the same two halves; and the same two keys in another database. While each is held, an adapter that is new is asked for the live runs.
///
/// Expected behavior:
/// - under the store's own lock the call is unavailable;
/// - under each other it is answered.
#[test]
fn a_lock_of_another_key_is_not_taken_for_a_live_write_s() {
    let Some(place) = database("live_keys") else {
        return;
    };
    let mut elsewhere = (*place).clone();
    "postgres".clone_into(&mut elsewhere.name);
    let class = i32::from_be_bytes(*b"kglw");
    let schema = place.schema.name();
    let shared = |keys: &str| format!("SELECT pg_advisory_xact_lock_shared({keys})");
    let own = shared(&format!("{class}, hashtext('{schema}')"));
    let halves = format!("({class}::bigint << 32) | (hashtext('{schema}')::bigint & 4294967295)");
    let held = [
        (&*place, own.clone()),
        (
            &*place,
            shared(&format!("{class} + 1, hashtext('{schema}')")),
        ),
        (&*place, shared(&format!("{class}, hashtext('{schema}_')"))),
        (&*place, shared(&halves)),
        (&elsewhere, own),
    ];
    let answers = run(async {
        store(&place).await;
        let mut answers = Vec::new();
        for (database, lock) in &held {
            let apart = Pool::new(database).unwrap();
            let holder = standing(&apart, &[lock]).await;
            let tables = Tables::new(Arc::new(Pool::new(&place).unwrap()));
            answers.push(answered(tables.live().await));
            holder.rollback().await.unwrap();
        }
        answers
    });

    let [own, others @ ..] = answers.as_slice() else {
        panic!("no answer");
    };
    assert_eq!(*own, Answer::Unavailable);
    assert_eq!(others, [Answer::Answered; 4]);
}
