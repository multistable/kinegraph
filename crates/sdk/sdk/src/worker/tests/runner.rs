// SPDX-License-Identifier: Apache-2.0
//! Which runner a worker serves, in a build with the library's part for Temporal and in one without it: the twins of the Python package's `test_worker_runner.py` that ask nothing of Temporal.
//!
//! What a worker for the Temporal runner reads, and gives, is in `on_temporal.rs`, beside this file. `a_worker_told_temporal_without_its_part_does_not_start_and_names_the_feature` is the twin of Python's `test_a_worker_told_temporal_without_its_library_does_not_start_and_names_the_extra`, since a Rust worker takes its part for Temporal by a feature. Python's `test_a_module_missing_beside_temporal_s_library_is_raised_as_it_came` and `test_a_project_s_own_file_of_the_library_s_name_is_not_taken_as_a_library_not_installed` have no twin, since a Rust program finds no library as it runs. `the_manifests_are_written_before_the_runner_is_read`, which a process of its own shows, is in `tests/sdk/worker.rs`.

use std::collections::{BTreeMap, HashMap};
use std::ffi::OsString;
use std::future::{Pending, ready};
use std::os::unix::ffi::OsStringExt as _;
use std::pin::Pin;

use super::desk::Desk;
use super::given::{ran, told};
use super::{by_call, calls, ending, order, refusal, refused_start, served};
use crate::worker::{NotCarried, NotRun};
use crate::{Unstarted, Worker};

/// The variable that names the runner.
const RUNNER: &str = "KINEGRAPH_RUNNER_KIND";

/// What [`Worker::run`] and [`Worker::serve`] return, in every build: a future with no `Send` bound.
type Serving<'a> = Pin<Box<dyn Future<Output = Result<(), NotRun>> + 'a>>;

/// The program's variables, as [`Worker::serve`] takes them.
type Variables = HashMap<OsString, OsString>;

/// Returns the details of a refusal, of the names and values given.
fn details(pairs: [(&str, &str); 2]) -> BTreeMap<String, String> {
    let pairs = pairs.map(|(name, value)| (name.to_owned(), value.to_owned()));
    pairs.into_iter().collect()
}

/// The future of a worker is of one type in a build with the part for Temporal and in one without it, so that a program that builds with one builds with the other.
///
/// Scenario: `Worker::run` and `Worker::serve` are each taken as a function whose return is the boxed future with no `Send` bound, in whichever build the test is.
///
/// Expected behavior:
/// - the two are of those types, which the compiler holds.
#[test]
fn the_future_of_a_worker_is_of_one_type_in_every_build() {
    fn run<'a>() -> fn(&'a Worker) -> Serving<'a> {
        Worker::run
    }
    fn serve<'a>() -> fn(&'a Worker, &'a Variables, Pending<()>) -> Serving<'a> {
        Worker::serve
    }

    let _ = (run(), serve());
}

/// A worker told no runner, or `local`, asks its server for jobs, since `local` is the default.
///
/// Scenario: a worker serves against the test server with `KINEGRAPH_RUNNER_KIND` not set, and as `local`, and the server refuses its first `take` for good.
///
/// Expected behavior:
/// - the server is asked for one `take`, and the worker ends with its refusal.
#[test]
fn a_worker_told_no_runner_or_the_local_one_asks_its_server() {
    let rows: [&[(&str, &str)]; 2] = [&[], &[(RUNNER, "local")]];
    for variables in rows {
        let desk = Desk::serving(None);
        by_call(&desk, vec![("take", ending())]);

        let refused = refusal(served(&desk, Worker::default().carry(order()), variables));

        assert_eq!(refused.reason(), "malformed", "{variables:?}");
        let asked = calls(&desk).into_iter().map(|(name, _)| name);
        assert_eq!(asked.collect::<Vec<_>>(), ["take"], "{variables:?}");
    }
}

/// A worker told anything but one of the two words does not start, as a server does not.
///
/// Scenario: a worker serves with `KINEGRAPH_RUNNER_KIND` as another word, as nothing, as `temporal` in two other cases and with a space before it, as `local` with a line ending after it, and as bytes that are not UTF-8.
///
/// Expected behavior:
/// - the start is refused as `invalid_variable`, with the variable and the two words that it takes, which the message names too.
#[test]
fn a_worker_told_another_runner_does_not_start_and_names_both() {
    let words = ["remote", "", "Temporal", "TEMPORAL", " temporal", "local\n"];
    let held = (words.into_iter().map(OsString::from)).chain([OsString::from_vec(vec![0xff])]);
    for word in held {
        let variables = HashMap::from([(OsString::from(RUNNER), word.clone())]);
        let worker = Worker::default().carry(order());

        let refused = refused_start(&worker, &variables);

        assert_eq!(
            (refused.reason, refused.to_string().as_str()),
            (
                Unstarted::InvalidVariable,
                "KINEGRAPH_RUNNER_KIND holds what it does not take: set it to `local` or `temporal`, or unset it"
            ),
            "{word:?}"
        );
        let expected = [("variable", RUNNER), ("expected", "`local` or `temporal`")];
        assert_eq!(refused.details, details(expected), "{word:?}");
    }
}

/// A worker of no kind, of no slot, or of two kinds of one kind and version is refused for that, whatever runner it is told.
///
/// Scenario: a worker that carries no kind, one with `max_jobs` of 0 and one that carries `shop.order@1` twice each serve with `KINEGRAPH_RUNNER_KIND` as `temporal`, and as the name of no runner.
///
/// Expected behavior:
/// - the first two are refused as `invalid_argument` of their argument, and the third as not carried, and none for the variable or for what the Temporal runner needs.
#[test]
fn no_kind_and_no_slot_are_refused_before_the_runner_is_read() {
    for runner in ["temporal", "remote"] {
        let variables = told(&[(RUNNER, runner)]);
        let no_kind = refused_start(&Worker::default(), &variables);
        let no_slot = refused_start(&Worker::default().carry(order()).max_jobs(0), &variables);
        let doubled = Worker::default().carry(order()).carry(order());
        let twice = ran(doubled.serve(&variables, ready(())));

        for (refused, argument) in [(no_kind, "carry"), (no_slot, "max_jobs")] {
            assert_eq!(refused.reason, Unstarted::InvalidArgument, "{runner}");
            assert_eq!(refused.details["argument"], argument, "{runner}");
        }
        let kind = "shop.order@1".to_owned();
        assert!(
            matches!(&twice, Err(NotRun::NotCarried(why)) if *why == NotCarried::Twice { kind }),
            "{runner}: {twice:?}"
        );
    }
}

/// A worker told `temporal` and built without its part for Temporal says how the part is added.
///
/// Scenario: a worker built without the feature `temporal` serves with `KINEGRAPH_RUNNER_KIND` as `temporal`.
///
/// Expected behavior:
/// - the start is refused as `invalid_variable`, with the variable and what it is to hold;
/// - the message names the whole line to write, at the library's version, the file to write it in, and the build that follows.
#[cfg(not(feature = "temporal"))]
#[test]
fn a_worker_told_temporal_without_its_part_does_not_start_and_names_the_feature() {
    let worker = Worker::default().carry(order());

    let refused = refused_start(&worker, &told(&[(RUNNER, "temporal")]));

    let version = env!("CARGO_PKG_VERSION");
    let line = format!("kinegraph-sdk = {{ version = \"={version}\", features = [\"temporal\"] }}");
    assert_eq!(
        (refused.reason, refused.to_string()),
        (
            Unstarted::InvalidVariable,
            format!(
                "KINEGRAPH_RUNNER_KIND is `temporal`, and this worker is built without its part for Temporal: write the line of `kinegraph-sdk` in `Cargo.toml` as `{line}`, and build it again"
            )
        )
    );
    let expected = "`local`, or `temporal` where the worker is built with the feature `temporal`";
    assert_eq!(
        refused.details,
        details([("variable", RUNNER), ("expected", expected)])
    );
}
