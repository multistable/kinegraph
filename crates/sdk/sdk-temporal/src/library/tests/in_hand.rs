// SPDX-License-Identifier: Apache-2.0
//! How a worker with work in hand ends, over Temporal's own library, whose calls are answered here in place of a server's, on a clock that moves to the end of each wait at once.

use std::cell::Cell;
use std::future::pending;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use futures_util::future::join;
use log::Level;
use reach::temporal::Met;
use runs::{Job, MaxJobs};
use temporalio_client::callback_based::{
    CallbackBasedGrpcService, GrpcRequest, GrpcSuccessResponse,
};
use temporalio_client::tonic::Status;
use temporalio_client::tonic::codegen::http::HeaderMap;
use temporalio_client::{Client, ClientOptions, Connection, ConnectionOptions, GrpcCompression};
use temporalio_common::data_converters::{
    PayloadConverter, ProstSerializable, RawValue, TemporalSerializable,
};
use temporalio_common::protos::temporal::api::common::v1::{
    ActivityType, Payloads, WorkflowExecution,
};
use temporalio_common::protos::temporal::api::namespace::v1::NamespaceInfo;
use temporalio_common::protos::temporal::api::namespace::v1::namespace_info::Capabilities;
use temporalio_common::protos::temporal::api::workflowservice::v1::{
    DescribeNamespaceResponse, PollActivityTaskQueueResponse,
};
use temporalio_sdk::Runtime;
use temporalio_sdk::runtime::RuntimeOptions;
use tokio::sync::Notify;
use tokio::time::{Instant, sleep, timeout};

use super::super::{Activities, Library, Taking, target};
use super::{Never, told};
use crate::activity::Stop;
use crate::connect::{Handed, Reaches};
use crate::given::{argument, ends, job, ran, said};
use crate::serving::{Ended, Temporal, served};
use crate::{Attempted, Work};

/// A kind whose work never ends. It says when its work begins, and when it is dropped.
#[derive(Clone, Default)]
struct Waits {
    /// Told as its work begins.
    begun: Arc<Notify>,
    /// Told as its work is dropped.
    over: Arc<Notify>,
}

/// Says that a work is over once it is dropped.
struct Over(Arc<Notify>);

impl Drop for Over {
    fn drop(&mut self) {
        self.0.notify_one();
    }
}

impl Work for Waits {
    type Body = Never;

    fn kind(&self) -> &'static str {
        "shop.wait@1"
    }

    fn attempt<'a>(&'a self, _: &'a Job) -> Attempted<'a, Never> {
        Box::pin(async {
            let _over = Over(Arc::clone(&self.over));
            self.begun.notify_one();
            pending().await
        })
    }
}

/// How Temporal answers here once it has handed out its one job.
#[derive(Clone, Copy, Debug)]
enum Answers {
    /// Each poll waits a minute, and gives no job.
    NoJob,
    /// Each poll is refused, as where the API key is revoked, and so is each heartbeat.
    Refused,
    /// Each call is answered that Temporal is unavailable, by a Temporal namespace that said before that its server ends a stopped worker's polls itself.
    Away,
}

/// What stands in for a server of Temporal's.
struct Server {
    /// How it answers once its job is handed out.
    answers: Answers,
    /// How long it gives the job's one attempt.
    time: Duration,
    /// Holds once its job is handed out.
    handed_out: AtomicBool,
    /// Holds once it is told how an attempt ended.
    settled: AtomicBool,
}

impl Server {
    /// Returns the reply to one call, in the bytes of its message.
    async fn answered(&self, call: &str) -> Result<Vec<u8>, Status> {
        if call.starts_with("RespondActivityTask") {
            self.settled.store(true, Ordering::SeqCst);
        }
        if !self.handed_out.load(Ordering::SeqCst) {
            return Ok(match call {
                "DescribeNamespace" => self.described(),
                "PollActivityTaskQueue" => {
                    self.handed_out.store(true, Ordering::SeqCst);
                    self.task()
                }
                _ => Vec::new(),
            });
        }
        match (self.answers, call) {
            (Answers::Away, _) => Err(Status::unavailable("The server is away.")),
            (Answers::Refused, "PollActivityTaskQueue" | "RecordActivityTaskHeartbeat") => {
                Err(Status::permission_denied("Request unauthorized."))
            }
            (Answers::NoJob, "PollActivityTaskQueue") => {
                sleep(Duration::from_mins(1)).await;
                Ok(Vec::new())
            }
            (Answers::NoJob | Answers::Refused, _) => Ok(Vec::new()),
        }
    }

    /// Returns the reply that describes its Temporal namespace.
    fn described(&self) -> Vec<u8> {
        let capabilities = Capabilities {
            worker_poll_complete_on_shutdown: matches!(self.answers, Answers::Away),
            ..Capabilities::default()
        };
        written(&ProstSerializable(DescribeNamespaceResponse {
            namespace_info: Some(NamespaceInfo {
                capabilities: Some(capabilities),
                ..NamespaceInfo::default()
            }),
            ..DescribeNamespaceResponse::default()
        }))
    }

    /// Returns its one job, as a poll is answered with it.
    fn task(&self) -> Vec<u8> {
        let started = Some((ends() - self.time).into());
        let task = PollActivityTaskQueueResponse {
            task_token: b"token".to_vec(),
            activity_type: Some(ActivityType {
                name: "shop.wait@1".to_owned(),
            }),
            activity_id: "a1".to_owned(),
            workflow_execution: Some(WorkflowExecution {
                workflow_id: "shop/r1".to_owned(),
                run_id: "e1".to_owned(),
            }),
            input: Some(Payloads {
                payloads: argument(&job("k1")).payloads,
            }),
            scheduled_time: started,
            current_attempt_scheduled_time: started,
            started_time: started,
            // Of none, a server writes a time of no length.
            schedule_to_close_timeout: Duration::ZERO.try_into().ok(),
            start_to_close_timeout: self.time.try_into().ok(),
            heartbeat_timeout: Duration::from_secs(90).try_into().ok(),
            attempt: 1,
            ..PollActivityTaskQueueResponse::default()
        };
        written(&ProstSerializable(task))
    }
}

/// Returns the bytes of a message, as Temporal's library writes one.
fn written(message: &(impl TemporalSerializable + 'static)) -> Vec<u8> {
    let mut raw = RawValue::from_value(message, &PayloadConverter::default());
    raw.payloads.remove(0).data
}

/// The worker's part of Temporal's library, but that its client calls `server` in place of an address.
struct Stood {
    /// The worker's part.
    library: Library<Waits>,
    /// What answers.
    server: Arc<Server>,
}

impl Reaches for Stood {
    type Client = Client;

    async fn tried(&self, _: Option<Handed>) -> Result<Client, Met> {
        let server = Arc::clone(&self.server);
        let answers = CallbackBasedGrpcService {
            callback: Arc::new(move |asked: GrpcRequest| {
                let server = Arc::clone(&server);
                Box::pin(async move {
                    Ok(GrpcSuccessResponse {
                        headers: HeaderMap::default(),
                        proto: server.answered(&asked.rpc).await?,
                    })
                })
            }),
        };
        let mut options = ConnectionOptions::new(self.library.target.clone())
            .service_override(answers)
            .grpc_compression(GrpcCompression::None)
            .build();
        options.dns_load_balancing = None;
        let connection = Connection::connect(options).await.unwrap();
        Ok(Client::new(connection, ClientOptions::new("prod").build()).unwrap())
    }
}

impl Temporal for Stood {
    type Queue = Taking;

    fn queue(&self, client: &Client, name: &str) -> Result<Taking, Ended> {
        self.library.queue(client, name)
    }
}

/// How a worker with one job's work in hand went.
struct Went {
    /// How it ended.
    ended: Result<(), Ended>,
    /// How many seconds after the work began the work was dropped.
    dropped: u64,
    /// How many seconds after the work began the worker ended.
    took: u64,
    /// Whether Temporal was told how the attempt ended.
    settled: bool,
}

/// Returns how a worker goes whose work never ends, of a job whose attempt has `time`, where Temporal goes on to answer as `answers` says, and the worker is stopped `stop` after the work begins, where it is some.
fn went(answers: Answers, time: Duration, stop: Option<Duration>) -> Went {
    ran(async {
        let kind = Waits::default();
        let server = Arc::new(Server {
            answers,
            time,
            handed_out: AtomicBool::new(false),
            settled: AtomicBool::new(false),
        });
        let told = told("t.example:7233", None);
        let over = Stood {
            library: Library {
                address: told.address().to_owned(),
                target: target(&told).unwrap(),
                namespace: "prod".to_owned(),
                runtime: Runtime::from_current_tokio(RuntimeOptions::default()).unwrap(),
                // A free slot lets the worker poll while the work is in hand.
                max_jobs: MaxJobs::new(3).unwrap(),
                activities: Activities {
                    carried: vec![Arc::new(kind.clone())],
                    beat: Duration::from_secs(10),
                    stop: Stop::default(),
                },
            },
            server: Arc::clone(&server),
        };
        let began = Cell::new(Instant::now());
        let stopping = async {
            kind.begun.notified().await;
            began.set(Instant::now());
            match stop {
                Some(after) => sleep(after).await,
                None => pending().await,
            }
        };
        let serving = served(&over, &told, stopping);
        let dropping = async {
            kind.over.notified().await;
            began.get().elapsed().as_secs()
        };
        let ending = async { (serving.await, began.get().elapsed().as_secs()) };
        let both = timeout(Duration::from_hours(2), join(ending, dropping));
        let ((ended, took), dropped) = both.await.unwrap();
        Went {
            ended,
            dropped,
            took,
            settled: server.settled.load(Ordering::SeqCst),
        }
    })
}

/// A stop ends the work in hand and the worker, whatever Temporal's library delivers (worker §5).
///
/// Scenario: a worker whose work never ends is stopped 5 minutes after the work begins, with an hour to the attempt's deadline. Temporal refuses each poll and each heartbeat from the work's start, so that its library has ended its polls with an error and delivers nothing more; or Temporal gives no other job.
///
/// Expected behavior:
/// - the work is dropped at the stop, the worker ends then, and Temporal is told nothing of the attempt;
/// - it ends with the error of Temporal's worker in the first case, and with no error in the second.
#[test]
fn a_stop_ends_the_work_in_hand_whatever_temporal_s_library_delivers() {
    for (answers, fails) in [(Answers::Refused, true), (Answers::NoJob, false)] {
        let went = went(
            answers,
            Duration::from_hours(1),
            Some(Duration::from_mins(5)),
        );

        assert_eq!((went.dropped, went.took), (300, 300), "{answers:?}");
        assert!(!went.settled);
        assert_eq!(matches!(went.ended, Err(Ended::Stopped(_))), fails);
        assert_eq!(went.ended.is_ok(), !fails);
    }
}

/// A stopped worker ends within five seconds of its stop, though Temporal's library does not end its worker.
///
/// Scenario: a worker whose work never ends is stopped 5 minutes after the work begins, with an hour to the attempt's deadline. The Temporal namespace says that its server ends a stopped worker's polls itself, so that Temporal's library waits for the server to end them; and Temporal is away from the work's start, so that the library asks again with no limit.
///
/// Expected behavior:
/// - the work is dropped at the stop;
/// - the worker ends five seconds after the stop, and not sooner or later, with no error;
/// - it says once at warning that Temporal's worker did not end in that time;
/// - Temporal is told nothing of the attempt.
#[test]
fn a_stopped_worker_ends_within_five_seconds_though_temporal_is_away() {
    let before = said().len();

    let went = went(
        Answers::Away,
        Duration::from_hours(1),
        Some(Duration::from_mins(5)),
    );

    assert_eq!((went.dropped, went.took), (300, 305));
    assert_eq!(went.ended, Ok(()));
    let line =
        "Temporal's worker did not end within 5 s of the worker's stop: it is waited for no longer";
    let mut lines = said().split_off(before);
    lines.retain(|(_, said)| said.starts_with("Temporal's worker"));
    assert_eq!(lines, [(Level::Warn, line.to_owned())]);
    assert!(!went.settled);
}

/// The work in hand ends at its attempt's deadline, and an error of Temporal's worker ends the serving then.
///
/// Scenario: the work of an attempt that has 100 seconds never ends. Temporal refuses each poll and each heartbeat from the work's start, and the worker is not stopped; or Temporal gives no other job, and the worker is stopped 5 minutes after the work begins.
///
/// Expected behavior:
/// - each time the work is dropped 100 seconds after it began, and Temporal is told nothing of the attempt;
/// - in the first case the worker ends then, with the error of Temporal's worker;
/// - in the second it goes on until its stop, and ends with no error.
#[test]
fn an_error_of_temporal_s_worker_waits_for_work_in_hand_no_longer_than_its_deadline() {
    let time = Duration::from_secs(100);

    let refused = went(Answers::Refused, time, None);
    let stopped = went(Answers::NoJob, time, Some(Duration::from_mins(5)));

    assert_eq!((refused.dropped, refused.took), (100, 100));
    assert!(matches!(refused.ended, Err(Ended::Stopped(_))));
    assert_eq!((stopped.dropped, stopped.took), (100, 300));
    assert_eq!(stopped.ended, Ok(()));
    assert!(!refused.settled && !stopped.settled);
}
