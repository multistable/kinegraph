// SPDX-License-Identifier: Apache-2.0
//! `runs wait`, run as its caller runs it against a server that the built program runs: one line, once the run has ended while it waits, through a relay that tells the test of each connection that the program opens; and a record past the bound of a line, given in part, and whole by `--out`.

use std::net::{SocketAddr, TcpListener};
use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};

use super::{commands, deployed, is_read_result, ran};
use crate::running::{PATIENCE, posted, take, within};

/// What the test of `runs wait` is told, as the program runs: that it opened another connection to the server, or its line.
enum Told {
    /// The program opened its connection of this number, counted from 1.
    Asked(usize),
    /// The program wrote its one line, and exited so.
    Line(Value, Option<i32>),
}

/// Returns the address of a relay in front of the server at `address`, which tells `told` of each connection that it is opened, before it passes it on.
fn relayed(address: SocketAddr, told: Sender<Told>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let relay = format!("http://{}", listener.local_addr().unwrap());
    thread::spawn(move || {
        for (number, caller) in listener.incoming().enumerate() {
            let Ok(caller) = caller else { return };
            let _ = told.send(Told::Asked(number + 1));
            let Ok(server) = std::net::TcpStream::connect(address) else {
                return;
            };
            let (mut asked, mut to_server) =
                (caller.try_clone().unwrap(), server.try_clone().unwrap());
            thread::spawn(move || {
                let _ = std::io::copy(&mut asked, &mut to_server);
            });
            let (mut answer, mut to_caller) = (server, caller);
            thread::spawn(move || {
                let _ = std::io::copy(&mut answer, &mut to_caller);
                let _ = to_caller.shutdown(std::net::Shutdown::Both);
            });
        }
    });
    relay
}

/// `runs wait` gives one line, the whole record of the run, once the run has ended while it waits.
///
/// Scenario: a run of the thin workflow is started and read until its status says running; a worker takes the run's job; `runs wait` is run as a process, through a relay in front of the server that tells the test of each connection; once the program opens its second connection, after it has read the record of the running run, the worker settles the job; the test waits 60 seconds at most for each thing that it is told.
///
/// Expected behavior:
/// - the run is read running within the test's bound;
/// - the worker's settle is answered 200;
/// - the program writes one line on standard output, and nothing on standard error, and exits 0;
/// - its result is the whole record of the run, which has completed and holds `ended_at`, and passes the schema that `runs read` names, and it is untrusted;
/// - its one next action describes `runs wait`.
#[test]
fn runs_wait_gives_one_line_with_the_record_once_the_run_has_ended() {
    let (_running, address, at) = deployed("asking-wait");
    let server = format!("http://{address}");
    let asked = ["--server", server.as_str(), "--space", "shop"];
    let (started, _) = ran(
        &at,
        &[
            &["runs", "start", "thin", "--event", r#"{"cents": 500}"#][..],
            &asked,
        ]
        .concat(),
        &[],
    );
    let run = started["result"]["run"].as_str().unwrap().to_owned();
    let running = within(PATIENCE, || {
        let (whole, _) = ran(&at, &[&["runs", "read", &run][..], &asked].concat(), &[]);
        whole["result"]["run"]["status"] == "running"
    });
    let taken = posted(address, "runs/take", "", take(5).to_string().as_bytes()).json();
    let job = taken["jobs"][0].clone();

    let (told, telling) = mpsc::channel();
    let relay = relayed(address, told.clone());
    {
        let at = at.clone();
        let words: Vec<String> = ["runs", "wait", &run, "--server", &relay, "--space", "shop"]
            .into_iter()
            .map(str::to_owned)
            .collect();
        thread::spawn(move || {
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            let (line, exit) = ran(&at, &words, &[]);
            let _ = told.send(Told::Line(line, exit));
        });
    }
    let mut settled = None;
    let (line, exit) = loop {
        match telling.recv_timeout(Duration::from_secs(60)).unwrap() {
            Told::Asked(2) => {
                let settle = json!({"protocol": 1, "key": job["key"], "attempt": job["attempt"], "result": {"refund_id": "r1"}});
                settled =
                    Some(posted(address, "runs/settle", "", settle.to_string().as_bytes()).status);
            }
            Told::Asked(_) => {}
            Told::Line(line, exit) => break (line, exit),
        }
    };

    assert!(running);
    assert_eq!(settled, Some(200), "{line}");
    assert_eq!(exit, Some(0), "{line}");
    let record = &line["result"];
    assert_eq!(
        (&record["run"]["run"], &record["run"]["status"]),
        (&json!(run), &json!("completed")),
        "{line}"
    );
    assert!(record["run"].get("ended_at").is_some(), "{line}");
    assert!(is_read_result(record), "{record}");
    assert_eq!(line["untrusted"], true);
    assert_eq!(commands(&line), ["kinegraph describe runs wait"]);
}

/// A record past the bound of a line is given by `runs wait` in part, and `--out` writes it whole.
///
/// Scenario: a run of the thin workflow is started with an event that holds a text of 10,000 characters, so that its record is past the 8 KiB of a result; a worker takes its job and settles it, and the run is read until it has completed; `runs wait` is run, then `runs wait --out record.json`.
///
/// Expected behavior:
/// - the worker's settle is answered 200, and the run is read completed within the test's bound;
/// - the wait is cut: `result_cut`, and a result that holds the record's number, of its run the six fields that hold no content, the run completed, and a count of each of its lists, and no text of the event;
/// - `--out` exits 0 and writes the whole record, the text among it, and the line names the file with its bytes, and says that its result is untrusted;
/// - the cut and the whole record each pass the schema that `runs read` names;
/// - each line's next actions describe `runs wait`.
#[test]
fn a_record_past_the_bound_is_given_by_runs_wait_in_part_and_whole_by_out() {
    let (_running, address, at) = deployed("asking-wait-cut");
    let server = format!("http://{address}");
    let event = json!({"cents": 500, "note": "n".repeat(10_000)}).to_string();
    let asked = ["--server", server.as_str(), "--space", "shop"];
    let (started, _) = ran(
        &at,
        &[&["runs", "start", "thin", "--event", &event][..], &asked].concat(),
        &[],
    );
    let run = started["result"]["run"].as_str().unwrap().to_owned();
    let taken = within(PATIENCE, || {
        let taken = posted(address, "runs/take", "", take(5).to_string().as_bytes()).json();
        let job = taken["jobs"][0].clone();
        if job.is_null() {
            return false;
        }
        let settle = json!({"protocol": 1, "key": job["key"], "attempt": job["attempt"], "result": {"refund_id": "r1"}});
        posted(address, "runs/settle", "", settle.to_string().as_bytes()).status == 200
    });
    let completed = within(PATIENCE, || {
        let (read, _) = ran(&at, &[&["runs", "read", &run][..], &asked].concat(), &[]);
        read["result"]["run"]["status"] == "completed"
    });

    let (cut, _) = ran(&at, &[&["runs", "wait", &run][..], &asked].concat(), &[]);
    let (out, out_exit) = ran(
        &at,
        &[&["runs", "wait", &run, "--out", "record.json"][..], &asked].concat(),
        &[],
    );

    assert!(taken && completed);
    assert_eq!(cut["result_cut"], true, "{cut}");
    let part = &cut["result"];
    assert_eq!(
        (&part["run"]["run"], &part["run"]["status"]),
        (&json!(run), &json!("completed"))
    );
    assert!(
        part["counts"]
            .as_object()
            .is_some_and(|counts| !counts.is_empty())
    );
    assert!(!part.to_string().contains("nnnnnnnnnn"));
    assert!(is_read_result(part), "{part}");
    assert_eq!(
        (out_exit, &out["untrusted"]),
        (Some(0), &json!(true)),
        "{out}"
    );
    let whole = std::fs::read(at.join("record.json")).unwrap();
    assert!(is_read_result(&serde_json::from_slice(&whole).unwrap()));
    assert!(String::from_utf8_lossy(&whole).contains(&"n".repeat(10_000)));
    assert_eq!(out["result"]["bytes"], json!(whole.len()));
    for line in [&cut, &out] {
        assert!(
            commands(line).contains(&"kinegraph describe runs wait".to_owned()),
            "{line}"
        );
    }
}
