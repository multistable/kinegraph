// SPDX-License-Identifier: Apache-2.0
//! The tests of `dev` once its server listens, over a stand-in server that ends as a test says: a server that ends with no word of how, a look that cannot read the project's folder, and a folder that is removed while the programs that ran end. Each sets and reads the state that `dev` keeps between its steps, which the crate gives to no caller; nothing listens at the address that `dev` is told, so that a call that it made would be refused.

use std::collections::VecDeque;
use std::fs;
use std::future::{pending, poll_fn};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};
use std::thread::ThreadId;
use std::time::Duration;

use cli_client::Client;
use nix::sys::signal::kill;
use nix::unistd::Pid;
use output::{Event, HEARTBEAT, LeafDescription, NoFile, ProgramRefusal};
use serde_json::{Map, Value};
use tokio::time::{sleep, timeout};

use super::{Again, Dev, Ended, Pass, Server, ServerEnded, Step, Tell, Told, UNSAID};
use crate::events::Making;
use crate::programs::{GRACE, Programs, SPACE};
use crate::record::tests::folder;
use crate::record::{Kept, Record, record};

/// How long a test waits for what a program or `dev` does before it fails.
const PATIENCE: Duration = Duration::from_secs(30);

/// The worker's program of a test's project where the test asks for none of its own: its manifests, none, where it is asked for them, and a wait otherwise.
const WAITS: &str = "for word in \"$@\"; do last=$word; done\n[ \"$last\" = --manifests ] && printf '{\"lock\":1,\"kinds\":[]}\\n' && exit 0\nexec /bin/sleep 600\n";

/// A stand-in for the server that `dev` started: it ends at once as a test says, or well once it is asked to stop.
#[derive(Default)]
struct StandIn {
    /// How it ends at once, where a test said so.
    at_once: Option<ServerEnded>,
    /// Whether `dev` asked it to stop.
    stopped: bool,
    /// What wakes `dev` once it is asked to stop.
    waker: Option<Waker>,
}

impl Server for StandIn {
    fn stop(&mut self, _told: Told) {
        self.stopped = true;
        if let Some(waker) = self.waker.take() {
            waker.wake();
        }
    }

    fn poll_ended(&mut self, context: &mut Context<'_>) -> Poll<ServerEnded> {
        if let Some(ended) = self.at_once.clone() {
            return Poll::Ready(ended);
        }
        if self.stopped {
            return Poll::Ready(ServerEnded::Well);
        }
        self.waker = Some(context.waker().clone());
        Poll::Pending
    }
}

/// The one logger of the tests' process: what `dev`'s log said at `warn` or above, each line with the thread that said it, so that a case reads what was said on its own thread alone.
struct Heard(Mutex<Vec<(ThreadId, String)>>);

/// What [`Heard`] holds.
static HEARD: Heard = Heard(Mutex::new(Vec::new()));

impl log::Log for Heard {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        metadata.level() <= log::Level::Warn
    }

    fn log(&self, record: &log::Record<'_>) {
        if self.enabled(record.metadata()) {
            let line = (std::thread::current().id(), record.args().to_string());
            self.0.lock().unwrap().push(line);
        }
    }

    fn flush(&self) {}
}

/// Installs [`HEARD`] as the logger of the tests' process, where no case has yet, at `warn`.
fn listened() {
    let _installed = log::set_logger(&HEARD);
    log::set_max_level(log::LevelFilter::Warn);
}

/// Returns what `dev`'s log said at `warn` or above on this thread, in its order.
fn said_here() -> Vec<String> {
    let here = std::thread::current().id();
    (HEARD.0.lock().unwrap().iter())
        .filter(|(thread, _)| *thread == here)
        .map(|(_, line)| line.clone())
        .collect()
}

/// Where `dev`'s events go in a test: each is kept, in its order.
#[derive(Default)]
struct Taken(Arc<Mutex<Vec<Event>>>);

impl Tell for Taken {
    fn handing(&mut self, event: Event) -> Box<dyn FnOnce() -> bool + Send> {
        let taken = Arc::clone(&self.0);
        Box::new(move || {
            taken.lock().unwrap().push(event);
            true
        })
    }
}

/// Returns the project's folder `refunds` in `session`, whose one worker's program is the shell script `script`, which stands beside it as `worker.sh`.
fn project(session: &Path, script: &str) -> PathBuf {
    let refunds = session.join("refunds");
    fs::create_dir(&refunds).unwrap();
    let file = session.join("worker.sh");
    fs::write(&file, script).unwrap();
    let command = serde_json::json!(["/bin/sh", file]);
    let text = format!("project = 1\n\n[[workers]]\ncommand = {command}\n");
    fs::write(refunds.join("kinegraph.toml"), text).unwrap();
    refunds
}

/// Returns an address of `127.0.0.1` at which nothing listens: a port that the system gave and that is closed again.
fn nowhere() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    format!("http://{}", listener.local_addr().unwrap())
}

/// Returns a runtime of the program's kind: one thread, with its time and its processes.
fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}

/// Returns `dev` over `folder` as `served` makes it, its server `server` and its events to `taken`, told an address at which nothing listens; it is not told to end. It is made on a runtime.
fn dev<'d>(
    folder: &Path,
    server: StandIn,
    taken: &'d mut Taken,
    description: &'d LeafDescription,
    args: &'d Map<String, Value>,
) -> Dev<'d, StandIn, Taken> {
    let url = nowhere();
    Dev {
        making: Making { description, args },
        folder: folder.to_owned(),
        kept: Kept::default(),
        client: Rc::new(Client::own(&url, SPACE.parse().unwrap()).unwrap()),
        url,
        tell: taken,
        server,
        server_ended: None,
        told: Some(Box::pin(pending())),
        watched: crate::watched::watched(folder).unwrap(),
        woken: false,
        baseline: Record::default(),
        programs: Programs::default(),
        started_lock: None,
        answered_other: false,
        begun: false,
        step: Step::Idle,
        pass: Pass::default(),
        queue: VecDeque::new(),
        handing: None,
        beat: Box::pin(sleep(HEARTBEAT)),
        finishing: None,
    }
}

/// Returns `dev`'s description.
fn description() -> LeafDescription {
    LeafDescription::new(crate::described(&[])).unwrap()
}

/// Starts the workers' programs of the project in `dev`'s folder, as a pass does, once `dev` has begun, and returns the process id that the one program writes to `id`, once it has.
async fn started(dev: &mut Dev<'_, StandIn, Taken>, id: &Path) -> Pid {
    dev.begun = true;
    let project = cli_project::project(&dev.folder).unwrap();
    let url = dev.url.clone();
    assert!(dev.programs.start(&project, &url).is_empty());
    let written = async {
        while !id.exists() || fs::read_to_string(id).unwrap().trim().is_empty() {
            sleep(Duration::from_millis(10)).await;
        }
    };
    timeout(PATIENCE, written).await.unwrap();
    Pid::from_raw(fs::read_to_string(id).unwrap().trim().parse().unwrap())
}

/// Gives `folder` the permissions `mode`, and returns whether the system then refuses the test a list of it: it does not where the test runs as root, which no permission holds.
fn made_unlistable(folder: &Path, mode: u32) -> bool {
    fs::set_permissions(folder, fs::Permissions::from_mode(mode)).unwrap();
    fs::read_dir(folder).is_err()
}

/// Gives `folder` back the permissions of a folder that its owner may list, so that the next run of the test can remove it.
fn made_listable(folder: &Path) {
    fs::set_permissions(folder, fs::Permissions::from_mode(0o755)).unwrap();
}

/// Where its server ends with no word of how after `dev` has begun, `dev` ends the workers' programs, and then ends as a fault that no reason names: it writes no `end`, since none names what ended it.
///
/// Scenario: `dev` has begun over a project whose worker's program writes its process id beside the project's folder and waits; once it has, `dev`'s stand-in server ends with no word.
///
/// Expected behavior:
/// - `dev` ends as the fault that its server said nothing of how it ended, and not with `end`;
/// - it told no event;
/// - the worker's program, by its process id, no longer runs.
#[test]
fn a_server_that_ended_with_no_word_ends_dev_as_a_fault() {
    let session = folder("served-unsaid");
    let id = session.join("worker.id");
    let refunds = project(
        &session,
        &format!("echo $$ > {}\nexec /bin/sleep 600\n", id.display()),
    );
    let (description, args, mut taken) = (description(), Map::new(), Taken::default());

    let (ended, program) = runtime().block_on(async {
        let mut dev = dev(
            &refunds,
            StandIn::default(),
            &mut taken,
            &description,
            &args,
        );
        let program = started(&mut dev, &id).await;
        dev.server.at_once = Some(ServerEnded::Unsaid);
        let ended = timeout(PATIENCE, poll_fn(|context| dev.poll(context))).await;
        (ended.unwrap(), program)
    });

    assert_eq!(ended, Ended::Failed(UNSAID.to_owned()));
    assert_eq!(taken.0.lock().unwrap().as_slice(), &[]);
    assert!(kill(program, None).is_err());
}

/// A look that cannot read the project's folder begins no pass: `dev` judges no change by it, and keeps how the files stood.
///
/// Scenario: `dev` holds how a project's folder stands; `notes.txt` is written in it, and it is made a folder that its owner may write and enter but not list; then word comes, and `dev` takes its next step.
///
/// Expected behavior:
/// - where the system holds the test to the folder's permissions: `dev` is at no step of a pass, how the files stood is kept, and it is not ending;
/// - where it does not, as it holds root to none: the look reads the folder, and the change begins a pass at its making of the lock file.
#[test]
fn a_look_that_cannot_read_the_folder_begins_no_pass() {
    let session = folder("served-unread-look");
    let refunds = project(&session, WAITS);
    let (description, args, mut taken) = (description(), Map::new(), Taken::default());

    let (held, step, kept, ending) = runtime().block_on(async {
        let mut dev = dev(
            &refunds,
            StandIn::default(),
            &mut taken,
            &description,
            &args,
        );
        let before = record(&refunds, &Kept::default()).unwrap();
        dev.baseline = before.clone();
        fs::write(refunds.join("notes.txt"), "notes").unwrap();
        let held = made_unlistable(&refunds, 0o300);
        dev.woken = true;
        let _moved = dev.poll_step(&mut Context::from_waker(Waker::noop()));
        made_listable(&refunds);
        let step = match &dev.step {
            Step::Idle => "idle",
            Step::Making {
                work: _,
                patience: _,
                again: _,
            } => "making",
            Step::Checking { work: _ }
            | Step::Planning { call: _ }
            | Step::Ending
            | Step::Deploying { call: _ } => "another",
        };
        (held, step, dev.baseline == before, dev.finishing.is_some())
    });

    if held {
        assert_eq!((step, kept, ending), ("idle", true, false));
    } else {
        assert_eq!((step, kept, ending), ("making", false, false));
    }
}

/// A first look that cannot read the project's folder is no look, as any other is: `dev` says so in its log and begins its first pass, knowing nothing of how the files stood, so that the pass's steps refuse the folder as their leaves do.
///
/// Scenario: a project's folder is made a folder that its owner may write and enter but not list; then `dev` begins its first pass.
///
/// Expected behavior:
/// - it is at its making of the lock file, and is not ending;
/// - where the system holds the test to the folder's permissions: how the files stood holds no file, and `dev`'s log says, at `warn`, that it cannot read the project's folder, for `permission_denied`;
/// - where it does not, as it holds root to none: how the files stood holds the project file, and the log says nothing.
#[test]
fn a_first_look_that_cannot_read_the_folder_begins_the_first_pass_knowing_nothing() {
    let session = folder("served-unread-first");
    let refunds = project(&session, WAITS);
    let (description, args, mut taken) = (description(), Map::new(), Taken::default());
    listened();

    let (held, making, ending, nothing_known) = runtime().block_on(async {
        let mut dev = dev(
            &refunds,
            StandIn::default(),
            &mut taken,
            &description,
            &args,
        );
        let held = made_unlistable(&refunds, 0o300);
        dev.begin();
        made_listable(&refunds);
        let making = matches!(
            dev.step,
            Step::Making {
                work: _,
                patience: _,
                again: _
            }
        );
        let nothing_known = dev.baseline == Record::default();
        (held, making, dev.finishing.is_some(), nothing_known)
    });
    let said = said_here();

    assert_eq!((making, ending), (true, false));
    if held {
        assert_eq!(
            (nothing_known, said),
            (
                true,
                vec!["cannot read the project's folder: permission_denied".to_owned()]
            )
        );
    } else {
        assert_eq!((nothing_known, said), (false, Vec::<String>::new()));
    }
}

/// Before it deploys, once the programs that ran have ended, `dev` looks at the folder once more: where the folder was removed while they ended, it asks for no deployment, and ends as it does when it is told to, with `no_file` of the folder (project §5).
///
/// Scenario: `dev` has begun over a project whose worker's program, asked to end, removes the project's folder and then ends; a pass of all four has had `dev` end the programs that ran, after a plan, and `dev` goes on from there.
///
/// Expected behavior:
/// - `dev` ends with `end`, which holds `no_file` of the folder;
/// - it told no event: a deployment that it asked for would have been refused at the address, at which nothing listens, and told as `refused`;
/// - its server was asked to stop, and the worker's program, by its process id, no longer runs.
#[test]
fn a_folder_removed_while_the_programs_end_is_not_deployed() {
    let session = folder("served-removed-ending");
    let id = session.join("worker.id");
    let refunds = session.join("refunds");
    let script = format!(
        "trap 'rm -rf {refunds}; exit 0' TERM\necho $$ > {id}\n/bin/sleep 600 &\nwait $!\n",
        refunds = refunds.display(),
        id = id.display()
    );
    let refunds = project(&session, &script);
    let (description, args, mut taken) = (description(), Map::new(), Taken::default());

    let (ended, stopped, program) = runtime().block_on(async {
        let mut dev = dev(
            &refunds,
            StandIn::default(),
            &mut taken,
            &description,
            &args,
        );
        let program = started(&mut dev, &id).await;
        dev.pass = Pass {
            all: true,
            body: Some(Map::new()),
            ended: true,
            ..Pass::default()
        };
        dev.programs.end(GRACE);
        dev.step = Step::Ending;
        let ended = timeout(PATIENCE, poll_fn(|context| dev.poll(context))).await;
        (ended.unwrap(), dev.server.stopped, program)
    });

    let no_file = ProgramRefusal::NoFile(NoFile {
        path: cli_runtime::cut_path(&refunds),
    });
    assert_eq!(ended, Ended::End(Err(no_file)));
    assert_eq!(taken.0.lock().unwrap().as_slice(), &[]);
    assert!(stopped);
    assert!(kill(program, None).is_err());
}

/// After a making, a look that cannot read the folder judges no change: the making counts, and is not made once more.
///
/// Scenario: a pass after a change is at its first making of the lock file, which gave a refusal; the project's folder is made a folder that its owner may write and enter but not list; then `dev` takes its next step.
///
/// Expected behavior:
/// - the pass ends with the making's refusal, told as `refused`, and `dev` will look again, at no step of a pass.
#[test]
fn a_look_that_cannot_read_the_folder_after_a_making_lets_the_making_count() {
    let session = folder("served-unread-made");
    let refunds = project(&session, WAITS);
    let (description, args, mut taken) = (description(), Map::new(), Taken::default());

    let (told, woken, idle) = runtime().block_on(async {
        let mut dev = dev(
            &refunds,
            StandIn::default(),
            &mut taken,
            &description,
            &args,
        );
        dev.baseline = record(&refunds, &Kept::default()).unwrap();
        dev.pass = Pass {
            all: true,
            ..Pass::default()
        };
        let refusal = ProgramRefusal::NoFile(NoFile {
            path: "kinegraph.toml".to_owned(),
        });
        let work =
            tokio::task::spawn_blocking(move || -> Result<cli_graphs::Made, _> { Err(refusal) });
        while !work.is_finished() {
            sleep(Duration::from_millis(1)).await;
        }
        let patience = Arc::new(cli_graphs::patience());
        let again = Again::First;
        dev.step = Step::Making {
            work,
            patience,
            again,
        };
        let _held = made_unlistable(&refunds, 0o300);
        let _moved = dev.poll_step(&mut Context::from_waker(Waker::noop()));
        made_listable(&refunds);
        let told: Vec<bool> = (dev.queue.iter())
            .map(|event| matches!(event, Event::Refused(_)))
            .collect();
        (told, dev.woken, matches!(dev.step, Step::Idle))
    });

    assert_eq!((told, woken, idle), (vec![true], true, true));
}

/// Once the programs that ran have ended, a look that cannot read the folder judges no change: `dev` asks for the deployment.
///
/// Scenario: `dev` has begun, and a pass of all four has had it end the programs that ran, after a plan; they have ended; the project's folder is made a folder that its owner may write and enter but not list; then `dev` goes on, until it tells an event.
///
/// Expected behavior:
/// - it tells `refused`: the deployment that it asked for, refused at the address, at which nothing listens.
#[test]
fn a_look_that_cannot_read_the_folder_before_a_deployment_lets_it_deploy() {
    let session = folder("served-unread-ending");
    let refunds = project(&session, WAITS);
    let (description, args, mut taken) = (description(), Map::new(), Taken::default());
    let events = Arc::clone(&taken.0);

    runtime().block_on(async {
        let mut dev = dev(
            &refunds,
            StandIn::default(),
            &mut taken,
            &description,
            &args,
        );
        dev.begun = true;
        dev.pass = Pass {
            all: true,
            body: Some(Map::new()),
            ended: true,
            ..Pass::default()
        };
        dev.step = Step::Ending;
        let _held = made_unlistable(&refunds, 0o300);
        let told = poll_fn(|context| {
            let _going = dev.poll(context);
            if events.lock().unwrap().is_empty() {
                Poll::Pending
            } else {
                Poll::Ready(())
            }
        });
        let told = timeout(PATIENCE, told).await;
        made_listable(&refunds);
        told.unwrap();
    });

    let refused: Vec<bool> = (events.lock().unwrap().iter())
        .map(|event| matches!(event, Event::Refused(_)))
        .collect();
    assert_eq!(refused, [true]);
}
