// SPDX-License-Identifier: Apache-2.0
//! `kinegraph dev`, the order in which it does what it does (project §5, command line §1): it reads the folder before it makes anything, so that a folder with a project file and no document is refused with nothing made for it; it writes `end` once the workers' programs have ended; it stops its server at once after them, so that the server never says that it is not ready and waits for no call; it makes the lock file once more after a change during a making, and no more; it deploys after a change once the programs that ran have ended, and starts the new ones after; and it writes no `heartbeat` before `ready`.
//!
//! Each case runs the built program over a project of its own, and judges what `dev` does by the events that it writes and the marks that its programs leave beside the project's folder, where `dev` looks at nothing. What each leans on beside: the cases of an ending and of a deployment see their order because their program takes longer to end than `dev` takes to end or to deploy; the case of the server's stop asks the server from the signal on, all the while that program takes to end, until nothing listens at its address; the case of a making once more has its program write inside the folder too, so that each making changes it; the case of no `heartbeat` waits twice the heartbeat's bound for an event that does not come; and the case of no document has a project with one worker, where every other project is `developing.rs`'s with a second worker's program, a shell script.

use std::io::{ErrorKind, Read as _, Write as _};
use std::net::{SocketAddr, TcpStream};
use std::path::Path;

use output::HEARTBEAT;
use serde_json::{Value, json};

use crate::developing::{Developing, END, Workers, placed, project};
use crate::ran::add_worker;
use crate::running::{DEVELOPMENT, PATIENCE, got, within};
use crate::shared::folder;

/// Writes `script` beside the folder `refunds` as `second.sh`, and adds it to the project file as the program of a second worker.
fn second(refunds: &Path, script: &str) {
    let path = refunds.parent().unwrap().join("second.sh");
    std::fs::write(&path, script).unwrap();
    add_worker(refunds, &json!(["/bin/sh", path]));
}

/// Returns the shell script of a worker's program that gives its manifests, none, where it is asked for them; and otherwise writes `begun`, or `begun after an end` where the mark at `mark` stands, and waits. Told to end, it takes two seconds more, makes the mark as its last act, and ends. It waits by `wait`, which a signal that it takes ends at once, so that one which comes before its `sleep` has begun is taken too.
fn slow(mark: &Path) -> String {
    format!(
        r#"for word in "$@"; do last=$word; done
if [ "$last" = --manifests ]; then printf '{{"lock":1,"kinds":[]}}\n'; exit 0; fi
trap '/bin/sleep 2; /usr/bin/touch "{mark}"; exit 0' TERM
if [ -e "{mark}" ]; then echo begun after an end; else echo begun; fi
/bin/sleep 600 &
wait $!
"#,
        mark = mark.display()
    )
}

/// Returns the next `said` of the second worker, past any other event.
fn said_by_second(developing: &Developing) -> Value {
    loop {
        let said = developing.until("said").pop().unwrap();
        if said["worker"] == 2 {
            return said;
        }
    }
}

/// Told to end, `dev` ends the workers' programs first, and writes `end` only once they have ended.
///
/// Scenario: once `dev` is ready over a project whose second worker's program, told to end, takes its time and makes a mark outside the folder as its last act, and once that program has said that it began, `dev` is sent `SIGINT`.
///
/// Expected behavior:
/// - `end` is its last event, and it exits 0;
/// - once `end` is read, the mark stands.
#[test]
fn dev_writes_end_once_the_workers_programs_have_ended() {
    let refunds = project("ordered-end", Workers::Refunds);
    let mark = refunds.parent().unwrap().join("ended.mark");
    second(&refunds, &slow(&mark));

    let (developing, _ready) = Developing::ready(&refunds);
    let _begun = said_by_second(&developing);
    let (rest, exit) = developing.told_to_end("INT");
    let marked = mark.exists();

    assert_eq!(
        (rest.last().map(String::as_str), exit),
        (Some(END), Some(0))
    );
    assert!(marked, "`end` came before the worker's program had ended");
}

/// Told to end, `dev` stops its server at once: the server serves on for no time and waits for no call, so it answers as one that is ready until nothing listens at its address, never as one that is told to stop, and drops a call that it has not heard whole (project §5).
///
/// Scenario: once `dev` is ready over a project whose second worker's program, told to end, takes its time, and once that program has said that it began, half a call of `/livez` is sent to `ready`'s `url`, and then `/readyz` is asked, whose answer says that the server has taken the half before it. `dev` is sent `SIGTERM`, and both are done again and again until the address refuses a connection; a call of `/readyz` that the server drops with no answer is no answer. Of the halves, the last that the server has taken is held, so that none is held for as long as the server lets a caller take over a head. Then the rest of the held call is sent, and its connection is read to its end; either may fail, as the server may have dropped it.
///
/// Expected behavior:
/// - `/readyz` is 200 before the signal;
/// - after it, the address comes to refuse a connection, and no answer before that is 503;
/// - `end` is `dev`'s last event, and it exits 0;
/// - the call that was held when the server stopped gets no answer.
#[test]
fn dev_told_to_end_stops_its_server_at_once() {
    let refunds = project("ordered-stop", Workers::Refunds);
    second(
        &refunds,
        &slow(&refunds.parent().unwrap().join("ended.mark")),
    );

    let (mut developing, ready) = Developing::ready(&refunds);
    let _begun = said_by_second(&developing);
    let url = ready["url"].as_str().unwrap();
    let address: SocketAddr = url.strip_prefix("http://").unwrap().parse().unwrap();
    let asked = || {
        let half = TcpStream::connect(address).and_then(|mut half| {
            half.set_read_timeout(Some(PATIENCE))?;
            half.write_all(b"GET /livez HTTP/1.1\r\nhost: he")?;
            Ok(half)
        });
        (half, got(address, "/readyz").map(|answer| answer.status))
    };
    let (half, before) = asked();
    let mut held = half.unwrap();
    developing.signal("TERM");
    let mut after = Vec::new();
    let refused = within(PATIENCE, || {
        let (half, answered) = asked();
        after.extend(answered);
        match (half, answered) {
            (Ok(half), Some(_)) => {
                held = half;
                false
            }
            (Ok(_), None) => false,
            (Err(error), _) => error.kind() == ErrorKind::ConnectionRefused,
        }
    });
    let _sent = held.write_all(b"re\r\n\r\n");
    let mut answer = Vec::new();
    let _read = held.read_to_end(&mut answer);
    let (rest, _logged, exit) = developing.ended();

    assert_eq!(before, Some(200));
    assert!(refused, "the address took connections to the end");
    assert!(!after.contains(&503), "{after:?}");
    assert_eq!(
        (rest.last().map(String::as_str), exit),
        (Some(END), Some(0))
    );
    assert_eq!(String::from_utf8_lossy(&answer), "");
}

/// After a change that comes while `dev` makes the lock file, `dev` makes it once more, and no more, before it goes on.
///
/// Scenario: a project's second worker's program, each time that it is asked for its manifests, adds a line to `asked.txt`, outside the folder, and to `made.txt`, in it, so that each making changes a file of the folder, and gives its manifests, none; asked once two lines stand in `asked.txt`, it adds none and waits until it is ended. `dev` is run over the project.
///
/// Expected behavior:
/// - `dev`'s first event is `ready`, which a third making before it would hold back;
/// - `asked.txt` holds two lines: the program was asked twice before it.
#[test]
fn a_change_during_a_making_makes_the_lock_file_once_more_and_no_more() {
    let refunds = project("ordered-once-more", Workers::Refunds);
    let asked = refunds.parent().unwrap().join("asked.txt");
    std::fs::write(&asked, "").unwrap();
    let script = format!(
        r#"for word in "$@"; do last=$word; done
if [ "$last" = --manifests ]; then
  asks=$(/usr/bin/wc -l < "{asked}")
  if [ $asks -ge 2 ]; then exec /bin/sleep 600; fi
  echo asked >> "{asked}"
  echo asked >> made.txt
  printf '{{"lock":1,"kinds":[]}}\n'
  exit 0
fi
exec /bin/sleep 600
"#,
        asked = asked.display()
    );
    second(&refunds, &script);

    let (_developing, _ready) = Developing::ready(&refunds);
    let lines = std::fs::read_to_string(&asked).unwrap().lines().count();

    assert_eq!(lines, 2);
}

/// After a change that gets all four steps, `dev` ends the programs that ran, then deploys, then starts the workers' programs.
///
/// Scenario: once `dev` is ready over a project whose second worker's program, told to end, takes its time and makes a mark outside the folder as its last act, and writes as its first line whether that mark stands, and once it has said that it began, `code.txt` is written in the folder.
///
/// Expected behavior:
/// - the program's first line is `begun`;
/// - once `deployed` is read, the mark stands;
/// - the second worker's next line, its new program's first, is `begun after an end`: the old one had ended when it began.
#[test]
fn dev_deploys_once_the_programs_that_ran_have_ended() {
    let refunds = project("ordered-deploy", Workers::Refunds);
    let mark = refunds.parent().unwrap().join("ended.mark");
    second(&refunds, &slow(&mark));

    let (developing, _ready) = Developing::ready(&refunds);
    let first = said_by_second(&developing);
    placed(&refunds.join("code.txt"), "x");
    let _deployed = developing.until("deployed");
    let marked = mark.exists();
    let next = said_by_second(&developing);

    assert_eq!(first["text"], "begun");
    assert!(
        marked,
        "`deployed` came before the worker's program had ended"
    );
    assert_eq!(next["text"], json!("begun after an end"));
}

/// Before it has begun, `dev` writes no `heartbeat`, since `ready` is its first event: told to end while it makes the lock file, past the heartbeat's bound, it writes no event at all. The test waits twice the heartbeat's bound for an event that does not come.
///
/// Scenario: a project's second worker's program, asked for its manifests, makes a mark outside the folder and then waits; `dev` is run over the project, and once the mark is there and no event has come for twice the heartbeat's bound, `dev` is sent `SIGTERM`.
///
/// Expected behavior:
/// - no event comes in that time;
/// - it ends with nothing on standard output and on standard error, and exits 0.
#[test]
fn dev_writes_no_heartbeat_before_it_has_begun() {
    let refunds = project("ordered-no-beat", Workers::Refunds);
    let session = refunds.parent().unwrap().to_owned();
    let mark = session.join("asked.mark");
    let script = format!(
        "/usr/bin/touch \"{}\"\nexec /bin/sleep 600\n",
        mark.display()
    );
    second(&refunds, &script);

    let mut developing = Developing::start(&session, &[&["refunds"][..], &DEVELOPMENT].concat());
    assert!(within(PATIENCE, || mark.exists()));
    let early = developing.event_within(HEARTBEAT * 2);
    developing.signal("TERM");
    let (lines, errors, exit) = developing.ended();

    assert_eq!(early, None);
    assert_eq!(
        (lines, errors, exit),
        (Vec::<String>::new(), Vec::new(), Some(0))
    );
}

/// `dev` reads its folder before it makes anything: a folder that holds a project file and no document is refused as `no_file`, with the folder's path, and nothing is made for it. A file whose name does not end as a document's is no document.
///
/// Scenario: a folder holds a project file, whose one worker's program makes a mark outside the folder wherever it is started, and `notes.txt`; `dev` is run in development from that folder, over it.
///
/// Expected behavior:
/// - it writes one line, the refusal `no_file` of `kinegraph dev`, whose `path` is the folder as the system resolves it, and no event; nothing on standard error; and it exits 3, `not_found`;
/// - the folder holds the project file and `notes.txt` alone: no store and no lock file;
/// - the worker's program was never started: the mark is not there.
#[test]
fn a_folder_with_a_project_file_and_no_document_is_refused_before_anything_is_made() {
    let session = folder("ordered-no-document");
    let refunds = session.join("refunds");
    std::fs::create_dir(&refunds).unwrap();
    let refunds = std::fs::canonicalize(refunds).unwrap();
    let mark = session.join("started.mark");
    let script = session.join("marking.sh");
    std::fs::write(&script, format!("/usr/bin/touch \"{}\"\n", mark.display())).unwrap();
    let command = json!(["/bin/sh", script]);
    let project = format!("project = 1\n\n[[workers]]\ncommand = {command}\n");
    std::fs::write(refunds.join("kinegraph.toml"), project).unwrap();
    std::fs::write(refunds.join("notes.txt"), "no document").unwrap();

    let mut developing = Developing::start(&refunds, &DEVELOPMENT);
    let (lines, errors, exit) = developing.ended();

    let line: Value = serde_json::from_str(&lines[0]).unwrap();
    assert_eq!(
        (&line["ok"], &line["command"], &line["error"]["reason"]),
        (&json!(false), &json!("kinegraph dev"), &json!("no_file")),
        "{line}"
    );
    assert_eq!(
        line["error"]["details"]["path"],
        json!(refunds.to_string_lossy())
    );
    assert_eq!((lines.len(), errors, exit), (1, Vec::new(), Some(3)));
    let mut left: Vec<String> = (std::fs::read_dir(&refunds).unwrap())
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    left.sort();
    assert_eq!(left, ["kinegraph.toml", "notes.txt"]);
    assert!(!mark.exists());
}
