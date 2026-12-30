// SPDX-License-Identifier: Apache-2.0
//! The tests of the workers' programs: started, heard, and ended with their groups.

use std::future::poll_fn;
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::task::Poll;
use std::time::Duration;

use cli_project::Project;
use nix::sys::signal::{Signal, kill};
use nix::unistd::Pid;
use output::SaidStream;
use tokio::time::{sleep, timeout};

use super::{GRACE, Heard, Programs, Room};
use crate::lines::Line;

/// How long a test waits for what a program does before it fails.
const PATIENCE: Duration = Duration::from_secs(30);

/// Returns the project of a folder of the test `name`'s own, whose workers' programs are the shell scripts `scripts`, in their order.
fn project(name: &str, scripts: &[&str]) -> Project {
    let folder: PathBuf = [
        env!("CARGO_MANIFEST_DIR"),
        "..",
        "..",
        "..",
        "target",
        "tmp",
    ]
    .iter()
    .collect::<PathBuf>()
    .join(format!("kinegraph-cli-dev-{name}"));
    if folder.exists() {
        std::fs::remove_dir_all(&folder).unwrap();
    }
    std::fs::create_dir_all(&folder).unwrap();
    let mut text = "project = 1\n".to_owned();
    for (at, script) in scripts.iter().enumerate() {
        let file = folder.join(format!("{at}.sh"));
        std::fs::write(&file, script).unwrap();
        let command = serde_json::json!(["/bin/sh", file]);
        text = format!("{text}\n[[workers]]\ncommand = {command}\n");
    }
    std::fs::write(folder.join("kinegraph.toml"), text).unwrap();
    cli_project::project(&std::fs::canonicalize(&folder).unwrap()).unwrap()
}

/// Returns a runtime of the program's kind: one thread, with its time and its processes.
fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}

/// Returns the next thing that `programs` heard, with room for every line.
async fn next(programs: &mut Programs) -> Heard {
    let heard = poll_fn(|context| programs.poll_heard(context, Room::Free));
    timeout(PATIENCE, heard).await.unwrap()
}

/// Programs that a test started, each ended outright by its process id as the test ends, whether it passed or failed.
struct Started(Vec<Pid>);

impl Drop for Started {
    fn drop(&mut self) {
        for id in &self.0 {
            let _ = kill(*id, Signal::SIGKILL);
        }
    }
}

/// Returns the process id that a program wrote as its line.
fn id_of(heard: &Heard) -> Pid {
    let Heard::Said {
        line,
        worker: _,
        stream: _,
    } = heard
    else {
        panic!("the program wrote no number: {heard:?}");
    };
    Pid::from_raw(String::from_utf8_lossy(&line.bytes).parse().unwrap())
}

/// Waits until no program has the process id `id`.
async fn gone(id: Pid) {
    let gone = async {
        while kill(id, None).is_ok() {
            sleep(Duration::from_millis(10)).await;
        }
    };
    timeout(PATIENCE, gone).await.unwrap();
}

/// Returns what `programs` heard until none of them is left, with room for every line.
async fn until_none(programs: &mut Programs) -> Vec<Heard> {
    let mut heard = Vec::new();
    let left = poll_fn(|context| {
        loop {
            match programs.poll_heard(context, Room::Free) {
                Poll::Ready(one) => heard.push(one),
                Poll::Pending if programs.count() == 0 => return Poll::Ready(()),
                Poll::Pending => return Poll::Pending,
            }
        }
    });
    timeout(PATIENCE, left).await.unwrap();
    heard
}

/// Returns a line of `text`, whole.
fn line(text: &str) -> Line {
    Line {
        bytes: text.as_bytes().to_vec(),
        past: false,
    }
}

/// A program that ends by itself is heard: each line that it wrote, on either stream, the last with no line feed among them, and then its end, with its status.
///
/// Scenario: a worker's program writes `a` and a line feed on its standard output, `b` with none on its standard error, and ends with status 4.
///
/// Expected behavior:
/// - the first two things heard, in either order, are `b` on `err` and `a` on `out`, of worker 1;
/// - the third is the end of worker 1, with status 4, and the program is dropped.
#[test]
fn a_program_that_ends_by_itself_is_heard_after_its_lines() {
    let project = project("ends", &["printf 'a\\n'; printf 'b' >&2; exit 4\n"]);
    let worker = NonZeroU32::MIN;

    let (mut heard, count) = runtime().block_on(async {
        let mut programs = Programs::default();
        assert!(programs.start(&project, "http://127.0.0.1:1").is_empty());
        let mut heard = vec![next(&mut programs).await, next(&mut programs).await];
        heard.sort_by_key(|heard| format!("{heard:?}"));
        heard.push(next(&mut programs).await);
        (heard, programs.count())
    });

    let ended = heard.pop();
    assert_eq!(
        heard,
        [
            Heard::Said {
                worker,
                stream: SaidStream::Err,
                line: line("b")
            },
            Heard::Said {
                worker,
                stream: SaidStream::Out,
                line: line("a")
            },
        ]
    );
    assert_eq!(
        ended,
        Some(Heard::Ended {
            worker,
            status: Some(4)
        })
    );
    assert_eq!(count, 0);
}

/// Each time that `dev` starts a program to work, the program is told the variables that `dev` is given for it, each over the value that `dev` has of it, and never in place of its server or its space.
///
/// Scenario: `dev` is given `KINEGRAPH_TOLD` as a text that holds a space, `PATH`, which the tests' own process has, as `/told`, `KINEGRAPH_SERVER` as another address than the one at which its server listens, and `KINEGRAPH_SPACE` as `another`; a worker's program writes the four, one on each line, and ends; once it has ended, `dev` starts it again.
///
/// Expected behavior:
/// - at each of the two starts, it writes the text whole, then `/told`, then the address at which `dev`'s server listens, then `dev`.
#[test]
fn a_program_is_told_what_dev_is_given_over_what_dev_has() {
    let script = r#"echo "$KINEGRAPH_TOLD"
echo "$PATH"
echo "$KINEGRAPH_SERVER"
echo "$KINEGRAPH_SPACE"
"#;
    assert!(std::env::var_os("PATH").is_some_and(|path| path != "/told"));
    let project = project("told", &[script]);
    let variables = vec![
        ("KINEGRAPH_TOLD", "a text".into()),
        ("PATH", "/told".into()),
        ("KINEGRAPH_SERVER", "http://127.0.0.1:2".into()),
        ("KINEGRAPH_SPACE", "another".into()),
    ];

    let (first, again) = runtime().block_on(async {
        let mut programs = Programs::telling(variables);
        assert!(programs.start(&project, "http://127.0.0.1:1").is_empty());
        let first = until_none(&mut programs).await;
        assert!(programs.start(&project, "http://127.0.0.1:1").is_empty());
        (first, until_none(&mut programs).await)
    });

    let said = ["a text", "/told", "http://127.0.0.1:1", "dev"].map(|text| Heard::Said {
        worker: NonZeroU32::MIN,
        stream: SaidStream::Out,
        line: line(text),
    });
    assert_eq!(first[..4], said);
    assert_eq!(again[..4], said);
}

/// `dev` asks a program's group to end, and ends the group outright where the program has not ended within its grace: a program that the worker's command started ends with it, and an end that `dev` asked for is not heard.
///
/// Scenario: a worker's program that takes no `SIGTERM` starts a wait of its own, which takes none either, and writes its number; `dev` asks the programs to end, with a grace of 200 milliseconds.
///
/// Expected behavior:
/// - the program is dropped, with nothing heard of its end;
/// - the wait that it started is no longer there.
#[test]
fn a_program_that_does_not_end_is_ended_outright_with_its_group() {
    let project = project(
        "outright",
        &["trap '' TERM\n/bin/sleep 600 &\necho $!\nwait\n"],
    );

    let mut started = Started(Vec::new());
    let (waiting, count) = runtime().block_on(async {
        let mut programs = Programs::default();
        assert!(programs.start(&project, "http://127.0.0.1:1").is_empty());
        let waiting = id_of(&next(&mut programs).await);
        started.0.push(waiting);
        programs.end(Duration::from_millis(200));
        let dropped = poll_fn(|context| match programs.poll_heard(context, Room::Free) {
            Poll::Ready(heard) => panic!("heard {heard:?}"),
            Poll::Pending if programs.count() == 0 => Poll::Ready(()),
            Poll::Pending => Poll::Pending,
        });
        timeout(PATIENCE, dropped).await.unwrap();
        gone(waiting).await;
        (waiting, programs.count())
    });

    assert_eq!(count, 0);
    assert!(kill(waiting, None).is_err());
}

/// What is left of a group whose program ended when `dev` asked it to is ended outright at the end of the grace.
///
/// Scenario: a worker's program starts a program that takes no `SIGTERM` and writes its number, and waits for it; `dev` asks the programs to end, with a grace of 200 milliseconds, and the worker's program ends on `SIGTERM`.
///
/// Expected behavior:
/// - nothing is heard of the end of the worker's program, and it is dropped;
/// - the program that it started no longer runs.
#[test]
fn what_is_left_of_a_group_asked_to_end_is_ended_outright() {
    let project = project(
        "left-asked",
        &["( trap '' TERM; exec /bin/sh -c 'echo $$; exec /bin/sleep 600' ) &\nwait\n"],
    );

    let mut started = Started(Vec::new());
    let (heard, left) = runtime().block_on(async {
        let mut programs = Programs::default();
        assert!(programs.start(&project, "http://127.0.0.1:1").is_empty());
        let left = id_of(&next(&mut programs).await);
        started.0.push(left);
        programs.end(Duration::from_millis(200));
        let heard = until_none(&mut programs).await;
        gone(left).await;
        (heard, left)
    });

    assert_eq!(heard, []);
    assert!(kill(left, None).is_err());
}

/// A program that `dev` lets go of while it holds it has what is left of its group ended outright at once, by whatever road it is let go of, so that no program of the group outlives `dev`.
///
/// Scenario: a worker's program starts a program that takes no `SIGTERM` and writes its number, and waits for it; once the number is heard, the programs are dropped with no ask to end, as an unwind of `dev` drops them.
///
/// Expected behavior:
/// - the program that it started no longer runs.
#[test]
fn what_is_left_of_a_group_that_dev_lets_go_of_is_ended_outright() {
    let project = project(
        "let-go",
        &["( trap '' TERM; exec /bin/sh -c 'echo $$; exec /bin/sleep 600' ) &\nwait\n"],
    );

    let mut started = Started(Vec::new());
    let left = runtime().block_on(async {
        let mut programs = Programs::default();
        assert!(programs.start(&project, "http://127.0.0.1:1").is_empty());
        let left = id_of(&next(&mut programs).await);
        started.0.push(left);
        drop(programs);
        gone(left).await;
        left
    });

    assert!(kill(left, None).is_err());
}

/// What is left of a group whose program ended by itself is asked to end as the program is heard as ended, and what it writes as it ends is heard.
///
/// Scenario: a worker's program starts a program that writes its number, writes `late` when it is asked to end and then ends; once that program has made a mark, the worker's program ends with status 0.
///
/// Expected behavior:
/// - after its number, `late` is heard on `out`, of worker 1, and then the end of worker 1, with status 0, and the program is dropped;
/// - the program that it started no longer runs.
#[test]
fn what_is_left_of_a_group_whose_program_ended_is_asked_to_end() {
    let project = project(
        "left-ended",
        &[concat!(
            "/bin/sh -c 'trap \"echo late; exit 0\" TERM; echo $$; : > trapped; ",
            "n=0; while [ $n -lt 600 ]; do /bin/sleep 0.05; n=$((n+1)); done' 2>/dev/null &\n",
            "while [ ! -e trapped ]; do /bin/sleep 0.01; done\nexit 0\n"
        )],
    );
    let worker = NonZeroU32::MIN;

    let mut started = Started(Vec::new());
    let (heard, left) = runtime().block_on(async {
        let mut programs = Programs::default();
        assert!(programs.start(&project, "http://127.0.0.1:1").is_empty());
        let first = next(&mut programs).await;
        let left = id_of(&first);
        started.0.push(left);
        let mut heard = vec![first];
        heard.extend(until_none(&mut programs).await);
        gone(left).await;
        (heard, left)
    });

    let late = Heard::Said {
        worker,
        stream: SaidStream::Out,
        line: line("late"),
    };
    let ended = Heard::Ended {
        worker,
        status: Some(0),
    };
    assert_eq!(heard[1..], [late, ended]);
    assert!(kill(left, None).is_err());
}

/// A program that the system cannot start is given back with its place, and the others start.
///
/// Scenario: a project's first worker's program is a file that is not there, and its second a shell script that ends at once.
///
/// Expected behavior:
/// - one program is given back as not started, worker 1, with what the system said;
/// - one program runs.
#[test]
fn a_program_that_the_system_cannot_start_is_given_back() {
    let mut project = project("not-started", &["exit 0\n"]);
    let missing = cli_project::Worker {
        program: "/no/such/program".to_owned(),
        arguments: Vec::new(),
    };
    project.workers.insert(0, missing);

    let (not_started, count) = runtime().block_on(async {
        let mut programs = Programs::default();
        let not_started = programs.start(&project, "http://127.0.0.1:1");
        (not_started, programs.count())
    });

    assert_eq!(not_started.len(), 1);
    assert_eq!(not_started[0].worker, NonZeroU32::MIN);
    assert_ne!(not_started[0].said, "");
    assert_eq!(count, 1);
}

/// `dev` waits 10 seconds for a program that it asked to end before it ends it outright (project §5).
///
/// Scenario: the grace is read.
///
/// Expected behavior:
/// - it is 10 seconds.
#[test]
fn the_grace_is_ten_seconds() {
    assert_eq!(GRACE, Duration::from_secs(10));
}
