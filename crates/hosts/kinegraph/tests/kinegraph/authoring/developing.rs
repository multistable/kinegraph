// SPDX-License-Identifier: Apache-2.0
//! `kinegraph dev`, the built program run over a project's folder as an author runs it while they work: what it refuses before it begins, its first pass, and how it ends; its workers' programs are `workers_programs`'s, and how its making of the lock file ends it `making_the_lock`'s.
//!
//! A project here holds the document of the workflow `refunds` and a project file whose first worker's program is the example `refunds_worker`, which carries the document's kind, and, where a test asks for it, a second, a shell script, which writes one line on each of its streams and then waits, and which gives no manifests where the folder holds `broken.flag`. Each test waits for what `dev` writes for no longer than [`PATIENCE`], and fails past it: a wait that ends in time ends as soon as what it waits for comes.

use std::io::{BufRead as _, BufReader, Read as _};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use serde_json::{Value, json};

use crate::built::example;
use crate::logged::logged;
use crate::ran::add_worker;
use crate::running::{DEVELOPMENT, PATIENCE, within};
use crate::shared::folder;

/// The shell script of the second worker's program: its manifests, none, where it is asked for them and the folder holds no `broken.flag`; otherwise a line of 20,000 characters where the folder holds `long.flag`, a line on each stream, the first with what its variables tell it of its server, its space and a credential, and the folder that it was started in, then a wait as long as a test, in a program of its own.
const SAYING: &str = r#"for word in "$@"; do last=$word; done
if [ "$last" = --manifests ]; then
  if [ -e broken.flag ]; then exit 3; fi
  printf '{"lock":1,"kinds":[]}\n'
  exit 0
fi
echo $$ > .saying.id
if [ -e long.flag ]; then printf '%20000s\n' long; fi
printf 'to out %s %s %s %s %s\n' "$KINEGRAPH_SERVER" "$KINEGRAPH_SPACE" "${KINEGRAPH_CREDENTIAL-none}" "${KINEGRAPH_CREDENTIAL_FILE-none}" "$PWD"
printf 'to err\n' >&2
/bin/sleep 600
"#;

/// A document of the workflow `refunds`, which [`project`] writes: a start, then a refund by the kind `refunds.refund@1`, which the example `refunds_worker` carries.
pub(crate) const DOCUMENT: &str = r#"{
  "kinegraph": 1,
  "name": "refunds",
  "description": "Refund an order.",
  "input_schema": {
    "type": "object",
    "properties": {"order_id": {"type": "string"}},
    "required": ["order_id"]
  },
  "nodes": [
    {"id": "start", "kind": "on_start@1"},
    {"id": "refund", "kind": "refunds.refund@1", "with": {"order_id": {"$expr": "input.order_id"}}}
  ],
  "edges": [{"from": "start", "to": "refund"}],
  "output": {"refund_id": {"$expr": "steps.refund.output.refund_id"}}
}
"#;

/// The end of `dev` told to end.
pub(crate) const END: &str = r#"{"event":"end","ok":true,"untrusted":true,"next_actions":[]}"#;

/// The workers' programs of a test's project.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Workers {
    /// `refunds_worker` alone.
    Refunds,
    /// `refunds_worker`, then the shell script [`SAYING`].
    Saying,
}

/// Returns the folder `refunds` of a folder of the test `name`'s own, with the document of `refunds` and a project file of `workers`.
pub(crate) fn project(name: &str, workers: Workers) -> PathBuf {
    let session = folder(name);
    let refunds = session.join("refunds");
    std::fs::create_dir(&refunds).unwrap();
    let mut commands = vec![json!([example("refunds_worker", "kinegraph")])];
    if workers == Workers::Saying {
        let script = session.join("saying.sh");
        std::fs::write(&script, SAYING).unwrap();
        commands.push(json!(["/bin/sh", script]));
    }
    let mut text = "project = 1\n".to_owned();
    for command in commands {
        text = format!("{text}\n[[workers]]\ncommand = {command}\n");
    }
    std::fs::write(refunds.join("kinegraph.toml"), text).unwrap();
    std::fs::write(refunds.join("refunds.workflow.json"), DOCUMENT).unwrap();
    std::fs::canonicalize(refunds).unwrap()
}

/// Puts `text` in the file at `path` whole, in one change: written under a name that opens with a dot, which `dev`'s record leaves out, then moved to `path`, so that no look finds it half written.
///
/// Every write under a folder that a running `dev` serves goes through here, whatever the file is: written in place, a file is first empty, and `dev` may look then and answer the write with one pass more (project §5). A write before `dev` is started is made as any other. Where a test makes two changes one after the other and holds the events of one pass, the first alone starts no pass, or the test waits for `dev`'s answer to it before it makes the second.
pub(crate) fn placed(path: &Path, text: &str) {
    let name = path.file_name().unwrap().to_string_lossy();
    let part = path.with_file_name(format!(".{name}.part"));
    std::fs::write(&part, text).unwrap();
    std::fs::rename(&part, path).unwrap();
}

/// Returns whether a program has the process id written in the file `id`, as a signal of none finds it.
pub(crate) fn alive(id: &Path) -> bool {
    let id = std::fs::read_to_string(id).unwrap();
    alive_id(id.trim())
}

/// Returns whether a program has the process id `id`, as a signal of none finds it.
pub(crate) fn alive_id(id: &str) -> bool {
    Command::new("/bin/kill")
        .args(["-0", id])
        .stderr(Stdio::null())
        .status()
        .unwrap()
        .success()
}

/// Returns whether a program runs whose command names `script`, as `ps` lists it.
pub(crate) fn runs(script: &Path) -> bool {
    let listed = Command::new("/bin/ps")
        .args(["-ax", "-o", "command"])
        .output()
        .unwrap();
    String::from_utf8_lossy(&listed.stdout).contains(&*script.to_string_lossy())
}

/// `kinegraph dev`, as the built program runs it.
pub(crate) struct Developing {
    /// The program's process.
    child: Child,
    /// The lines of its standard output, as they come, until it closes.
    lines: Receiver<String>,
}

impl Developing {
    /// Runs `kinegraph dev` followed by `words`, with no variable, from the folder `at`.
    pub(crate) fn start(at: &Path, words: &[&str]) -> Self {
        Self::start_with(at, words, &[])
    }

    /// Runs `kinegraph dev` followed by `words`, with the variables `variables` alone, from the folder `at`.
    pub(crate) fn start_with(at: &Path, words: &[&str], variables: &[(&str, &str)]) -> Self {
        let mut command = Command::new(env!("CARGO_BIN_EXE_kinegraph"));
        command.arg("dev").args(words);
        Self::spawned(command, at, variables)
    }

    /// Runs `written`, an invocation of `kinegraph dev` as a next action writes it, by `sh`, which the program then stands in place of, with the variables `variables` alone, from the folder `at`, and returns it with its `ready`.
    pub(crate) fn written(at: &Path, written: &str, variables: &[(&str, &str)]) -> (Self, Value) {
        let mut command = Command::new("/bin/sh");
        command.arg("-c").arg(format!("exec {written}"));
        Self::spawned(command, at, variables).readied()
    }

    /// Starts `command` with the variables `variables` alone, from the folder `at`, its standard output read line by line as it comes.
    fn spawned(mut command: Command, at: &Path, variables: &[(&str, &str)]) -> Self {
        let mut child = command
            .env_clear()
            .envs(variables.iter().copied())
            .current_dir(at)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let out = BufReader::new(child.stdout.take().unwrap());
        let (tell, lines) = channel();
        std::thread::spawn(move || {
            for line in out.lines().map_while(Result::ok) {
                if tell.send(line).is_err() {
                    break;
                }
            }
        });
        Self { child, lines }
    }

    /// Runs `kinegraph dev` over `refunds`, a project's folder, on a port of `127.0.0.1` that the system chooses, from the folder above it, and returns it with its `ready`.
    pub(crate) fn ready(refunds: &Path) -> (Self, Value) {
        Self::ready_with(refunds, &[])
    }

    /// Runs `kinegraph dev` over `refunds` as [`Developing::ready`] does, with the variables `variables` alone.
    pub(crate) fn ready_with(refunds: &Path, variables: &[(&str, &str)]) -> (Self, Value) {
        let words = [&["refunds"][..], &DEVELOPMENT].concat();
        Self::start_with(refunds.parent().unwrap(), &words, variables).readied()
    }

    /// Returns it with its first event, which is `ready`.
    fn readied(self) -> (Self, Value) {
        let ready = self.event();
        assert_eq!(
            (&ready["event"], &ready["command"], &ready["untrusted"]),
            (&json!("ready"), &json!("kinegraph dev"), &json!(true)),
            "{ready}"
        );
        (self, ready)
    }

    /// Returns the process id of each program that runs under it, the workers' programs that it started and theirs, as `ps` lists them.
    pub(crate) fn programs(&self) -> Vec<String> {
        let listed = Command::new("/bin/ps")
            .args(["-ax", "-o", "pid=,ppid="])
            .output()
            .unwrap();
        let pairs: Vec<(String, String)> = (String::from_utf8_lossy(&listed.stdout).lines())
            .filter_map(|line| {
                let mut words = line.split_whitespace().map(str::to_owned);
                Some((words.next()?, words.next()?))
            })
            .collect();
        let mut found = vec![self.child.id().to_string()];
        let mut looked = 0;
        while let Some(parent) = found.get(looked).cloned() {
            found.extend(
                (pairs.iter())
                    .filter(|(_, of)| *of == parent)
                    .map(|(id, _)| id.clone()),
            );
            looked += 1;
        }
        found.split_off(1)
    }

    /// Returns the next event, which comes within [`PATIENCE`].
    pub(crate) fn event(&self) -> Value {
        self.event_within(PATIENCE).unwrap()
    }

    /// Returns the next event, where one comes within `time`.
    pub(crate) fn event_within(&self, time: Duration) -> Option<Value> {
        let line = self.lines.recv_timeout(time).ok()?;
        Some(serde_json::from_str(&line).unwrap())
    }

    /// Returns the events up to the first that `last` names, that one among them; fails at a `heartbeat`, which says that nothing came for 15 seconds.
    pub(crate) fn until(&self, last: &str) -> Vec<Value> {
        let mut events = Vec::new();
        while events
            .last()
            .is_none_or(|event: &Value| event["event"] != last)
        {
            let event = self.event();
            assert_ne!(
                event["event"], "heartbeat",
                "{last} did not come: {events:?}"
            );
            events.push(event);
        }
        events
    }

    /// Returns the events up to the first that `done` takes, that one among them, and none of the `heartbeat`s before it: it passes by `beats` of them, and fails at the one after, so that it waits for as long as `beats` times 15 seconds in which `dev` wrote nothing. A wait for what comes at once is [`Developing::until`]'s, which is right to fail at the first `heartbeat`; this one is for what may take longer than one, as a deployment of 200 documents may.
    pub(crate) fn until_within(&self, done: impl Fn(&Value) -> bool, beats: usize) -> Vec<Value> {
        let (mut events, mut passed) = (Vec::new(), 0);
        while events.last().is_none_or(|event| !done(event)) {
            let event = self.event();
            if event["event"] == "heartbeat" {
                passed += 1;
                assert!(
                    passed <= beats,
                    "it did not come within {beats} heartbeats: {events:?}"
                );
            } else {
                events.push(event);
            }
        }
        events
    }

    /// Sends the program the signal `name`, as `kill -<name>` does.
    pub(crate) fn signal(&self, name: &str) {
        let sent = Command::new("/bin/kill")
            .arg(format!("-{name}"))
            .arg(self.child.id().to_string())
            .status()
            .unwrap();
        assert!(sent.success());
    }

    /// Returns, once the program has ended within [`PATIENCE`], the rest of its standard output, the level and the text of each line of its log on standard error, and its exit.
    pub(crate) fn ended(&mut self) -> (Vec<String>, Vec<(String, String)>, Option<i32>) {
        let mut status = None;
        assert!(within(PATIENCE, || {
            status = self.child.try_wait().unwrap();
            status.is_some()
        }));
        let mut errors = String::new();
        let mut stream = self.child.stderr.take().unwrap();
        stream.read_to_string(&mut errors).unwrap();
        (
            self.lines.iter().collect(),
            logged(errors.as_bytes()),
            status.and_then(|status| status.code()),
        )
    }

    /// Sends the program the signal `name` and returns, once it has ended as [`Developing::ended`] waits, the rest of its standard output, and its exit: a `heartbeat` before the last line, which a `dev` that has written nothing for 15 seconds writes at any moment, its ending among them, is left out, and the last line is given as it is.
    pub(crate) fn told_to_end(mut self, name: &str) -> (Vec<String>, Option<i32>) {
        self.signal(name);
        let (rest, _errors, exit) = self.ended();
        let Some((last, before)) = rest.split_last() else {
            return (rest, exit);
        };
        let beat =
            |line: &&String| serde_json::from_str::<Value>(line).unwrap()["event"] == "heartbeat";
        let mut kept: Vec<String> = before.iter().filter(|line| !beat(line)).cloned().collect();
        kept.push(last.clone());
        (kept, exit)
    }
}

/// A `dev` that a test leaves is told to end, so that it ends the workers' programs that it started; one that has not ended within [`PATIENCE`] is ended outright.
impl Drop for Developing {
    fn drop(&mut self) {
        let _told = Command::new("/bin/kill")
            .args(["-TERM", &self.child.id().to_string()])
            .status();
        if !within(PATIENCE, || {
            self.child.try_wait().is_ok_and(|status| status.is_some())
        }) {
            let _killed = self.child.kill();
        }
        let _waited = self.child.wait();
    }
}

/// `dev` reads its folder before it makes anything: a folder that holds no project file is refused, and no store is made.
///
/// Scenario: `dev` is run in development, from an empty folder, over that folder.
///
/// Expected behavior:
/// - it writes one line, the refusal `no_file`, and nothing on standard error, and exits 3;
/// - the folder holds nothing after it.
#[test]
fn a_folder_that_holds_no_project_is_refused_before_anything_is_made() {
    let empty = folder("developing-no-project");

    let mut developing = Developing::start(&empty, &DEVELOPMENT);
    let (lines, errors, exit) = developing.ended();

    let line: Value = serde_json::from_str(&lines[0]).unwrap();
    assert_eq!(
        (&line["ok"], &line["command"], &line["error"]["reason"]),
        (&json!(false), &json!("kinegraph dev"), &json!("no_file")),
        "{line}"
    );
    assert_eq!((lines.len(), errors, exit), (1, Vec::new(), Some(3)));
    assert_eq!(std::fs::read_dir(&empty).unwrap().count(), 0);
}

/// `dev` serves in development alone: `production` is refused among every setting that does not pass, in one list.
///
/// Scenario: `dev` is run with `--mode production` and `--listen` given a port alone, over a project's folder.
///
/// Expected behavior:
/// - it writes the line of `settings_refused`, which counts 2 and holds `mode` and `listen`, each from the option, `mode` with the words of `dev`;
/// - it exits 6, and its standard error is empty.
#[test]
fn production_is_refused_among_every_setting_that_does_not_pass() {
    let refunds = project("developing-production", Workers::Refunds);

    let mut developing = Developing::start(
        refunds.parent().unwrap(),
        &["refunds", "--mode", "production", "--listen", "5463"],
    );
    let (lines, errors, exit) = developing.ended();

    let line: Value = serde_json::from_str(&lines[0]).unwrap();
    let details = &line["error"]["details"];
    let settings: Vec<(&Value, &Value)> = (details["settings"].as_array().unwrap().iter())
        .map(|refusal| (&refusal["setting"], &refusal["layer"]))
        .collect();
    assert_eq!(line["error"]["reason"], "settings_refused", "{line}");
    assert_eq!(details["count"], 2);
    assert_eq!(
        settings,
        [
            (&json!("mode"), &json!("option")),
            (&json!("listen"), &json!("option"))
        ]
    );
    assert!(
        details["settings"][0]["change"]
            .as_str()
            .unwrap()
            .contains("`dev` serves on this machine alone")
    );
    assert_eq!((errors, exit), (Vec::new(), Some(6)));
}

/// Where the check of its first pass is refused, `dev` does not begin: it writes the line of that refusal, and nothing else.
///
/// Scenario: a project's folder holds, beside `refunds`, a document with no name; `dev` is run over it.
///
/// Expected behavior:
/// - it writes one line, the refusal `document_refused`, which counts the document's findings, and no event;
/// - it exits 6, and its standard error is empty.
#[test]
fn a_first_pass_whose_check_is_refused_is_the_line_of_that_refusal() {
    let refunds = project("developing-refused", Workers::Refunds);
    std::fs::write(refunds.join("broken.workflow.json"), r#"{"kinegraph": 1}"#).unwrap();

    let mut developing = Developing::start(
        refunds.parent().unwrap(),
        &[&["refunds"][..], &DEVELOPMENT].concat(),
    );
    let (lines, errors, exit) = developing.ended();

    let line: Value = serde_json::from_str(&lines[0]).unwrap();
    assert_eq!(
        (&line["ok"], &line["error"]["reason"]),
        (&json!(false), &json!("document_refused")),
        "{line}"
    );
    assert!(line["error"]["details"]["count"].as_u64().unwrap() > 0);
    assert_eq!((lines.len(), errors, exit), (1, Vec::new(), Some(6)));
}

/// Told to end before it has begun, `dev` ends outright the program that it asked for its manifests, stops its server, and writes no event; its exit is 0.
///
/// Scenario: a project's second worker's program, asked for its manifests, makes a mark outside the folder and then waits; once the mark is there, `dev` is sent `SIGTERM`.
///
/// Expected behavior:
/// - it ends, with nothing on standard output and on standard error, and exits 0;
/// - the program that it asked for its manifests no longer runs.
#[test]
fn told_to_end_before_it_has_begun_dev_writes_no_event() {
    let refunds = project("developing-not-begun", Workers::Refunds);
    let session = refunds.parent().unwrap().to_owned();
    let mark = session.join("asked.mark");
    let waiting = session.join("waiting.sh");
    std::fs::write(
        &waiting,
        format!(
            "/usr/bin/touch {}\nwhile :; do /bin/sleep 1; done\n",
            mark.display()
        ),
    )
    .unwrap();
    let file = refunds.join("kinegraph.toml");
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(
        &file,
        format!(
            "{text}\n[[workers]]\ncommand = [\"/bin/sh\", {}]\n",
            json!(waiting)
        ),
    )
    .unwrap();

    let mut developing = Developing::start(&session, &[&["refunds"][..], &DEVELOPMENT].concat());
    assert!(within(PATIENCE, || mark.exists()));
    developing.signal("TERM");
    let (lines, errors, exit) = developing.ended();

    assert_eq!(
        (lines, errors, exit),
        (Vec::<String>::new(), Vec::new(), Some(0))
    );
    assert!(!runs(&waiting));
}

/// Where the project's folder is no longer there, `dev` ends as it does when it is told to, and its `end` holds `no_file` with the folder's path.
///
/// Scenario: once `dev` is ready over a project's folder, the folder is removed.
///
/// Expected behavior:
/// - its last event is `end`, which ended badly with `no_file` of the folder as the system resolves it;
/// - it exits 3.
#[test]
fn a_folder_that_is_no_longer_there_ends_dev_with_no_file() {
    let refunds = project("developing-gone", Workers::Refunds);

    let (mut developing, _ready) = Developing::ready(&refunds);
    std::fs::remove_dir_all(&refunds).unwrap();
    let (rest, _errors, exit) = developing.ended();

    let end: Value = serde_json::from_str(rest.last().unwrap()).unwrap();
    assert_eq!(
        (&end["event"], &end["ok"], &end["error"]["reason"]),
        (&json!("end"), &json!(false), &json!("no_file")),
        "{end}"
    );
    assert_eq!(
        end["error"]["details"]["path"],
        json!(refunds.to_string_lossy())
    );
    assert_eq!(exit, Some(3));
}

/// After a change that comes while `dev` makes the lock file, it makes the lock file once more, and that making alone counts: where the first was refused, `dev` begins.
///
/// Scenario: a project's second worker's program, asked for its manifests the first time, makes a mark outside the folder, waits for a word outside it, and ends with status 3; asked again, it gives none. Once the mark is there, `notes.txt` is written in the folder, and then the word.
///
/// Expected behavior:
/// - `dev`'s first event is `ready`.
#[test]
fn a_change_while_the_lock_file_is_made_makes_it_once_more() {
    let refunds = project("developing-once-more", Workers::Refunds);
    let session = refunds.parent().unwrap().to_owned();
    let (mark, word) = (session.join("first.mark"), session.join("go"));
    let script = format!(
        "if [ ! -e {mark} ]; then\n  /usr/bin/touch {mark}\n  while [ ! -e {word} ]; do /bin/sleep 0.05; done\n  exit 3\nfi\nprintf '{{\"lock\":1,\"kinds\":[]}}\\n'\n",
        mark = mark.display(),
        word = word.display()
    );
    let once = session.join("once.sh");
    std::fs::write(&once, script).unwrap();
    let command = json!(["/bin/sh", once]);
    add_worker(&refunds, &command);

    let words = [&["refunds"][..], &DEVELOPMENT].concat();
    let developing = Developing::start(&session, &words);
    assert!(within(PATIENCE, || mark.exists()));
    placed(&refunds.join("notes.txt"), "x");
    std::fs::write(&word, "").unwrap();
    let first = developing.event();

    assert_eq!(first["event"], "ready", "{first}");
}
