// SPDX-License-Identifier: Apache-2.0
//! The port's calls that one run makes, counted, with the statements that the adapter's head states for each: the figures that the delivery reports of store calls per run, until a count of SQLite's own measures the statements.

use std::num::NonZeroU64;
use std::sync::{Mutex, PoisonError};

use access::Space;
use at_once::at_once;
use graphs::WorkflowName;
use kept_runs::{Keep, KeptParts, KeptRuns, KeptStart, NotKept, NotRead};
use kinegraph_runs_sqlite::Tables;
use runs::record::RecordWrite;
use runs::{RunId, StartKey};

use crate::files::in_memory;
use crate::made::{numbered, part, shop, start, write};

/// The writes and the updates of the run counted: each write changes the run's own fields and adds a firing, and each update reads what changed after the write before it.
const WRITES: u64 = 3;

/// The calls of each kind that an adapter was asked, and the statements that the adapter's head states that they ran.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Calls {
    /// The calls of `named`.
    named: usize,
    /// The calls of `start`.
    start: usize,
    /// The calls of `parts`.
    parts: usize,
    /// The calls of `write`.
    write: usize,
    /// The statements that the calls ran, each counting its begin and its commit.
    statements: usize,
}

/// The adapter, with the calls that it was asked counted.
struct Counted {
    /// The adapter.
    tables: Tables,
    /// What was counted.
    calls: Mutex<Calls>,
}

impl Counted {
    /// Counts a call as `count` says.
    fn count(&self, count: impl FnOnce(&mut Calls)) {
        count(&mut self.calls.lock().unwrap_or_else(PoisonError::into_inner));
    }
}

impl KeptRuns for Counted {
    async fn named(
        &self,
        space: &Space,
        workflow: &WorkflowName,
        key: &StartKey,
    ) -> Result<Option<RunId>, NotRead> {
        self.count(|calls| {
            calls.named += 1;
            calls.statements += 1;
        });
        self.tables.named(space, workflow, key).await
    }

    async fn start(&self, space: &Space, start: &KeptStart) -> Result<Keep, NotKept> {
        let answer = self.tables.start(space, start).await;
        let kept = start.record.parts.len() + if start.key.is_some() { 5 } else { 4 };
        let statements = match &answer {
            Ok(Keep::Named(_)) => 4,
            Ok(Keep::Kept) | Err(_) => kept,
        };
        self.count(|calls| {
            calls.start += 1;
            calls.statements += statements;
        });
        answer
    }

    async fn parts(
        &self,
        space: &Space,
        run: &RunId,
        after: Option<NonZeroU64>,
    ) -> Result<Option<KeptParts>, NotRead> {
        let answer = self.tables.parts(space, run, after).await;
        let statements = match &answer {
            Ok(Some(kept)) if after.is_none_or(|after| after < kept.number) => 4,
            Ok(Some(_) | None) | Err(_) => 3,
        };
        self.count(|calls| {
            calls.parts += 1;
            calls.statements += statements;
        });
        answer
    }

    async fn write(&self, space: &Space, run: &RunId, write: &RecordWrite) -> Result<(), NotKept> {
        let answer = self.tables.write(space, run, write).await;
        let statements = write.parts.len() + if write.ends { 6 } else { 4 };
        self.count(|calls| {
            calls.write += 1;
            calls.statements += statements;
        });
        answer
    }
}

/// One run's start, writes, whole read and updates make one call each, and the statements that the head states.
///
/// Scenario: through an adapter in memory whose calls are counted, the run `a` is started with a key, its first write holding its own fields; then it is written `WRITES` times, each write changing its own fields and adding a firing, and after each write what changed since the write before is read; then its record is read whole.
///
/// Expected behavior:
/// - one start, `WRITES` writes and `WRITES + 1` reads of the record, and no other call;
/// - `1 + 5` statements for the start, `2 + 4` for each write, and 4 for each read: 40 in all for three writes.
#[test]
fn one_run_makes_one_call_for_each_start_write_and_read() {
    let counted = Counted {
        tables: in_memory(),
        calls: Mutex::new(Calls::default()),
    };
    let run = RunId("a".to_owned());
    at_once(counted.start(&shop(), &start("a", Some("order-42"))))
        .unwrap()
        .unwrap();
    for number in 2..=WRITES + 1 {
        let firing = format!("node{number} []");
        let parts = vec![
            part("run", "", "", number),
            part("firings", &firing, &firing, number),
        ];
        at_once(counted.write(&shop(), &run, &write(number, parts)))
            .unwrap()
            .unwrap();
        let update = at_once(counted.parts(&shop(), &run, Some(numbered(number - 1))));
        assert_eq!(
            update.unwrap().unwrap().map(|kept| kept.parts.len()),
            Some(2)
        );
    }
    at_once(counted.parts(&shop(), &run, None))
        .unwrap()
        .unwrap();

    assert_eq!(
        *counted.calls.lock().unwrap(),
        Calls {
            named: 0,
            start: 1,
            parts: 4,
            write: 3,
            statements: 40,
        }
    );
}
