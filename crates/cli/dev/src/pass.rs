// SPDX-License-Identifier: Apache-2.0
//! A pass of the four (project §5): which of them a change asks for, and each step, in its order.
//!
//! A change is judged by how the files stand beside how they stood when `dev` began its latest making of the lock file, or its latest check where it made none. Where every changed file is a document, the lock file is the one beside which `dev` last started the workers' programs, and it has answered no change to another file since, it checks and deploys alone; otherwise it does all four, and it has answered a change to another file until it next starts the workers' programs. Where a change came while it made the lock file, it makes it once more, and that making alone counts; a change that comes later in a pass is answered once the pass is through. Once the programs that ran have ended, it looks at the folder once more before it deploys, and ends where the folder is no longer there. A look that cannot read the folder judges no change, and how the files stood is kept; the first keeps nothing, since nothing is known of how they stood, and the first pass begins all the same.
//!
//! Of the first pass, before `ready`, a refusal is `dev`'s own, and it does not begin; it asks for no plan, since no program runs. After a change, a refusal is an event, `checked` or `refused`, and nothing that is live changes: the programs that ran go on, but where a plan that was no refusal had `dev` end them, and they are started again.

use std::sync::Arc;

use cli_client::Met;
use cli_graphs::CheckedFolder;
use output::{Context as Calls, NoFile, ProgramRefusal, ReloadedEvent};
use serde_json::{Map, Value};
use tokio::task::{JoinError, spawn_blocking};

use std::future::Future as _;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll};

use crate::programs::GRACE;
use crate::ready::readied;
use crate::record::{NoLook, Record, is_document, record};
use crate::served::{Again, Call, Dev, Ended, Pass, Refusal, Server, Step, Tell, Told};

impl<S: Server, T: Tell> Dev<'_, S, T> {
    /// Begins the first pass: all four, from how the files stand now. Where this first look cannot read the folder, the pass begins knowing nothing of how the files stood, so that the first look that reads the folder finds every file new: where that is the look after the making, the lock file is made once more, and where it is a later look, one more pass is made.
    pub(crate) fn begin(&mut self) {
        let now = match self.looked() {
            Ok(now) => now,
            Err(NoLook::Gone) => return,
            Err(NoLook::NotRead(_)) => Record::default(),
        };
        self.baseline = now;
        self.pass = Pass {
            first: true,
            all: true,
            ..Pass::default()
        };
        self.make(Again::First);
    }

    /// Goes on with the step that the pass is at, where it has come to its end; judges how the files stand, where no pass runs and word came. Returns whether it did either.
    ///
    /// The step is taken out of `dev` before its work is polled, and put back only while the work is pending: work that has given what it gives is never held by a step again, so that nothing that goes on from it, `dev`'s end among them, polls it a second time.
    pub(crate) fn poll_step(&mut self, context: &mut Context<'_>) -> bool {
        match std::mem::replace(&mut self.step, Step::Idle) {
            Step::Idle => {
                if !self.woken {
                    return false;
                }
                self.woken = false;
                self.judge();
            }
            Step::Making {
                mut work,
                patience,
                again,
            } => {
                let Poll::Ready(given) = Pin::new(&mut work).poll(context) else {
                    self.step = Step::Making {
                        work,
                        patience,
                        again,
                    };
                    return false;
                };
                self.made(given, again);
            }
            Step::Checking { mut work } => {
                let Poll::Ready(given) = Pin::new(&mut work).poll(context) else {
                    self.step = Step::Checking { work };
                    return false;
                };
                self.checked(given);
            }
            Step::Planning { mut call } => {
                let Poll::Ready(given) = call.as_mut().poll(context) else {
                    self.step = Step::Planning { call };
                    return false;
                };
                self.planned(given);
            }
            Step::Ending => {
                if self.programs.count() > 0 {
                    self.step = Step::Ending;
                    return false;
                }
                if let Err(NoLook::Gone) = self.looked() {
                    return true;
                }
                let body = self.pass.body.take().unwrap_or_default();
                self.step = Step::Deploying {
                    call: self.call("deploy", body),
                };
            }
            Step::Deploying { mut call } => {
                let Poll::Ready(given) = call.as_mut().poll(context) else {
                    self.step = Step::Deploying { call };
                    return false;
                };
                self.deployed(given);
            }
        }
        true
    }

    /// Judges how the files stand beside how they stood, and begins the pass that a change asks for, where one came.
    fn judge(&mut self) {
        let Ok(now) = self.looked() else {
            return;
        };
        let changed = self.baseline.changed(&now);
        if changed.is_empty() {
            return;
        }
        let stands = (self.started_lock.as_ref()).is_some_and(|lock| lock.stands_in(self.folder()));
        let alone = changed.iter().all(|path| is_document(path)) && stands && !self.answered_other;
        self.baseline = now;
        self.pass = Pass {
            all: !alone,
            ..Pass::default()
        };
        if alone {
            self.check();
        } else {
            self.answered_other = true;
            self.make(Again::First);
        }
    }

    /// Makes the lock file, the making of the pass that `again` says, with the time anew.
    fn make(&mut self, again: Again) {
        let patience = Arc::new(cli_graphs::patience());
        let (folder, given) = (self.folder().to_owned(), Arc::clone(&patience));
        let work = spawn_blocking(move || cli_graphs::made(&folder, &given));
        self.step = Step::Making {
            work,
            patience,
            again,
        };
    }

    /// Goes on from what the making gave: makes the lock file once more where a change came during the first making, whatever it gave; and otherwise checks, or ends the pass with the making's refusal.
    fn made(
        &mut self,
        given: Result<Result<cli_graphs::Made, ProgramRefusal>, JoinError>,
        again: Again,
    ) {
        match self.looked() {
            Ok(now) if again == Again::First && !self.baseline.changed(&now).is_empty() => {
                self.baseline = now;
                self.make(Again::Once);
                return;
            }
            Ok(_) | Err(NoLook::NotRead(_)) => {}
            Err(NoLook::Gone) => return,
        }
        match given {
            Ok(Ok(made)) => {
                self.pass.made = Some(made);
                self.check();
            }
            Ok(Err(refusal)) => self.refused(Met::Program(refusal)),
            Err(lost) => self.lost(&lost),
        }
    }

    /// Checks the folder's documents.
    fn check(&mut self) {
        let folder = self.folder().to_owned();
        let work = spawn_blocking(move || cli_graphs::checked_folder(&folder));
        self.step = Step::Checking { work };
    }

    /// Goes on from what the check gave: after a change, says it as `checked`; asks for a plan where the pass does all four, and deploys otherwise; or ends the pass with the check's refusal.
    fn checked(&mut self, given: Result<Result<CheckedFolder, ProgramRefusal>, JoinError>) {
        let checked = match given {
            Ok(Ok(checked)) => checked,
            Ok(Err(ProgramRefusal::DocumentRefused(found))) if !self.pass.first => {
                let event = self.making.found(&found);
                self.tell(event);
                return self.through();
            }
            Ok(Err(refusal)) => return self.refused(Met::Program(refusal)),
            Err(lost) => return self.lost(&lost),
        };
        if !self.pass.first {
            let event = self.making.nothing_found();
            self.tell(event);
        }
        self.pass.started.clone_from(&checked.started);
        let mut body = cli_releases::folder_body(Some(checked));
        body.insert("prune".to_owned(), Value::Bool(true));
        self.step = if self.pass.all && !self.pass.first {
            self.pass.body = Some(body.clone());
            Step::Planning {
                call: self.call("plan", body),
            }
        } else {
            Step::Deploying {
                call: self.call("deploy", body),
            }
        };
    }

    /// Goes on from the plan's reply: ends the programs that run, then deploys; or ends the pass with the plan's refusal.
    fn planned(&mut self, given: Result<Map<String, Value>, Box<Met>>) {
        match given.and_then(cli_releases::planned) {
            Ok(_) => {
                self.programs.end(GRACE);
                self.pass.ended = true;
                self.step = Step::Ending;
            }
            Err(met) => self.refused(*met),
        }
    }

    /// Goes on from the deployment's reply: says it as `deployed`, or as `refused`; then starts the workers' programs, where the pass is the first or ended those that ran; then, of the first pass, `ready` is written before them.
    fn deployed(&mut self, given: Result<Map<String, Value>, Box<Met>>) {
        let number =
            given.and_then(|reply| cli_releases::numbered(&reply).map(|number| (number, reply)));
        match number {
            Ok((number, reply)) if !self.pass.first => {
                let event =
                    self.making
                        .deployed(number, &Value::Object(reply), &self.client.asking());
                self.tell(event);
            }
            Ok(_) => {}
            Err(met) if self.pass.first => return self.refused(*met),
            // A deployment refused after a plan that passed: no test reaches it without a server of its own. The programs that the pass ended are started again below.
            Err(met) => {
                let refused = self.making.refused(&met);
                unnamed(&met);
                self.queue_some(refused);
            }
        }
        if self.pass.first {
            let ready = cli_runtime::ready_event(
                self.making.description,
                readied(&self.url, self.folder(), self.pass.started.as_deref()),
            );
            self.tell(ready);
            self.begun = true;
        }
        if self.pass.first || self.pass.ended {
            self.started();
        }
        self.through();
    }

    /// Starts the workers' programs of the project file that the pass's making read, says each that the system could not start as `worker` and in `dev`'s log, and, after a change, says how many it started as `reloaded`.
    fn started(&mut self) {
        let Some(made) = self.pass.made.take() else {
            return;
        };
        let not_started = self.programs.start(&made.project, &self.url);
        for program in not_started {
            log::warn!(
                "the system did not start worker {}'s program: {}",
                program.worker,
                program.said
            );
            let event = self.making.worker(program.worker, None);
            self.tell(event);
        }
        if !self.pass.first {
            let workers = u32::try_from(self.programs.count()).unwrap_or(u32::MAX);
            let untrusted = self.making.untrusted();
            self.tell(output::Event::Reloaded(ReloadedEvent {
                untrusted,
                workers,
            }));
        }
        self.started_lock = Some(made.lock);
        self.answered_other = false;
    }

    /// Ends the pass with `met`: of the first, `dev` does not begin; after a change, it is said as `refused`.
    fn refused(&mut self, met: Met) {
        if self.pass.first {
            let finish = match met {
                Met::Program(refusal) => Ended::NotBegun(Refusal::Program(refusal)),
                Met::Problem(problem) => Ended::NotBegun(Refusal::Problem(problem)),
                Met::Unnamed(unnamed) => Ended::Failed(unnamed.to_string()),
            };
            return self.finish(finish, Told::Now);
        }
        let refused = self.making.refused(&met);
        unnamed(&met);
        self.queue_some(refused);
        self.through();
    }

    /// Ends the pass whose step was lost, which is a fault of the program's own: of the first, `dev` does not begin; after a change, it is said in `dev`'s log.
    fn lost(&mut self, lost: &JoinError) {
        let how = if lost.is_panic() {
            "it failed"
        } else {
            "it was cancelled"
        };
        let said = format!("a step of dev was lost: {how}");
        if self.pass.first {
            return self.finish(Ended::Failed(said), Told::Now);
        }
        log::error!("{said}");
        self.through();
    }

    /// Puts `event` in the queue, where there is one.
    fn queue_some(&mut self, event: Option<output::Event>) {
        if let Some(event) = event {
            self.tell(event);
        }
    }

    /// Ends the pass, and judges how the files stand once more, so that a change that came during it is answered.
    fn through(&mut self) {
        self.step = Step::Idle;
        self.pass = Pass::default();
        self.woken = true;
    }

    /// Ends as it does when it is told to, with `no_file` of the folder, which is no longer there; or, before it began, is refused so.
    fn gone(&mut self) {
        let refusal = ProgramRefusal::NoFile(NoFile {
            path: cli_runtime::cut_path(&self.folder),
        });
        let finish = if self.begun {
            Ended::End(Err(refusal))
        } else {
            Ended::NotBegun(Refusal::Program(refusal))
        };
        self.finish(finish, Told::Draining);
    }

    /// Returns how the files under the folder stand; or why this look gives none: where the folder is no longer there, `dev` ends; where it was not read, that is said in `dev`'s log at `warn`, by the kind of the system's error alone, and the caller judges no change by this look and keeps how the files stood.
    fn looked(&mut self) -> Result<Record, NoLook> {
        let looked = record(&self.folder, &self.kept);
        match looked {
            Ok(_) => {}
            Err(NoLook::Gone) => self.gone(),
            Err(NoLook::NotRead(kind)) => log::warn!("cannot read the project's folder: {kind}"),
        }
        looked
    }

    /// Returns the call `name` of releases, with `body`, of `dev`'s server.
    fn call(&self, name: &'static str, body: Map<String, Value>) -> Call {
        let client = Rc::clone(&self.client);
        Box::pin(async move { client.call(Calls::Releases, name, &body, 0).await })
    }
}

/// Says in `dev`'s log what `met` holds that no reason names, where it is that.
fn unnamed(met: &Met) {
    if let Met::Unnamed(unnamed) = met {
        log::warn!("{unnamed}");
    }
}
