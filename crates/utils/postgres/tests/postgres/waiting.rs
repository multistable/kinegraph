// SPDX-License-Identifier: Apache-2.0
//! A transaction of another's that stands in the adapter's way, and that waits, in the database, until the adapter waits on it: so a test puts one act between two statements of another by the locks that they take, and never by a time.

use kinegraph_postgres::{NotCommitted, Pool, Transaction};

use crate::place::plain;

/// Begins a write on a connection of `pool`, sends `texts` in it, each one statement, and returns it, open: what it locked and wrote it holds until it ends. It is not chosen to end a deadlock, since it looks for one after ten minutes, and each statement after these is given ten seconds.
pub(crate) async fn standing(pool: &Pool, texts: &[&str]) -> Transaction {
    let settings = ["SET LOCAL deadlock_timeout = '10min'"];
    let statements: Vec<_> = (settings.iter().chain(texts))
        .map(|text| plain(text))
        .collect();
    let writing = pool.take().await.unwrap().write();
    let (writing, _) = writing.send(&statements).await.unwrap();
    let (writing, _) = writing
        .send(&[plain("SET LOCAL statement_timeout = '10s'")])
        .await
        .unwrap();
    writing
}

/// Waits in `holder` until `count` others wait on it, each by itself or through another that does, and returns it.
pub(crate) async fn waited_on(holder: Transaction, count: usize) -> Transaction {
    let waiting = |on: &str| {
        format!(
            "SELECT DISTINCT pid FROM pg_catalog.pg_locks \
             WHERE NOT granted AND pg_catalog.pg_blocking_pids(pid) && ARRAY ({on})"
        )
    };
    let by_itself = waiting("SELECT pg_catalog.pg_backend_pid()");
    let through = waiting(&by_itself);
    let (holder, _) = holder
        .send(&[plain(&format!(
            "DO $$ BEGIN \
             WHILE (SELECT count(*) FROM ({by_itself} UNION {through}) AS waits) < {count} \
             LOOP PERFORM pg_catalog.pg_sleep(0.01); END LOOP; END $$"
        ))])
        .await
        .unwrap();
    holder
}

/// Sends `texts` in `holder`, each one statement, and commits it.
pub(crate) async fn committed(holder: Transaction, texts: &[&str]) -> Result<(), NotCommitted> {
    let statements: Vec<_> = texts.iter().map(|text| plain(text)).collect();
    holder.commit(&statements).await.map(|_| ())
}
