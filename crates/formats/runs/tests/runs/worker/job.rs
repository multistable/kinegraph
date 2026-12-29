// SPDX-License-Identifier: Apache-2.0
//! The job that a worker is handed for an attempt, as `Job::handed_out` makes it (worker §2, §5), and how a line of a log names its attempt (security §4).

use std::num::NonZeroU32;

use access::Space;
use graphs::{KindName, KindVersion, Name};
use kinegraph_runs::{
    Attempt, AttemptKey, Instant, Job, JobKey, RunId, SecretRead, Tag, Work, named,
};
use pointer::Pointer;
use serde_json::json;

use super::values::full_job;

/// A job handed out holds its attempt's every member, with no connection.
///
/// Scenario: the second attempt at a charge of the run `run-7` of the space `shop-eu`, with its own node and tag, a configuration of two members and one read of a secret, is handed out under a trace, to be settled by an instant of its own.
///
/// Expected behavior:
/// - the job's key, number, kind, version, node, tag, configuration and secrets are the attempt's;
/// - its space and its run are the ones given, and so are its deadline and its trace;
/// - it names no connection.
#[test]
fn a_job_handed_out_holds_its_attempt_s_every_member_with_no_connection() {
    let config = json!({"customer": "C-9", "token": null});
    let secret = SecretRead::new("crm_token".parse().unwrap(), Pointer::root().key("token"));
    let attempt = Attempt {
        key: AttemptKey(r#"[["run-7",["charge",["a"]]],2]"#.to_owned()),
        job: JobKey(r#"["run-7",["charge",["a"]]]"#.to_owned()),
        attempt: NonZeroU32::new(2).unwrap(),
        node: Name("charge".to_owned()),
        tag: Tag(r#"["a"]"#.to_owned()),
        kind: KindName("crm.charge".to_owned()),
        version: KindVersion("3".to_owned()),
        config: config.as_object().cloned().unwrap(),
        secrets: vec![secret.unwrap()],
        timeout_seconds: NonZeroU32::new(45).unwrap(),
        not_before: "2026-12-26T09:00:00Z".parse().unwrap(),
    };
    let space: Space = "shop-eu".parse().unwrap();
    let run = RunId("run-7".to_owned());
    let deadline: Instant = "2026-12-26T09:00:45Z".parse().unwrap();
    let trace = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";

    let Job {
        key,
        attempt: number,
        space: handed_space,
        work,
        deadline: handed_deadline,
        trace: handed_trace,
    } = Job::handed_out(&space, &run, &attempt, deadline, trace.to_owned());
    let Work::Effect {
        kind,
        version,
        run: handed_run,
        node,
        tag,
        config: handed_config,
        connection,
        secrets,
    } = work;

    assert_eq!(key, attempt.job);
    assert_eq!(number, attempt.attempt);
    assert_eq!(handed_space, space);
    assert_eq!(kind, attempt.kind);
    assert_eq!(version, attempt.version);
    assert_eq!(handed_run, run);
    assert_eq!(node, attempt.node);
    assert_eq!(tag, attempt.tag);
    assert_eq!(handed_config, attempt.config);
    assert_eq!(connection, None);
    assert_eq!(secrets, attempt.secrets);
    assert_eq!(handed_deadline, deadline);
    assert_eq!(handed_trace, trace);
}

/// A line of a log names an attempt by its run, its node and its tag's SHA-256, and by nothing else of the job.
///
/// Scenario: the job of an attempt at the node `refund` of the run `run-1`, whose tag is `[]`, with a connection and a secret read, is named.
///
/// Expected behavior:
/// - the name is the run, the node and the SHA-256 of `[]`, whole: it holds neither the tag, nor the job's key, which holds the tag, nor the configuration, the connection or the secret's name.
#[test]
fn a_line_names_an_attempt_by_its_run_its_node_and_its_tag_s_sha_256_alone() {
    let job = full_job("shop".parse().unwrap());

    assert_eq!(
        named(&job),
        "run `run-1`, node `refund`, tag 4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945"
    );
}
