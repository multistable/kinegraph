// SPDX-License-Identifier: Apache-2.0
//! How a worker serves each of its queues, and how it ends, over a stand-in for what Temporal's library gives. Each that has a twin in `python/kinegraph/tests/sdk/temporal/test_temporal.py` bears its name, but for three, since a worker here is handed its stop, and gives back how its serving ended, where the Python package's `run()` takes a signal and raises:
//!
//! - `a_worker_serves_each_queue_until_its_stop_shuts_every_one_down` is the twin of `test_a_worker_serves_each_queue_until_a_signal_shuts_every_one_down`;
//! - `a_stop_ends_a_worker_that_has_not_connected`, of `test_a_signal_ends_a_worker_that_has_not_connected`;
//! - `an_error_of_temporal_s_worker_ends_the_serving_and_is_not_tried_again`, of `test_an_error_of_temporal_s_worker_ends_run_and_is_not_tried_again`.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::future::pending;
use std::rc::Rc;
use std::time::Duration;

use reach::temporal::Met;
use tokio::sync::watch;
use tokio::time::{Instant, sleep, timeout};

use super::{Ended, Queue, Temporal, served};
use crate::Told;
use crate::connect::{Handed, Reaches};
use crate::given::ran;

/// How long a stopped queue's attempts take to end here.
const ENDING: Duration = Duration::from_secs(1);

/// How a queue of the stand-in's goes.
#[derive(Clone)]
enum Goes {
    /// It serves until it is stopped, and then ends once [`ENDING`] has passed.
    Serves,
    /// It is not made.
    Unmade,
    /// It ends with an error of this text, after this long.
    Fails(&'static str, Duration),
    /// It serves until it is stopped, and then ends with an error of this text.
    FailsStopped(&'static str),
}

/// What happened to the queues of the stand-in, in order.
type Seen = Rc<RefCell<Vec<String>>>;

/// What stands in for Temporal's library.
struct Stood {
    /// How many tries do not reach Temporal, or none where no try ends.
    fails: Option<usize>,
    /// How many tries were made.
    tries: Cell<usize>,
    /// How the queue of each name goes.
    goes: fn(&str) -> Goes,
    /// What happened to the queues.
    seen: Seen,
}

impl Stood {
    /// Returns one whose first try reaches Temporal, and whose queues go as `goes` says.
    fn whose(goes: fn(&str) -> Goes) -> Self {
        Self {
            fails: Some(0),
            tries: Cell::new(0),
            goes,
            seen: Seen::default(),
        }
    }
}

impl Reaches for Stood {
    type Client = ();

    async fn tried(&self, _: Option<Handed>) -> Result<(), Met> {
        self.tries.set(self.tries.get() + 1);
        match self.fails {
            None => pending().await,
            Some(fails) if self.tries.get() <= fails => Err(Met::NotReached),
            Some(_) => Ok(()),
        }
    }
}

/// The stand-in for Temporal's worker of one queue.
struct Stand {
    /// The queue's name.
    name: String,
    /// How it goes.
    goes: Goes,
    /// Holds once it is stopped.
    stop: watch::Sender<bool>,
    /// What happened to the queues.
    seen: Seen,
}

impl Temporal for Stood {
    type Queue = Stand;

    fn queue(&self, (): &(), name: &str) -> Result<Stand, Ended> {
        let goes = (self.goes)(name);
        if matches!(goes, Goes::Unmade) {
            return Err(Ended::NotMade("refused".to_owned()));
        }
        self.seen.borrow_mut().push(format!("{name} is made"));
        Ok(Stand {
            name: name.to_owned(),
            goes,
            stop: watch::channel(false).0,
            seen: Rc::clone(&self.seen),
        })
    }
}

impl Queue for Stand {
    fn stopper(&self) -> impl Fn() + use<> {
        let stop = self.stop.clone();
        move || {
            stop.send_replace(true);
        }
    }

    async fn serve(self) -> Result<(), Ended> {
        let says = |what: &str| self.seen.borrow_mut().push(format!("{} {what}", self.name));
        if let Goes::Fails(why, after) = self.goes {
            sleep(after).await;
            says("fails");
            return Err(Ended::Stopped(why.to_owned()));
        }
        let mut stopped = self.stop.subscribe();
        let _ = stopped.wait_for(|stopped| *stopped).await;
        says("is stopped");
        sleep(ENDING).await;
        says("has ended");
        match self.goes {
            Goes::FailsStopped(why) => Err(Ended::Stopped(why.to_owned())),
            Goes::Serves | Goes::Unmade | Goes::Fails(_, _) => Ok(()),
        }
    }
}

/// Returns what a worker of the queues `desk` and `shop` is told.
fn told() -> Told {
    Told {
        address: "t.example:7233".to_owned(),
        temporal_namespace: "prod".to_owned(),
        tls: None,
        queues: BTreeSet::from(["desk", "shop"].map(str::to_owned)),
    }
}

/// Returns how the serving through `stood` ends, stopped after `stop` where it is some, and how long it took.
fn ended(stood: &Stood, stop: Option<Duration>) -> (Result<(), Ended>, Duration) {
    ran(async {
        let from = Instant::now();
        let stopping = async {
            match stop {
                Some(after) => sleep(after).await,
                None => pending().await,
            }
        };
        let told = told();
        let serving = served(stood, &told, stopping);
        let ended = timeout(Duration::from_hours(1), serving).await.unwrap();
        (ended, from.elapsed())
    })
}

/// A worker serves each queue until its stop, and shuts each down then.
///
/// Scenario: a worker of the queues `desk` and `shop` reaches Temporal at its first try, and is stopped 5 seconds later; what each queue holds takes a second to end.
///
/// Expected behavior:
/// - one worker of Temporal's is made for each queue;
/// - each is stopped at the stop, and the worker ends once both have ended, a second later, with no error.
#[test]
fn a_worker_serves_each_queue_until_its_stop_shuts_every_one_down() {
    let stood = Stood::whose(|_| Goes::Serves);

    let (ended, took) = ended(&stood, Some(Duration::from_secs(5)));

    assert_eq!(ended, Ok(()));
    assert_eq!(took.as_secs(), 6);
    let mut seen = stood.seen.take();
    seen[2..4].sort();
    seen[4..].sort();
    assert_eq!(
        seen,
        [
            "desk is made",
            "shop is made",
            "desk is stopped",
            "shop is stopped",
            "desk has ended",
            "shop has ended",
        ]
    );
}

/// A worker that cannot reach Temporal tries again until it does, and then serves.
///
/// Scenario: Temporal is not reached twice, and then is; the worker is stopped 10 seconds after its start.
///
/// Expected behavior:
/// - three tries are made, and then one worker of Temporal's for each queue, which serves until the stop.
#[test]
fn a_worker_tries_again_until_it_connects_and_then_serves() {
    let stood = Stood {
        fails: Some(2),
        ..Stood::whose(|_| Goes::Serves)
    };

    let (ended, took) = ended(&stood, Some(Duration::from_secs(10)));

    assert_eq!((ended, took.as_secs()), (Ok(()), 11));
    assert_eq!(stood.tries.get(), 3);
    assert_eq!(stood.seen.borrow().len(), 6);
}

/// A stop ends a worker that has not reached Temporal, at once, with no worker of Temporal's made.
///
/// Scenario: the worker is stopped 5 seconds after its start, in a try that has no answer, and in the wait after its third try, which ends 7 seconds after its start.
///
/// Expected behavior:
/// - each time it ends at the stop, with no error, and no worker of Temporal's is made.
#[test]
fn a_stop_ends_a_worker_that_has_not_connected() {
    for (fails, tries) in [(None, 1), (Some(usize::MAX), 3)] {
        let stood = Stood {
            fails,
            ..Stood::whose(|_| Goes::Serves)
        };

        let (ended, took) = ended(&stood, Some(Duration::from_secs(5)));

        assert_eq!((ended, took.as_secs()), (Ok(()), 5));
        assert_eq!(stood.tries.get(), tries);
        assert!(stood.seen.borrow().is_empty());
    }
}

/// An error of Temporal's worker ends the serving, and is not tried again (worker §5).
///
/// Scenario: Temporal's worker of `desk` ends with an error 5 seconds after its start, and the worker's stop never comes; then the worker of `shop` ends with an error of its own as it is stopped for it.
///
/// Expected behavior:
/// - the worker of `shop` is stopped, and waited for;
/// - the worker ends with the error of `desk`, the first, and Temporal is not tried again.
#[test]
fn an_error_of_temporal_s_worker_ends_the_serving_and_is_not_tried_again() {
    let first = Ended::Stopped("no such namespace".to_owned());
    for goes in [
        (|name: &str| match name {
            "desk" => Goes::Fails("no such namespace", Duration::from_secs(5)),
            _ => Goes::Serves,
        }) as fn(&str) -> Goes,
        |name: &str| match name {
            "desk" => Goes::Fails("no such namespace", Duration::from_secs(5)),
            _ => Goes::FailsStopped("another"),
        },
    ] {
        let stood = Stood::whose(goes);

        let (ended, took) = ended(&stood, None);

        assert_eq!((ended, took.as_secs()), (Err(first.clone()), 6));
        assert_eq!(stood.tries.get(), 1);
        let seen = stood.seen.take();
        assert_eq!(
            seen[2..],
            ["desk fails", "shop is stopped", "shop has ended"]
        );
    }
    assert_eq!(
        first.to_string(),
        "Temporal's library ended its worker: no such namespace"
    );
}

/// An error that a queue ends with as it is stopped is given, though the stop was the worker's own.
///
/// Scenario: a worker is stopped after 5 seconds, and Temporal's worker of `shop` ends with an error then.
///
/// Expected behavior:
/// - the worker ends with that error, once both queues have ended.
#[test]
fn an_error_met_as_the_worker_stops_is_given() {
    let stood = Stood::whose(|name| match name {
        "shop" => Goes::FailsStopped("lost"),
        _ => Goes::Serves,
    });

    let (ended, took) = ended(&stood, Some(Duration::from_secs(5)));

    assert_eq!(ended, Err(Ended::Stopped("lost".to_owned())));
    assert_eq!(took.as_secs(), 6);
}

/// Where Temporal's library makes no worker of a queue, the serving ends, and no queue is served.
///
/// Scenario: Temporal's library makes a worker of `desk`, and none of `shop`.
///
/// Expected behavior:
/// - the worker ends at once, with why none was made.
#[test]
fn a_worker_of_a_queue_that_is_not_made_ends_the_serving() {
    let stood = Stood::whose(|name| match name {
        "shop" => Goes::Unmade,
        _ => Goes::Serves,
    });

    let (ended, took) = ended(&stood, None);

    let why = ended.unwrap_err();
    assert_eq!(why.to_string(), "Temporal's worker was not made: refused");
    assert_eq!(took, Duration::ZERO);
    assert_eq!(*stood.seen.borrow(), ["desk is made"]);
}
