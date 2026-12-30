// SPDX-License-Identifier: Apache-2.0
//! What a worker for the Temporal runner reads of what it is told, how its start is refused, and what crosses of its attempts; the twins of the Python package's `tests/sdk/worker/test_worker_runner.py` and of `tests/sdk/temporal/` that hold how the library takes its part for Temporal. What that part does by itself is in the tests of `kinegraph-sdk-temporal`, and how a worker does a job that Temporal hands it in the host's tests, `crates/hosts/kinegraph/tests/kinegraph/serving/`.
//!
//! The twin of Python's `test_a_worker_told_temporal_serves_the_temporal_runner` bears its name in the host's `by_one_worker.rs`, where Temporal's development server hands over the jobs, since no test here stands in for Temporal's library. `a_worker_for_the_local_runner_reads_nothing_of_temporal_s` is the twin of Python's `test_a_worker_for_the_local_runner_reads_and_loads_nothing_of_temporal_s`, since a Rust program loads no library as it runs. Python's `test_a_worker_told_temporal_and_no_address_is_refused_by_its_variable` has no twin, since the code of a Rust worker can name the address, and `a_worker_told_no_address_is_not_started` is the twin of the test of the worker whose code can. Python's `test_a_failure_whose_key_a_withheld_secret_changed_crosses_as_one_not_read` has none, since a body here is a type, whose own keys no withholding changes. Of a failure that crosses, Python's tests hold also that its text in Temporal's log names the attempt alone. `kinegraph-sdk-temporal` writes no line of one; Temporal's library in Rust gives its message and its type to the span of the call that hands it to Temporal, so a program whose subscriber of `tracing` writes spans has both in what is written during that call, at `warn` where the call fails and at `debug` where it does not, and no test holds that.

use std::net::TcpListener;
use std::path::Path;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use graphs::{KindAndVersion, NAMESPACE_OF_KINDS};
use runs::Settle;
use schemars::JsonSchema;
use sdk_temporal::Work as _;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::time::timeout;

use super::given::{Folder, ran, told};
use super::{Slip, job, order, refused_start};
use crate::worker::on_temporal::handed;
use crate::worker::{Carried, Kinds};
use crate::{
    Effect, Failed, Job, NotStarted, Retryable, StatedFailure, Temporal, Unstarted, Worker, effect,
};

/// The variable that names the runner.
const RUNNER: &str = "KINEGRAPH_RUNNER_KIND";

/// The variable that names Temporal's address.
const ADDRESS: &str = "KINEGRAPH_RUNNER_TEMPORAL_ADDRESS";

/// What Temporal's address is, as a refusal says it.
const HOST_AND_PORT: &str = "a host and a port, as `127.0.0.1:7233`";

/// The variable that names the server.
const SERVER: &str = "KINEGRAPH_SERVER";

/// How long a test waits for the worker to reach the address that it is told.
const PATIENCE: Duration = Duration::from_secs(30);

/// The desk's key, which each test of a secret gives.
const INVENTED: &str = "an-invented-key";

/// Returns the refusal of the start of a worker of `shop.order@1` whose code names `temporal`, told the variables given.
fn refused(temporal: Temporal, variables: &[(&str, &str)]) -> NotStarted {
    let worker = Worker::default().carry(order()).temporal(temporal);
    refused_start(&worker, &told(variables))
}

/// A worker for the local runner reads nothing of Temporal's, of its variables or of its code.
///
/// Scenario: a worker serves with `KINEGRAPH_RUNNER_KIND` not set, and as `local`, where each of Temporal's five variables holds what its row does not take, its code names an address of Temporal's that is none and a queue of no namespace's, and `KINEGRAPH_SERVER` holds what is no address.
///
/// Expected behavior:
/// - the start is refused for `KINEGRAPH_SERVER`, and for nothing of Temporal's.
#[test]
fn a_worker_for_the_local_runner_reads_nothing_of_temporal_s() {
    let rows = [
        (ADDRESS, "no port"),
        ("KINEGRAPH_RUNNER_TEMPORAL_NAMESPACE", ""),
        ("KINEGRAPH_RUNNER_TEMPORAL_TLS", "yes"),
        ("KINEGRAPH_RUNNER_TEMPORAL_CA", ""),
        ("KINEGRAPH_RUNNER_TEMPORAL_API_KEY_FILE", ""),
        (SERVER, "not an address"),
    ];
    for runner in [None, Some((RUNNER, "local"))] {
        let variables = (rows.into_iter().chain(runner)).collect::<Vec<_>>();
        let temporal = Temporal::default().address("no port").queue("Shop", "");

        let refused = refused(temporal, &variables);

        assert_eq!(refused.reason, Unstarted::InvalidVariable, "{runner:?}");
        assert_eq!(refused.details["variable"], SERVER, "{runner:?}");
    }
}

/// A worker for the Temporal runner reads no server, no space and no credential (worker §5).
///
/// Scenario: a worker serves with `KINEGRAPH_RUNNER_KIND` as `temporal` and an address at which the test listens; its code names what is no server's address and what is no space's name, as `KINEGRAPH_SERVER` and `KINEGRAPH_SPACE` do, and both of the credential's variables are set and empty; its stop comes once the address is reached.
///
/// Expected behavior:
/// - the start is refused for none of them: the worker reaches the address, and ends at its stop with nothing to say.
#[test]
fn a_worker_for_temporal_reads_nothing_of_a_server() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let (reached, told_reached) = tokio::sync::oneshot::channel();
    thread::spawn(move || {
        let _ = reached.send(listener.accept().is_ok());
    });
    let variables = told(&[
        (RUNNER, "temporal"),
        (ADDRESS, &address),
        (SERVER, "not an address"),
        ("KINEGRAPH_SPACE", "Not A Space"),
        ("KINEGRAPH_CREDENTIAL", ""),
        ("KINEGRAPH_CREDENTIAL_FILE", ""),
    ]);
    let worker = Worker::default()
        .carry(order())
        .server("not an address")
        .space("Not A Space");

    let ended = ran(worker.serve(&variables, async {
        let reached = timeout(PATIENCE, told_reached).await;
        assert_eq!(reached, Ok(Ok(true)));
    }));

    assert!(ended.is_ok(), "{ended:?}");
}

/// A worker for the Temporal runner told no address does not start.
///
/// Scenario: a worker that carries `shop.order@1` serves with `KINEGRAPH_RUNNER_KIND` as `temporal` and no address, by the code or by the variable.
///
/// Expected behavior:
/// - it is refused as `invalid_argument` of `address`, and the message says both ways of giving one.
#[test]
fn a_worker_told_no_address_is_not_started() {
    let refused = refused(Temporal::default(), &[(RUNNER, "temporal")]);

    assert_eq!(refused.reason, Unstarted::InvalidArgument);
    let details = [("argument", "address"), ("expected", HOST_AND_PORT)];
    let details = details.map(|(name, value)| (name.to_owned(), value.to_owned()));
    assert_eq!(refused.details, details.into_iter().collect());
    let said = refused.to_string();
    assert!(
        said.contains("`address`") && said.contains(ADDRESS),
        "{said}"
    );
}

/// Each thing that the code names of Temporal reaches the worker for the Temporal runner, and each refusal of a start is given by its reason.
///
/// Scenario: a worker serves with `KINEGRAPH_RUNNER_KIND` as `temporal`, whose code names one thing of Temporal that is not taken, beside an address that is, but where the address is the thing: the address, the Temporal namespace, each file with TLS off by the code, a queue of a key that is no namespace, and a queue that writes `{space}` where the worker's space is no space's name; then one whose queue writes `{space}` and that is told no space, and one told a variable that its row does not take.
///
/// Expected behavior:
/// - each of the first is refused as `invalid_argument` of what was named, with what it takes;
/// - the one told no space, as `no_space`, with no details;
/// - the last, as `invalid_variable` of its variable, with what it takes.
#[test]
fn each_thing_that_the_code_names_of_temporal_is_judged_and_refused_by_its_reason() {
    let runner = [(RUNNER, "temporal")];
    let here = || Temporal::default().address("127.0.0.1:7233");
    let file = Path::new("/there/is/no/file");
    let off = "no file where TLS is `false`";
    let rows = [
        (
            Temporal::default().address("no port"),
            "address",
            HOST_AND_PORT,
        ),
        (
            here().temporal_namespace(""),
            "temporal_namespace",
            "a text of one character or more",
        ),
        (here().tls(false).ca(file), "ca", off),
        (here().tls(false).api_key_file(file), "api_key_file", off),
        (here().queue("Shop", "shop"), "queues", NAMESPACE_OF_KINDS),
    ];
    for (temporal, argument, expected) in rows {
        let refused = refused(temporal, &runner);

        assert_eq!(refused.reason, Unstarted::InvalidArgument, "{argument}");
        assert_eq!(refused.details["argument"], argument);
        assert_eq!(refused.details["expected"], expected, "{argument}");
    }

    let spaced = || here().queue("shop", "shop-{space}");
    let worker = Worker::default().carry(order()).space("Not A Space");
    let bad = refused_start(&worker.temporal(spaced()), &told(&runner));
    assert_eq!(
        (bad.reason, bad.details["argument"].as_str()),
        (Unstarted::InvalidArgument, "space")
    );

    let none = refused(spaced(), &runner);
    assert_eq!((none.reason, none.details.len()), (Unstarted::NoSpace, 0));

    let tls = "KINEGRAPH_RUNNER_TEMPORAL_TLS";
    let variable = refused(here(), &[(RUNNER, "temporal"), (tls, "yes")]);
    assert_eq!(variable.reason, Unstarted::InvalidVariable);
    let details = [("variable", tls), ("expected", "`true` or `false`")]
        .map(|(name, value)| (name.to_owned(), value.to_owned()));
    assert_eq!(variable.details, details.into_iter().collect());
}

/// What a call to the desk takes: an order, and the desk's key, which takes a secret.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Keyed {
    /// The order.
    order_id: String,
    /// The desk's key.
    #[schemars(transform = crate::takes::secret)]
    key: String,
}

/// The payment desk is busy.
const BUSY: StatedFailure = StatedFailure::new("shop.busy", "The payment desk is busy.");

/// Gives the desk's key back.
async fn echoes(_job: Job, config: Keyed) -> Result<Slip, Failed> {
    Ok(Slip {
        slip_id: config.key,
    })
}

/// Fails as busy, saying the desk's key.
async fn refuses(_job: Job, config: Keyed) -> Result<Slip, Failed> {
    let message = format!("the desk {} is busy", config.key);
    Err(BUSY.failed(message, Retryable::Yes))
}

/// Returns a kind that takes the desk's key.
fn keyed<F, W>(kind: &str, handler: F) -> Effect<Keyed, Slip>
where
    F: Fn(Job, Keyed) -> W + Send + Sync + 'static,
    W: Future<Output = Result<Slip, Failed>> + Send + 'static,
{
    let given = Keyed {
        order_id: "o1".to_owned(),
        key: INVENTED.to_owned(),
    };
    let slip = Slip {
        slip_id: "o1".to_owned(),
    };
    effect(kind, "Call the desk with its key.", handler).example(given, slip)
}

/// Returns the body that crosses of an attempt at a job whose configuration's key is the desk's secret, read at `at`, or the job refused as not in form.
fn crossed(
    name: &str,
    kind: impl Carried + 'static,
    at: &str,
) -> Result<Value, sdk_temporal::NotInForm> {
    let folder = Folder::new();
    folder.holds("desk", INVENTED.as_bytes());
    let variables = told(&[("KINEGRAPH_SECRETS", folder.path().to_str().unwrap())]);
    let kinds: Kinds = vec![(KindAndVersion(name.to_owned()), Arc::new(kind))];
    let served = handed(kinds, &variables, Ok(folder.path()))
        .unwrap()
        .remove(0);
    let config = json!({"order_id": "o1", "key": null});
    let job = job("k1", name, None, Some(config), &[("desk", at)]);
    let job = serde_json::from_value::<runs::Job>(job).unwrap();

    assert_eq!(served.kind(), name);
    ran(served.attempt(&job)).map(|body| {
        let body: &Settle = body.as_ref();
        serde_json::to_value(body).unwrap()
    })
}

/// A secret's value that an attempt was given crosses in its result withheld (worker §2).
///
/// Scenario: the desk's key is read from the folder of secrets into a job of a kind that gives it back as its result; and into one whose read names a position that holds text.
///
/// Expected behavior:
/// - the result holds `[withheld]` where the key stood;
/// - the job whose read is not in form gives no body.
#[test]
fn a_secret_s_value_is_withheld_from_the_result_that_crosses() {
    let body = crossed("shop.echo@1", keyed("shop.echo@1", echoes), "/key").unwrap();
    let unformed = crossed("shop.echo@1", keyed("shop.echo@1", echoes), "/order_id");

    assert_eq!(body["result"], json!({"slip_id": "[withheld]"}));
    assert_eq!(unformed, Err(sdk_temporal::NotInForm));
}

/// A secret's value that an attempt was given crosses in its failure withheld (worker §2).
///
/// Scenario: the desk's key is read from the folder of secrets into a job of a kind that says it in the message of its failure.
///
/// Expected behavior:
/// - the failure's message holds `[withheld]` where the key stood, and the body holds the key nowhere.
#[test]
fn a_secret_s_value_is_withheld_from_the_failure_that_crosses() {
    let kind = keyed("shop.refuse@1", refuses).failure(&BUSY);

    let body = crossed("shop.refuse@1", kind, "/key").unwrap();

    assert_eq!(body["failure"]["message"], "the desk [withheld] is busy");
    assert!(!body.to_string().contains(INVENTED));
}
