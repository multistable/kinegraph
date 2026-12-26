// SPDX-License-Identifier: Apache-2.0
//! `runs wait`, run as its caller runs it against a server that the built program runs, through a relay that tells the test of each connection that the program opens: one line, once the run has ended while it waits.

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
