// SPDX-License-Identifier: Apache-2.0
//! What the server's activities say of a try that fails, on Temporal's development server: what no later try mends at `error`, once across an activity's tries, at the first try that meets it, whatever the tries before it met; and what a later try may mend, a call that is not served, at `warn` at each try.

use std::time::Duration;

use kinegraph_kept_deployments::NotRead as NotGiven;
use kinegraph_kept_runs::NotRead;
use kinegraph_runner::case;
use log::Level;

use crate::said::{listen, said_with};
use crate::stored::Unkept;
use crate::temporal::{Rig, carried, expected, graphs};

/// The time within which a test's run ends.
const LIMIT: Duration = Duration::from_secs(60);

/// Returns the level of each line that [`lines`] returns, in their order.
async fn levels(rig: Rig, fail: impl FnOnce(&Rig), about: &str) -> Vec<Level> {
    let lines = lines(rig, fail, about).await;
    lines.into_iter().map(|(level, _)| level).collect()
}

/// Starts the case `thin_small`, has `fail` set the faults with which its reading is answered, carries the run to its end with time skipped, and returns each line said of it that holds `about`, with its level, in their order, once the run's record is shown to give what the runners' suite expects of the case.
async fn lines(rig: Rig, fail: impl FnOnce(&Rig), about: &str) -> Vec<(Level, String)> {
    let case = case("thin_small").unwrap();
    rig.deploy(&case);
    let run = rig.start(&case, &graphs()).await;
    fail(&rig);
    let body = async {
        rig.skip_time(&run).await;
        rig.ended(&run).await;
    };
    rig.serving(&graphs(), Box::pin(body)).await;
    assert_eq!(rig.observed(&run).await, expected(&case));
    let said = said_with(&run.0);
    said.into_iter()
        .filter(|(_, line)| line.contains(about))
        .collect()
}

/// A revision's graph that is not given for a cause other than a call not served is said once at `error`, at the first try that meets it, after a try whose call was not served, and the run goes on once the graph is given.
///
/// Scenario: the case `thin_small` is started; the next reading of a revision is not served, and the two after it answer that what is kept cannot be read back; a worker whose map holds no graph then carries the run, with time skipped.
///
/// Expected behavior:
/// - of the four tries of the start's reading, the lines that say that the run's graph is not given are one at `warn`, then one at `error`, each saying, after "is not given: ", `not_given`'s words of its cause, "what keeps the deployments did not serve the call", and "its revision cannot be read back, or its texts are not the revision that they were kept as", up to the `;` that the tries' words follow;
/// - the run ends, and its record gives what the runners' suite expects of the case.
///
/// It breaks where the line is said at each try that meets it, where it is said at the activity's first try alone, and where the line says another cause than the one met.
#[test]
fn a_graph_that_is_not_given_is_said_once() {
    listen();
    carried(LIMIT, |rig| async move {
        let fail = |rig: &Rig| {
            let faults = [
                NotGiven::Unavailable,
                NotGiven::Unreadable,
                NotGiven::Unreadable,
            ];
            rig.deployments.fail(&faults);
        };
        let lines = lines(rig, fail, "is not given").await;
        let levels: Vec<Level> = lines.iter().map(|(level, _)| *level).collect();
        assert_eq!(levels, [Level::Warn, Level::Error], "{lines:?}");
        let unserved = "what keeps the deployments did not serve the call";
        let unreadable = "its revision cannot be read back, or its texts are not the revision that they were kept as";
        let says = |line: &str, why: &str| line.contains(&format!("is not given: {why};"));
        assert!(says(&lines[0].1, unserved), "{lines:?}");
        assert!(says(&lines[1].1, unreadable), "{lines:?}");
    });
}

/// A written start that cannot be read back is said once at `error`, at the first try that meets it, after a try whose read was not served.
///
/// Scenario: the case `thin_small` is started; the next reading of its written start is not served, and the two after it answer that what is kept cannot be read back; the run is then carried with time skipped.
///
/// Expected behavior:
/// - the lines said of the start of the run are one at `warn`, then one at `error`;
/// - the run ends, and its record gives what the runners' suite expects of the case.
///
/// It breaks where the line is said at each try that meets it, and where it is said at the activity's first try alone.
#[test]
fn a_start_that_cannot_be_read_back_is_said_once() {
    listen();
    carried(LIMIT, |rig| async move {
        let fail = |rig: &Rig| {
            let faults = [
                NotRead::Unavailable,
                NotRead::Unreadable,
                NotRead::Unreadable,
            ];
            rig.store.fail_starts(&faults);
        };
        let levels = levels(rig, fail, "the start of the run").await;
        assert_eq!(levels, [Level::Warn, Level::Error]);
    });
}

/// A written start whose record is kept nowhere is said once at `error`, at the first try that meets it, after a try whose read was not served.
///
/// Scenario: the case `thin_small` is started; the next reading of its record is not served, and the two after it answer that no record of the run is kept; the run is then carried with time skipped.
///
/// Expected behavior:
/// - the lines said of the run's record are one at `warn`, then one at `error`;
/// - the run ends, and its record gives what the runners' suite expects of the case.
///
/// It breaks where the line is said at each try that meets it, and where it is said at the activity's first try alone.
#[test]
fn a_record_kept_nowhere_is_said_once() {
    listen();
    carried(LIMIT, |rig| async move {
        let fail = |rig: &Rig| {
            let answers = [
                Unkept::NotRead(NotRead::Unavailable),
                Unkept::Nowhere,
                Unkept::Nowhere,
            ];
            rig.store.fail_records(&answers);
        };
        let levels = levels(rig, fail, "record").await;
        assert_eq!(levels, [Level::Warn, Level::Error]);
    });
}

/// Two things that no later try mends, met by one activity one after the other, are each said once at `error`.
///
/// Scenario: the case `thin_small` is started; the next reading of its written start answers that what is kept cannot be read back, and the reading of its record after that, that no record of the run is kept; the run is then carried with time skipped.
///
/// Expected behavior:
/// - of the three tries of the start's reading, the lines said of the start of the run are two at `error`: that it is not read, then that its record is kept nowhere;
/// - the run ends, and its record gives what the runners' suite expects of the case.
///
/// It breaks where one mark stands for every line that a try says once: the second line is then not said.
#[test]
fn two_things_that_no_later_try_mends_are_each_said_once() {
    listen();
    carried(LIMIT, |rig| async move {
        let fail = |rig: &Rig| {
            rig.store.fail_starts(&[NotRead::Unreadable]);
            rig.store.fail_records(&[Unkept::Nowhere]);
        };
        let levels = levels(rig, fail, "the start of the run").await;
        assert_eq!(levels, [Level::Error, Level::Error]);
    });
}

/// What a later try may mend is said at `warn` after a line that no later try mends was said, and the line said once is not said again after a try that said nothing once.
///
/// Scenario: the case `thin_small` is started; the next reading of a revision answers that what is kept cannot be read back, the one after it is not served, and the one after that answers again that what is kept cannot be read back; a worker whose map holds no graph then carries the run, with time skipped.
///
/// Expected behavior:
/// - of the four tries of the start's reading, the lines that say that the run's graph is not given are one at `error`, then one at `warn`;
/// - the run ends, and its record gives what the runners' suite expects of the case.
///
/// It breaks where what a later try may mend is not said once a line was said once, and where the mark does not outlive a try that records none, the third try then saying `error` again: the second is held of Temporal's development server as the tests pin it, which hands a try the last detail recorded, across a try that recorded none.
#[test]
fn what_a_later_try_may_mend_is_said_after_a_line_said_once() {
    listen();
    carried(LIMIT, |rig| async move {
        let fail = |rig: &Rig| {
            let faults = [
                NotGiven::Unreadable,
                NotGiven::Unavailable,
                NotGiven::Unreadable,
            ];
            rig.deployments.fail(&faults);
        };
        let levels = levels(rig, fail, "is not given").await;
        assert_eq!(levels, [Level::Error, Level::Warn]);
    });
}

/// A revision's graph that is not given because what keeps the deployments did not serve the call is said at `warn` at each try, and never at `error`.
///
/// Scenario: the case `thin_small` is started; the next three readings of a revision are not served; a worker whose map holds no graph then carries the run, with time skipped.
///
/// Expected behavior:
/// - of the four tries of the start's reading, the lines that say that the run's graph is not given are three, each at `warn`;
/// - the run ends, and its record gives what the runners' suite expects of the case.
///
/// It breaks where what a later try may mend is not said.
#[test]
fn a_graph_whose_call_is_not_served_is_said_at_each_try() {
    listen();
    carried(LIMIT, |rig| async move {
        let fail = |rig: &Rig| rig.deployments.fail(&[NotGiven::Unavailable; 3]);
        let levels = levels(rig, fail, "is not given").await;
        assert_eq!(levels, [Level::Warn; 3]);
    });
}
