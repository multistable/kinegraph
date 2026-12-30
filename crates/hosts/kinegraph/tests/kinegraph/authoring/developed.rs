// SPDX-License-Identifier: Apache-2.0
//! What a project that `init` wrote gives through `dev`, as its author starts it: `dev` started by `test`'s next action as it is written, the words of `init`'s second, and a run of the project's workflow started by the `start` of `dev`'s `ready`, then waited for and read by the next actions of `runs start`, each as it is written, which the first session and each case of law W1 hold; and `dev` over that project on Temporal, started by the author's own words, which the first session's second case holds (law W8).

use std::ffi::OsString;
use std::path::Path;
use std::process::{Command, Stdio};

use serde_json::{Value, json};

use crate::developing::{Developing, END, alive_id};
use crate::ran::{ended_within, ran_as_written};
use crate::running::PATIENCE;

/// Runs `dev` from `at` by `written`, `test`'s next action as it is written or the author's own words, with `variables`, the program's own folder first on their `PATH`, and `KINEGRAPH_LISTEN` a port of `127.0.0.1` that the system chooses; runs its `ready`'s `start` as it is written, within [`PATIENCE`]; waits for that run by `runs start`'s first next action, `runs wait`, and reads its record by its second, `runs read`, each as it is written and within the leaf's own time; then tells `dev` to end. Holds that `runs start`'s next actions are `runs wait`, then `runs read`, of the run, each asking `dev`'s server about the space `dev`; that the run completes, greeting Ada, as the event file that `init` wrote names her, that `dev` writes after `ready` nothing but `said` events of the project's one worker, worker 1, such as the lines that cargo writes as it starts a program in Rust, and `heartbeat`, which a `dev` that has written nothing for 15 seconds writes at any moment, and then `end`, that it ends well, and that no program that it started runs, by their process ids; a `dev` that a failure leaves is ended as [`Developing`] ends it. Returns the line of `runs read`.
pub(crate) fn developed(at: &Path, written: &str, variables: &[(OsString, OsString)]) -> Value {
    let program = Path::new(env!("CARGO_BIN_EXE_kinegraph")).parent().unwrap();
    let mut path = program.as_os_str().to_owned();
    for (name, value) in variables {
        if name == "PATH" {
            path.push(":");
            path.push(value);
        }
    }
    let path = path.into_string().unwrap();
    let mut told: Vec<(&str, &str)> = (variables.iter())
        .filter(|(name, _)| name != "PATH")
        .map(|(name, value)| (name.to_str().unwrap(), value.to_str().unwrap()))
        .collect();
    told.extend([("PATH", path.as_str()), ("KINEGRAPH_LISTEN", "127.0.0.1:0")]);
    let (mut developing, ready) = Developing::written(at, written, &told);
    let Some(start) = ready["start"]["command"].as_str() else {
        panic!("`ready` gives no start: {ready}");
    };
    let begun = Command::new("/bin/sh")
        .args(["-c", start])
        .env_clear()
        .env("PATH", program)
        .current_dir(at)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let begun = ended_within(begun, PATIENCE, start);
    let begun: Value = serde_json::from_slice(&begun.stdout).unwrap();
    let [(waited, waited_exit), (read, read_exit)] = waited_and_read(at, &begun, &ready);
    let programs = developing.programs();
    developing.signal("TERM");
    let (rest, errors, exit) = developing.ended();

    assert_eq!(begun["result"]["verdict"], "started", "{begun}");
    assert_eq!(
        (&waited["result"]["run"]["status"], waited_exit),
        (&json!("completed"), Some(0)),
        "{waited}"
    );
    assert_eq!(
        (
            &read["result"]["run"]["status"],
            &read["result"]["run"]["output"],
            read_exit
        ),
        (
            &json!("completed"),
            &json!({"greeting": "Hello, Ada."}),
            Some(0)
        ),
        "{read}"
    );
    let (last, before) = rest.split_last().map_or((None, &[][..]), |(last, before)| {
        (Some(last.as_str()), before)
    });
    let others: Vec<&String> = (before.iter())
        .filter(|line| {
            let event: Value = serde_json::from_str(line).unwrap();
            event["event"] != "heartbeat"
                && (&event["event"], &event["worker"]) != (&json!("said"), &json!(1))
        })
        .collect();
    assert_eq!(
        (last, others, errors, exit),
        (Some(END), Vec::<&String>::new(), Vec::new(), Some(0)),
        "{rest:?}"
    );
    assert_ne!(programs, Vec::<String>::new());
    let running: Vec<&String> = (programs.iter()).filter(|id| alive_id(id)).collect();
    assert_eq!(running, Vec::<&String>::new(), "of {programs:?}");
    read
}

/// Returns the lines of `runs start`'s two next actions in `begun`, its line, each run from `at` as it is written, once it holds that they are `runs wait`, then `runs read`, of the run that it started, each asking the server of `dev`'s `ready`, `ready`, about the space `dev`.
pub(crate) fn waited_and_read(
    at: &Path,
    begun: &Value,
    ready: &Value,
) -> [(Value, Option<i32>); 2] {
    let run = begun["result"]["run"].as_str().unwrap();
    let next: Vec<&str> = (begun["next_actions"].as_array().unwrap().iter())
        .map(|action| action["command"].as_str().unwrap())
        .collect();
    let asked = format!("--server {} --space dev", ready["url"].as_str().unwrap());
    assert_eq!(
        next,
        [
            format!("kinegraph runs wait {run} {asked}"),
            format!("kinegraph runs read {run} {asked}")
        ],
        "{begun}"
    );
    [
        ran_as_written(next[0], at, &[]),
        ran_as_written(next[1], at, &[]),
    ]
}
