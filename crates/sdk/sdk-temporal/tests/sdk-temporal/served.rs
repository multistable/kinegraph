// SPDX-License-Identifier: Apache-2.0
//! A worker that serves its queue of Temporal's development server, which the Temporal runner's tests start (`dev/`), each file of theirs taken by its path. A job is asked for with no run's program, as an activity of its own, which Temporal hands over as it hands a run's.
//!
//! One test's server runs at a time: each takes [`ONE`] before its server starts, and before its limit is counted.

use std::collections::{BTreeSet, HashMap};
use std::future::pending;
use std::sync::Arc;
use std::time::Duration;

use futures_util::future::join;
use kinegraph_sdk_temporal::{Attempted, Ended, Named, Told, Work, serve};
use runs::{Instant, Job, MaxJobs, Settle};
use serde_json::{Value, json};
use temporalio_client::errors::ActivityResultError;
use temporalio_client::{
    ActivityDescribeOptions, ActivityExecutionInfoLike as _, ActivityExecutionStatus,
    ActivityHandle, ActivityStartOptions, Client, RetryPolicy,
};
use temporalio_common::ActivityDefinition;
use temporalio_common::data_converters::RawValue;
use temporalio_common::error::IncomingError;
use temporalio_common::protos::temporal::api::common::v1::Payload;
use tokio::sync::{Mutex, Notify};

use crate::dev_server::DevServer;
use crate::limits::{begins, within};

/// Held by the test whose server runs.
static ONE: Mutex<()> = Mutex::const_new(());

/// The longest that a test here takes, its server's start counted.
const LIMIT: Duration = Duration::from_secs(60);

/// How long Temporal gives each attempt here.
const TIME: Duration = Duration::from_secs(30);

/// A kind of the shop's, whose work goes by its name: `shop.order@1` gives the job's deadline, `shop.busy@1` fails, and `shop.wait@1` never ends.
struct Kind {
    /// The kind and version.
    name: &'static str,
    /// Told once its work has begun.
    begun: Arc<Notify>,
}

/// The body that settles an attempt of a kind here.
struct Body(Settle);

impl AsRef<Settle> for Body {
    fn as_ref(&self) -> &Settle {
        &self.0
    }
}

impl Work for Kind {
    type Body = Body;

    fn kind(&self) -> &str {
        self.name
    }

    fn attempt<'a>(&'a self, job: &'a Job) -> Attempted<'a, Body> {
        Box::pin(async move {
            self.begun.notify_one();
            let settlement = match self.name {
                "shop.order@1" => json!({"result": {"deadline": job.deadline}}),
                "shop.busy@1" => json!({"failure": {
                    "type": "shop.busy",
                    "message": "The desk is busy.",
                    "details": {"opensAt": "9"},
                    "retryable": false,
                }}),
                _ => pending().await,
            };
            Ok(Body(Settle {
                key: job.key.clone(),
                attempt: job.attempt,
                settlement: serde_json::from_value(settlement).unwrap(),
            }))
        })
    }
}

/// An activity of the type given, as a job of a kind is asked for.
struct Asked(&'static str);

impl ActivityDefinition for Asked {
    type Input = RawValue;
    type Output = RawValue;

    fn name(&self) -> &str {
        self.0
    }
}

/// Asks Temporal for one attempt at a job of `kind` on the queue `shop`, and returns its handle.
async fn asked(client: &Client, kind: &'static str) -> ActivityHandle<Client, Asked> {
    begins("the asking for a job");
    let (name, version) = kind.split_once('@').unwrap();
    let job = json!({
        "key": "k1",
        "attempt": 1,
        "kind": name,
        "version": version,
        "run": "r1",
        "node": "n1",
        "tag": "t1",
        "space": "shop",
        "given": {"config": {}},
        "secrets": [],
        "trace": format!("00-{}-{}-01", "1".repeat(32), "2".repeat(16)),
    });
    let argument = RawValue::new(vec![Payload {
        metadata: HashMap::from([("encoding".to_owned(), b"json/plain".to_vec())]),
        data: job.to_string().into_bytes(),
        ..Payload::default()
    }]);
    let options = ActivityStartOptions::with_start_to_close_timeout("shop", kind, TIME)
        .retry_policy(RetryPolicy::builder().maximum_attempts(1).build())
        .build();
    (client.start_activity(Asked(kind), argument, options).await).unwrap()
}

/// Returns how a worker of the kinds `carried` ends that serves the queue `shop` of `server`, in the Temporal namespace `namespace`, until `stop` ends: it holds three attempts at once, and beats every 10 seconds.
async fn served(
    server: &DevServer,
    namespace: &str,
    carried: Vec<Kind>,
    stop: impl Future<Output = ()>,
) -> Result<(), Ended> {
    let named = Named {
        address: Some(server.address()),
        temporal_namespace: Some(namespace.to_owned()),
        ..Named::default()
    };
    let namespaces = BTreeSet::from(["shop".to_owned()]);
    let told = Told::read(&named, &namespaces, &HashMap::new(), &|| None).unwrap();
    let jobs = MaxJobs::new(3).unwrap();
    serve(&told, carried, jobs, Duration::from_secs(10), stop).await
}

/// Returns how a worker of the kinds `carried` ends that is stopped once `asking` has ended, with what `asking` gives.
async fn beside<T>(
    server: &DevServer,
    carried: Vec<Kind>,
    asking: impl Future<Output = T>,
) -> (Result<(), Ended>, T) {
    let stop = Notify::new();
    let asked = async {
        let given = asking.await;
        begins("the stop of the worker");
        stop.notify_one();
        given
    };
    join(served(server, "default", carried, stop.notified()), asked).await
}

/// Returns the kinds of the names given, each telling `begun` that its work has begun.
fn kinds(names: &[&'static str], begun: &Arc<Notify>) -> Vec<Kind> {
    (names.iter())
        .map(|name| Kind {
            name,
            begun: Arc::clone(begun),
        })
        .collect()
}

/// Returns the application failure's type, message and data of details that an activity ended with.
fn failed(ended: Result<RawValue, ActivityResultError>) -> (String, String, Vec<Value>) {
    let Err(ActivityResultError::ActivityFailed(IncomingError::Application(failure))) = ended
    else {
        panic!("it ends as an application failure: {:?}", ended.err());
    };
    let details = (failure.raw_details().unwrap_or_default().iter())
        .map(|detail| serde_json::from_slice(&detail.data).unwrap())
        .collect();
    (
        failure.type_name().unwrap_or_default().to_owned(),
        failure.to_string(),
        details,
    )
}

/// Temporal's library hands the worker each job of a kind that it carries, and what the work gives crosses.
///
/// Scenario: a worker that carries `shop.order@1` and `shop.busy@1` serves the queue `shop` of a development server, where a job of each is asked for, and one of `shop.other@1`, which it does not carry, each with 30 seconds to end; then the worker is stopped.
///
/// Expected behavior:
/// - the job of `shop.order@1` gives its result, which holds the deadline that the job was handed: 30 seconds after the instant at which Temporal says that it started the attempt;
/// - the job of `shop.busy@1` ends with the failure's type, message and details;
/// - the job of `shop.other@1` ends with `NotFoundError`, which Temporal's library gives of a type that the worker does not name;
/// - the worker ends with no error.
#[tokio::test]
async fn a_job_that_temporal_hands_over_is_done_and_its_end_crosses() {
    let _one = ONE.lock().await;
    let case = async {
        let (server, client) = DevServer::answering().await;
        let carried = kinds(&["shop.order@1", "shop.busy@1"], &Arc::default());
        let asking = async {
            let order = asked(&client, "shop.order@1").await;
            let busy = asked(&client, "shop.busy@1").await;
            let other = asked(&client, "shop.other@1").await;
            begins("the end of the jobs");
            let given = order.result().await.unwrap();
            let told = order.describe(ActivityDescribeOptions::default()).await;
            let started = told.unwrap().last_started_time().unwrap();
            (given, started, busy.result().await, other.result().await)
        };

        let (ended, (given, started, busy, other)) =
            Box::pin(beside(&server, carried, asking)).await;

        assert_eq!(ended, Ok(()));
        let given: Value = serde_json::from_slice(&given.payloads[0].data).unwrap();
        let deadline = Instant::of(started + TIME).to_string();
        assert_eq!(given, json!({ "deadline": deadline }));
        assert_eq!(
            failed(busy),
            (
                "shop.busy".to_owned(),
                "The desk is busy.".to_owned(),
                vec![json!({"opensAt": "9"})]
            )
        );
        assert_eq!(failed(other).0, "NotFoundError");
    };
    Box::pin(within(LIMIT, "the test", case)).await;
}

/// A stopped worker drops the work in hand, and Temporal is told nothing of its attempt.
///
/// Scenario: a worker that carries `shop.wait@1`, whose work never ends, is stopped once the work of a job has begun.
///
/// Expected behavior:
/// - the worker ends with no error, though the work would never have;
/// - Temporal holds the attempt as running, its first, with no failure: it ends as one that nobody settles ends.
#[tokio::test]
async fn a_stopped_worker_gives_nothing_back_for_the_work_in_hand() {
    let _one = ONE.lock().await;
    let case = async {
        let (server, client) = DevServer::answering().await;
        let begun = Arc::new(Notify::new());
        let carried = kinds(&["shop.wait@1"], &begun);
        let asking = async {
            let waiting = asked(&client, "shop.wait@1").await;
            begins("the start of the work");
            begun.notified().await;
            waiting
        };

        let (ended, waiting) = Box::pin(beside(&server, carried, asking)).await;

        assert_eq!(ended, Ok(()));
        let options = ActivityDescribeOptions::builder()
            .include_last_failure(true)
            .build();
        let told = waiting.describe(options).await.unwrap();
        assert_eq!(told.status(), ActivityExecutionStatus::Running);
        assert_eq!((told.attempt(), told.has_last_failure()), (1, false));
    };
    Box::pin(within(LIMIT, "the test", case)).await;
}

/// A Temporal namespace that Temporal does not hold ends the worker, once Temporal is reached.
///
/// Scenario: a worker is told the Temporal namespace `unheld` of a development server that holds `default` alone, and is never stopped.
///
/// Expected behavior:
/// - it ends with the error with which Temporal's library ended its worker.
#[tokio::test]
async fn a_temporal_namespace_that_is_not_held_ends_the_worker() {
    let _one = ONE.lock().await;
    let case = async {
        let (server, _client) = DevServer::answering().await;
        begins("the end of the worker");
        let carried = kinds(&["shop.order@1"], &Arc::default());

        let ended = served(&server, "unheld", carried, pending()).await;

        assert!(matches!(ended, Err(Ended::Stopped(_))), "{ended:?}");
    };
    Box::pin(within(LIMIT, "the test", case)).await;
}
