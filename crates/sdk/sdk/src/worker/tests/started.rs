// SPDX-License-Identifier: Apache-2.0
//! What a worker refuses to start with, what it asks for, where it finds its jobs' secrets, and how it reads a job that is not in form; the twins of the Python package's `test_worker.py` that a worker serves.
//!
//! What a program gives where it is asked for its manifests, which a process of its own shows, is in `tests/sdk/worker.rs`; the lock file itself in `tests/sdk/lock_files.rs`. Python's test of a field of `take` with no bounds has no twin: the bounds here are the module's, held to `Take`'s schema by `a_worker_asks_for_jobs_within_what_take_states`.

use std::ffi::OsString;
use std::future::pending;
use std::io;
use std::path::{Component, Path, PathBuf};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::desk::{Desk, answered};
use super::given::{Folder, ran, told};
use super::{Slip, by_call, calls, ending, job, jobs, order, plain, served, take};
use crate::worker::serving::{FEWEST_JOBS, MOST_JOBS};
use crate::worker::{NotRun, Pace, manifests_asked, secrets_folder};
use crate::{Failed, Job, NotStarted, Unstarted, Worker, effect};

/// The longest that worker §4 lets a worker go between two beats for an attempt.
const BEAT_AT_MOST: std::time::Duration = std::time::Duration::from_secs(30);

/// Returns the refusal of a start.
fn not_started(ended: Result<(), NotRun>) -> NotStarted {
    match ended {
        Err(NotRun::NotStarted(refused)) => refused,
        other => panic!("the worker ended otherwise than not started: {other:?}"),
    }
}

/// A worker carries a kind at least, and holds from 1 to 100 attempts at once, as `take` asks.
///
/// Scenario: a worker of one kind is made with 0 slots, and with 101, and one of no kind with one slot; each serves.
///
/// Expected behavior:
/// - its start is refused as `invalid_argument`, whose details name what it was given wrongly and what was expected, and whose message says what is wrong and what to set, in the words of Python's.
#[test]
fn a_worker_of_no_kind_no_slot_or_more_than_take_asks_for_does_not_start() {
    let rows = [
        (
            1,
            0,
            ("max_jobs", "a whole number from 1 to 100"),
            "`max_jobs` is 0: name a whole number from 1 to 100",
        ),
        (
            1,
            101,
            ("max_jobs", "a whole number from 1 to 100"),
            "`max_jobs` is 101: name a whole number from 1 to 100",
        ),
        (
            0,
            1,
            ("carry", "one kind at least"),
            "the worker carries no kind: give it one kind at least",
        ),
    ];
    for (kinds, max_jobs, (argument, expected), message) in rows {
        let mut worker = Worker::default().max_jobs(max_jobs);
        for _ in 0..kinds {
            worker = worker.carry(super::order());
        }

        let refused = not_started(ran(worker.serve(&told(&[]), pending::<()>())));

        assert_eq!(
            (refused.reason, refused.to_string()),
            (Unstarted::InvalidArgument, message.to_owned())
        );
        let details = [("argument", argument), ("expected", expected)]
            .map(|(key, value)| (key.to_owned(), value.to_owned()));
        assert_eq!(refused.details, details.into_iter().collect());
    }
}

/// A worker beats every 30 seconds at least, and waits from 1 second to 30 to ask again.
///
/// Scenario: the beat's interval and the first and last waits are read as the module states them, which the other worker tests make short. The beat's bound is the page's (worker §4); the waits are the module's own, which no page states.
///
/// Expected behavior:
/// - the beat's interval is 30 seconds at most, as worker §4 asks;
/// - the first wait is 1 second, and the last 30, as the module says.
#[test]
fn a_worker_beats_within_its_page_and_waits_as_its_module_says() {
    let pace = Pace::default();

    assert!(pace.beat <= BEAT_AT_MOST);
    assert_eq!(
        (pace.first_wait.as_secs(), pace.last_wait.as_secs()),
        (1, 30)
    );
}

/// A worker asks for as many jobs, and holds a `take` for as long, as `take`'s schema lets it.
///
/// Scenario: the schema that schemars writes of `Take` is read for the least and the most of `max_jobs` and the most of `wait_seconds`.
///
/// Expected behavior:
/// - the worker's fewest and most slots, and its hold, are those bounds.
#[test]
fn a_worker_asks_for_jobs_within_what_take_states() {
    let schema = serde_json::to_value(schemars::schema_for!(runs::Take)).unwrap();
    let field = |name: &str, bound: &str| schema["properties"][name][bound].as_u64();

    assert_eq!(
        (
            field("max_jobs", "minimum"),
            field("max_jobs", "maximum"),
            field("wait_seconds", "maximum")
        ),
        (
            Some(u64::from(FEWEST_JOBS)),
            Some(u64::from(MOST_JOBS)),
            Some(u64::from(runs::WaitSeconds::MOST.seconds()))
        )
    );
}

/// Only `--manifests` as the last argument asks for the lock file; else the program is a worker.
///
/// Scenario: a program's arguments are none, `--manifests` before another argument, `--manifests` that holds a value, and `--manifests` last.
///
/// Expected behavior:
/// - the last alone asks for the lock file.
#[test]
fn a_program_not_asked_for_its_manifests_as_its_last_argument_writes_none() {
    let rows: [(&[&str], bool); 4] = [
        (&["worker"], false),
        (&["worker", "--manifests", "-v"], false),
        (&["worker", "--manifests=x"], false),
        (&["worker", "-v", "--manifests"], true),
    ];
    for (arguments, asked) in rows {
        assert_eq!(
            manifests_asked(arguments.iter().map(OsString::from)),
            asked,
            "{arguments:?}"
        );
    }
}

/// The folder of secrets is the one that `KINEGRAPH_SECRETS` names, a relative path read from the folder that the program runs in, and none where it is unset or empty.
///
/// Scenario: the variable is unset, empty, absolute, and relative, the folder that the program runs in read and not read.
///
/// Expected behavior:
/// - unset or empty, it names none;
/// - absolute, it names itself, whether or not the folder is read;
/// - relative, it names that path under the folder that the program runs in, and where that folder is not read the start is refused as `invalid_variable`, which says so and asks for an absolute path.
#[test]
fn the_folder_of_secrets_is_named_from_the_folder_that_the_program_runs_in() {
    let runs_in = Path::new("/srv/worker");
    let gone = io::Error::from(io::ErrorKind::NotFound);
    let named = |value: Option<&str>, started_in: Result<&Path, &io::Error>| {
        let pairs = value.map(|value| vec![("KINEGRAPH_SECRETS", value)]);
        let variables = told(&pairs.unwrap_or_default());
        secrets_folder(&variables, started_in)
    };

    assert_eq!(named(None, Ok(runs_in)), Ok(None));
    assert_eq!(named(Some(""), Err(&gone)), Ok(None));
    assert_eq!(
        named(Some("/run/secrets"), Err(&gone)),
        Ok(Some(PathBuf::from("/run/secrets")))
    );
    assert_eq!(
        named(Some("secrets"), Ok(runs_in)),
        Ok(Some(PathBuf::from("/srv/worker/secrets")))
    );
    let refused = named(Some("secrets"), Err(&gone)).unwrap_err();
    assert_eq!(refused.reason, Unstarted::InvalidVariable);
    let details = [
        ("variable", "KINEGRAPH_SECRETS"),
        ("expected", "an absolute path"),
    ]
    .map(|(key, value)| (key.to_owned(), value.to_owned()));
    assert_eq!(refused.details, details.into_iter().collect());
    assert!(refused.to_string().starts_with(
        "KINEGRAPH_SECRETS names a relative path, and the folder that the program runs in cannot be read ("
    ));
    assert!(refused.to_string().ends_with("): name an absolute path"));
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

/// Calls the desk with its key, and gives back what it says.
async fn call(_job: Job, config: Keyed) -> Result<Slip, Failed> {
    Ok(Slip {
        slip_id: format!("{} with {}", config.order_id, config.key),
    })
}

/// Returns the kind `shop.call@1`, which reads the desk's key.
fn caller() -> crate::Effect<Keyed, Slip> {
    let keyed = Keyed {
        order_id: "o1".to_owned(),
        key: "an-invented-key".to_owned(),
    };
    let slip = Slip {
        slip_id: "o1".to_owned(),
    };
    effect("shop.call@1", "Call the desk with its key.", call).example(keyed, slip)
}

/// Returns a relative path from the folder that the program runs in to the path given.
fn relative(to: &Path) -> String {
    let here = std::env::current_dir().unwrap();
    let up = here
        .components()
        .filter(|step| matches!(step, Component::Normal(_)))
        .count();
    let below = to.strip_prefix("/").unwrap();
    format!("{}{}", "../".repeat(up), below.display())
}

/// A worker finds its secrets under the folder that `KINEGRAPH_SECRETS` names, a relative path from the folder that the program runs in.
///
/// Scenario: a folder holds `secrets/shop/desk_key`, and the variable names that folder's `secrets` by a relative path from the folder that the test runs in, or is unset or empty; the worker is handed two jobs of a call, each reading the key.
///
/// Expected behavior:
/// - with the variable named, both attempts find the key, and each result holds `[withheld]` where the key stood;
/// - with it unset or empty, each fails with `secret.not_found`, saying `folder`.
#[test]
fn a_worker_finds_its_secrets_under_the_folder_that_its_variable_names() {
    let folder = Folder::new();
    std::fs::create_dir_all(folder.path().join("secrets/shop")).unwrap();
    std::fs::write(
        folder.path().join("secrets/shop/desk_key"),
        "an-invented-key",
    )
    .unwrap();
    let path = relative(&folder.path().join("secrets"));
    let keyed = json!({"order_id": "o1", "key": null});
    let rows = [
        (
            Some(path.as_str()),
            json!({"result": {"slip_id": "o1 with [withheld]"}}),
        ),
        (
            None,
            json!({"failure": {"name": "desk_key", "what": "folder"}}),
        ),
        (
            Some(""),
            json!({"failure": {"name": "desk_key", "what": "folder"}}),
        ),
    ];
    for (named, settled) in rows {
        let desk = Desk::serving(None);
        let handed = ["k1", "k2"].map(|key| {
            job(
                key,
                "shop.call@1",
                None,
                Some(keyed.clone()),
                &[("desk_key", "/key")],
            )
        });
        let accepted = || answered(200, &json!({"verdict": "accepted"}), &[]);
        by_call(
            &desk,
            vec![
                ("take", jobs(&handed[..1])),
                ("take", jobs(&handed[1..])),
                ("take", ending()),
                ("settle", accepted()),
                ("settle", accepted()),
            ],
        );
        let variables = named.map_or_else(Vec::new, |named| vec![("KINEGRAPH_SECRETS", named)]);

        let _ = served(&desk, Worker::default().carry(caller()), &variables);

        let asked = calls(&desk);
        let names = asked
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>();
        assert_eq!(
            names,
            ["take", "settle", "take", "settle", "take"],
            "{named:?}"
        );
        for (_, body) in asked.iter().filter(|(name, _)| name == "settle") {
            if let Some(result) = settled.get("result") {
                assert_eq!(&body["result"], result, "{named:?}");
            } else {
                let failure = &body["failure"];
                assert_eq!(
                    (&failure["type"], &failure["details"]),
                    (&json!("secret.not_found"), &settled["failure"]),
                    "{named:?}"
                );
            }
        }
    }
}

/// A job whose read names no null position, or a name of no form, is refused as unread.
///
/// Scenario: the key's file is there; a worker is handed a job whose read names the order, which holds text, or one whose secret's name leads out of the space's folder, which the schema of `take`'s reply refuses, so the test server serves that reply unjudged.
///
/// Expected behavior:
/// - the worker ends with the refusal of a reply that is not read, whose status is the number 200: nothing is settled, and no file is read.
#[test]
fn a_job_whose_read_is_not_in_form_ends_the_worker_as_a_reply_not_read() {
    let folder = Folder::new();
    std::fs::create_dir_all(folder.path().join("shop")).unwrap();
    std::fs::write(folder.path().join("shop/desk_key"), "an-invented-key").unwrap();
    let keyed = json!({"order_id": "o1", "key": null});
    let rows = [
        (("desk_key", "/order_id"), true),
        (("../secrets/shop/desk_key", "/key"), false),
    ];
    for (read, in_schema) in rows {
        let desk = Desk::serving(None);
        let handed = jobs(&[job("k1", "shop.call@1", None, Some(keyed.clone()), &[read])]);
        by_call(
            &desk,
            vec![
                ("take", if in_schema { handed } else { handed.unjudged() }),
                ("take", ending()),
            ],
        );

        let ended = served(
            &desk,
            Worker::default().carry(caller()),
            &[("KINEGRAPH_SECRETS", folder.path().to_str().unwrap())],
        );

        let Err(NotRun::NotServed(refused)) = ended else {
            panic!("the worker ended otherwise than refused: {ended:?}");
        };
        assert_eq!(
            (refused.class().name(), refused.reason()),
            ("generic", "reply_unread"),
            "{read:?}"
        );
        assert_eq!(
            Value::Object(refused.details().clone()),
            json!({"status": 200})
        );
        assert!(refused.details()["status"].is_u64());
        assert_eq!(
            calls(&desk)
                .into_iter()
                .map(|(name, _)| name)
                .collect::<Vec<_>>(),
            ["take"]
        );
    }
}

/// A job whose connection is null is done as one that names none, as the reader takes null for none.
///
/// Scenario: a worker that carries `shop.order@1` is handed a job whose `connection` is null, which the schema of `take`'s reply refuses, so the test server serves that reply unjudged; the settlement is answered `accepted`.
///
/// Expected behavior:
/// - the attempt is settled with what the handler gave, and the worker takes again.
#[test]
fn a_job_whose_connection_is_null_is_done_as_one_that_names_none() {
    let desk = Desk::serving(None);
    let mut handed = plain("k1");
    handed["connection"] = Value::Null;
    by_call(
        &desk,
        vec![
            ("take", jobs(&[handed]).unjudged()),
            ("take", ending()),
            (
                "settle",
                answered(200, &json!({"verdict": "accepted"}), &[]),
            ),
        ],
    );

    let _ = served(&desk, Worker::default().carry(order()), &[]);

    let result = json!({"protocol": 1, "key": "k1", "attempt": 1, "result": {"slip_id": "k1o1"}});
    let kinds = ["shop.order@1"];
    assert_eq!(
        calls(&desk),
        [
            take(1, 60, &kinds),
            ("settle".to_owned(), result),
            take(1, 60, &kinds)
        ]
    );
}
