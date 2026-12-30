// SPDX-License-Identifier: Apache-2.0
//! The runner that `kinegraph dev` tells the workers' programs that it starts to work (project §5): the one that it serves, as its settings say it, whichever layer named it, so that a project's workers serve the runner that its server serves (law W7).
//!
//! A project here is [`project`]'s, or one that `init` wrote, and `dev` is started from the folder above the project's, which holds the file that its `--config` names.

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::path::Path;

use serde_json::{Value, json};

use crate::dev_process::{DevProcess, NAMESPACE};
use crate::developed::waited_and_read;
use crate::developing::{Developing, Workers, project};
use crate::ran::{add_worker, ran_as_written};
use crate::running::DEVELOPMENT;
use crate::serving::on_temporal::{away, temporal_settings};

/// The script of a worker's program that gives no kind, and that, started to work, writes its variables, one on each line, and ends.
const WRITES_ITS_VARIABLES: &str =
    r#"if [ "$0" = --manifests ]; then printf '{"lock":1,"kinds":[]}\n'; else /usr/bin/env; fi"#;

/// Runs `dev` over the project's folder `refunds`, whose worker's program is `refunds_worker`, from the folder above it, with `options` after [`DEVELOPMENT`]'s and with `variables` alone; and returns the variables of a name that opens as `runner.kind`'s does that it tells a second worker's program, each written as `env` writes it.
fn told(refunds: &Path, options: &[&str], variables: &[(&str, &str)]) -> BTreeSet<String> {
    add_worker(refunds, &json!(["/bin/sh", "-c", WRITES_ITS_VARIABLES]));
    let words = [&["refunds"][..], &DEVELOPMENT, options].concat();
    let developing = Developing::start_with(refunds.parent().unwrap(), &words, variables);
    let mut events = Vec::new();
    while events
        .last()
        .is_none_or(|event: &Value| event["worker"] != 2 || event["event"] != "worker")
    {
        events.extend(developing.until("worker"));
    }
    (events.iter())
        .filter(|event| event["event"] == "said" && event["worker"] == 2)
        .filter_map(|event| event["text"].as_str())
        .filter(|text| text.starts_with("KINEGRAPH_RUNNER"))
        .map(str::to_owned)
        .collect()
}

/// `dev` tells each worker's program that it starts to work the runner that it serves, as its settings say it: under the local runner that runner's word alone, and under the Temporal runner how Temporal is reached too, whichever of a file, a variable and a default says it, with each file by the path that `dev` opens, in place of what `dev`'s own variable holds. The variable of the server's queue is none of these, and reaches the program as `dev` has it.
///
/// Scenario: a project's second worker's program writes its variables and ends. `dev` is run over it with no setting of the runner; then, over another such project, with a file that names the Temporal runner, its address, where nothing listens, its Temporal namespace, TLS and the file of the API key by a relative path, and with the variables of the file of certificates, by a relative path, and of the server's queue.
///
/// Expected behavior:
/// - the first program is told `local`, and no other variable of the runner's;
/// - the second is told the six of the Temporal runner: the file's values, and the two files by their paths under the folder that `dev` was started in; and the server's queue, as `dev`'s variable holds it.
#[test]
fn a_worker_s_program_is_told_the_runner_as_dev_s_settings_say_it() {
    let local = told(&project("telling-local", Workers::Refunds), &[], &[]);

    let refunds = project("telling-temporal", Workers::Refunds);
    let session = refunds.parent().unwrap();
    for file in ["ca.pem", "temporal.key"] {
        std::fs::write(session.join(file), "invented\n").unwrap();
    }
    let address = away();
    let settings = temporal_settings(session, "", &address, "workflows");
    let text = std::fs::read_to_string(&settings).unwrap();
    let text = format!("{text}tls = true\napi_key_file = \"temporal.key\"\n");
    std::fs::write(&settings, text).unwrap();
    let temporal = told(
        &refunds,
        &["--config", settings.to_str().unwrap()],
        &[
            ("KINEGRAPH_RUNNER_TEMPORAL_CA", "ca.pem"),
            ("KINEGRAPH_RUNNER_TEMPORAL_QUEUE", "ours"),
        ],
    );

    let under = |file: &str| session.join(file).display().to_string();
    assert_eq!(
        local,
        BTreeSet::from(["KINEGRAPH_RUNNER_KIND=local".to_owned()])
    );
    assert_eq!(
        temporal,
        BTreeSet::from([
            "KINEGRAPH_RUNNER_KIND=temporal".to_owned(),
            format!("KINEGRAPH_RUNNER_TEMPORAL_ADDRESS={address}"),
            "KINEGRAPH_RUNNER_TEMPORAL_NAMESPACE=workflows".to_owned(),
            "KINEGRAPH_RUNNER_TEMPORAL_TLS=true".to_owned(),
            format!("KINEGRAPH_RUNNER_TEMPORAL_CA={}", under("ca.pem")),
            format!(
                "KINEGRAPH_RUNNER_TEMPORAL_API_KEY_FILE={}",
                under("temporal.key")
            ),
            "KINEGRAPH_RUNNER_TEMPORAL_QUEUE=ours".to_owned(),
        ])
    );
}

/// A run completes under `dev` on Temporal where a file alone names the runner: the project's worker is told it, and `dev` itself by no variable.
///
/// Scenario: Temporal's development server; `dev` is run with no variable over a project whose one worker's program is the example `refunds_worker` and whose folder holds an event file, with a file that names the Temporal runner, its address and its Temporal namespace; the `start` of `dev`'s `ready` is run as it is written, and its run waited for and read by the two next actions of `runs start`, each as it is written.
///
/// Expected behavior:
/// - the run completes, and gives the refund that the program makes of a job of the order `o1`, which names the job's key;
/// - its record holds one attempt at the refund, which ended with no failure.
#[test]
fn a_run_completes_under_dev_on_temporal_told_by_a_file_alone() {
    let temporal = DevProcess::listening();
    let refunds = project("telling-by-a-file", Workers::Refunds);
    let session = refunds.parent().unwrap();
    std::fs::write(refunds.join("event.json"), r#"{"order_id": "o1"}"#).unwrap();
    let settings = temporal_settings(session, "", &temporal.address(), NAMESPACE);
    let options = ["refunds", "--config", settings.to_str().unwrap()];

    let developing = Developing::start(session, &[&options[..], &DEVELOPMENT].concat());
    let ready = developing.event();
    let start = ready["start"]["command"].as_str().unwrap();
    let (begun, _exit) = ran_as_written(start, session, &[]);
    let [_waited, (read, _read_exit)] = waited_and_read(session, &begun, &ready);

    let (run, record) = (&begun["result"]["run"], &read["result"]);
    let refund = json!({"refund_id": format!("o1-[{run},[\"refund\",[]]]")});
    let attempts = attempts(record, "refund");
    assert_eq!(
        (&record["run"]["status"], &record["run"]["output"], attempts),
        (
            &json!("completed"),
            &refund,
            vec![(&json!(1), true, &Value::Null)]
        ),
        "{read}"
    );
}

/// Returns the attempts at `node`'s firing in `record`, a run's record in which the node fired once: each by its number, whether it ended, and its failure.
pub(crate) fn attempts<'a>(record: &'a Value, node: &str) -> Vec<(&'a Value, bool, &'a Value)> {
    let firing = (record["firings"].as_array().unwrap().iter())
        .find(|firing| firing["node"] == node)
        .unwrap();
    (firing["attempts"].as_array().unwrap().iter())
        .map(|attempt| {
            let ended = attempt["ended_at"].is_string();
            (&attempt["attempt"], ended, &attempt["failure"])
        })
        .collect()
}

/// Returns how the one worker's program of the project `name` in `session` ends where `dev`, started there with `variables` alone, tells it the Temporal runner, reached where nothing listens: the last line that it wrote, and the event of its end. The store is in memory, so that one that `dev` kept in the project's folder under the local runner refuses nothing.
pub(crate) fn ended_told_temporal(
    session: &Path,
    name: &str,
    variables: &[(OsString, OsString)],
) -> (Value, Value) {
    let in_memory = "[store]\nkind = \"memory\"\n";
    let settings = temporal_settings(session, in_memory, &away(), NAMESPACE);
    let options = [name, "--config", settings.to_str().unwrap()];
    let variables: Vec<(&str, &str)> = (variables.iter())
        .map(|(name, value)| (name.to_str().unwrap(), value.to_str().unwrap()))
        .collect();
    program_ended(session, &[&options[..], &DEVELOPMENT].concat(), &variables)
}

/// Returns how the one worker's program of a project ends where `dev`, started in `session` with `words` and with `variables` alone, starts it to work: the last line that it wrote, and the event of its end.
pub(crate) fn program_ended(
    session: &Path,
    words: &[&str],
    variables: &[(&str, &str)],
) -> (Value, Value) {
    let developing = Developing::start_with(session, words, variables);
    let mut events = developing.until("worker");
    let ended = events.pop().unwrap();
    let said = (events.into_iter()).rfind(|event| event["event"] == "said");
    (said.unwrap_or_default(), ended)
}
