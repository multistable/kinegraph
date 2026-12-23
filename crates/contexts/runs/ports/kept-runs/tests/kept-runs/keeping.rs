// SPDX-License-Identifier: Apache-2.0
//! An adapter of the port that keeps the runs of each space in memory, and can be told to keep them with one fault. It stands once, here, and the tests of the port's callers include it by its path, naming the port's crate `kinegraph_kept_runs`, and access's, graphs' and runs' `kinegraph_access`, `kinegraph_graphs` and `kinegraph_runs`.

use std::collections::BTreeMap;
use std::future::{Future, ready};
use std::num::NonZeroU64;
use std::sync::Mutex;

use kinegraph_access::Space;
use kinegraph_graphs::WorkflowName;
use kinegraph_kept_runs::{Keep, KeptParts, KeptRuns, KeptStart, NotKept, NotRead};
use kinegraph_runs::record::{PartText, RecordWrite};
use kinegraph_runs::{RunId, StartKey};

/// A fault that the adapter keeps with, each against one clause of the port.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fault {
    /// It answers that it is unavailable, at every call.
    Unavailable,
    /// It answers that what it keeps cannot be read, at every call.
    Unreadable,
    /// It answers that it is unavailable at every start and write, and reads as it should.
    KeepUnavailable,
    /// It answers a run that was never kept as one with no part.
    NeverEmpty,
    /// It keeps a start whose key names a run, as a run of its own.
    KeptAgain,
    /// It keys a start by its key alone, whatever its workflow.
    KeyAlone,
    /// It keeps every space's runs as one space's.
    OneSpace,
    /// It keys a start with no key as one with the empty key.
    NoKeyAsOne,
    /// It keeps a key cut to its first 255 characters.
    ShortKey,
    /// It keeps each text with its carriage returns dropped and its white space trimmed at its ends.
    Normalised,
    /// It gives the parts back in the order in which they were first written.
    InOrderWritten,
    /// It gives the parts back in the order of their kinds, and within a kind in the order in which they were first written.
    KindThenWritten,
    /// It orders the parts of a kind by their names, not their places.
    ByName,
    /// It answers what changed after a number with each part whose `changed` is that number or greater.
    AtLeast,
    /// It keeps the parts of the write that arrives last, whatever its number and their `changed`.
    LastWins,
    /// It numbers the record as the write that arrives last.
    NumberFollows,
    /// It keeps a late write's part where none is held, as a write numbered past the record's keeps one.
    LateKept,
    /// It keeps only the parts whose `changed` is the write's number.
    OnlyAtNumber,
    /// It keeps the parts of the kinds `run`, `firings` and `tokens` alone.
    KnownKinds,
    /// It keeps each part by its name alone, whatever its kind.
    NameAlone,
    /// It takes a write numbered past the one that ended the run.
    PastEnd,
    /// It keeps a late write's parts after the run ended, each where its `changed` is greater than the one held, or where none is held.
    LateAfterEnd,
    /// It drops the start's key when the run ends.
    KeyDropped,
    /// It keeps a start of a run that it keeps already, in place of the run's record.
    Replaced,
    /// Keeps the key of a start whose run is kept already.
    KeyOfAgain,
    /// It makes the run of a write whose run is not kept.
    AnyRun,
    /// It keys the runs of every space by their ids alone.
    ById,
}

/// What it keeps of a run.
#[derive(Clone, Default)]
struct Kept {
    /// The record's number.
    number: u64,
    /// Each part, by its kind and its name.
    parts: BTreeMap<(String, String), PartText>,
    /// The order in which each part was first written, by its kind and its name.
    written: Vec<(String, String)>,
    /// Whether a write ended the run.
    ended: bool,
    /// The run's key, by its workflow, where the start had one.
    key: Option<(String, String)>,
}

/// An adapter that keeps the runs of each space in memory, with one fault where it is told one.
#[derive(Default)]
pub(crate) struct Keeping {
    /// The fault that it keeps with, where it has one.
    fault: Option<Fault>,
    /// The run that each key names, by space, workflow and key.
    keys: Mutex<BTreeMap<(String, String, String), String>>,
    /// Each run, by space and id.
    runs: Mutex<BTreeMap<(String, String), Kept>>,
}

impl Keeping {
    /// Returns an empty adapter that keeps with `fault`.
    pub(crate) fn with(fault: Fault) -> Self {
        Self {
            fault: Some(fault),
            ..Self::default()
        }
    }

    /// Returns whether it keeps with `fault`.
    fn has(&self, fault: Fault) -> bool {
        self.fault == Some(fault)
    }

    /// Returns the space under which it keeps what is kept in `space`.
    fn space(&self, space: &Space) -> String {
        if self.has(Fault::OneSpace) {
            String::new()
        } else {
            space.as_str().to_owned()
        }
    }

    /// Returns the key under which it keeps `run` in `space`.
    fn run(&self, space: &Space, run: &RunId) -> (String, String) {
        let space = if self.has(Fault::ById) {
            String::new()
        } else {
            self.space(space)
        };
        (space, run.0.clone())
    }

    /// Returns the key under which it keeps the start of `workflow` with `key` in `space`, or none where the start has no key.
    fn key(
        &self,
        space: &Space,
        workflow: &WorkflowName,
        key: Option<&StartKey>,
    ) -> Option<(String, String, String)> {
        let text = match key {
            Some(key) if self.has(Fault::ShortKey) => key.as_str().chars().take(255).collect(),
            Some(key) => key.as_str().to_owned(),
            None if self.has(Fault::NoKeyAsOne) => String::new(),
            None => return None,
        };
        let workflow = if self.has(Fault::KeyAlone) {
            String::new()
        } else {
            workflow.as_str().to_owned()
        };
        Some((self.space(space), workflow, text))
    }

    /// Returns `answer`, or [`NotRead::Unavailable`] or [`NotRead::Unreadable`] where it keeps with that fault.
    fn reading<T>(&self, answer: impl FnOnce() -> T) -> Result<T, NotRead> {
        if self.has(Fault::Unavailable) {
            return Err(NotRead::Unavailable);
        }
        if self.has(Fault::Unreadable) {
            return Err(NotRead::Unreadable);
        }
        Ok(answer())
    }

    /// Returns `answer`, or [`NotKept::Unavailable`] or [`NotKept::Unreadable`] where it keeps with that fault.
    fn keeping<T>(&self, answer: impl FnOnce() -> Result<T, NotKept>) -> Result<T, NotKept> {
        if self.has(Fault::Unavailable) || self.has(Fault::KeepUnavailable) {
            return Err(NotKept::Unavailable);
        }
        if self.has(Fault::Unreadable) {
            return Err(NotKept::Unreadable);
        }
        answer()
    }

    /// Keeps `start` in `space`, where its key names no run, and where its run is not kept already.
    fn started(&self, space: &Space, start: &KeptStart) -> Result<Keep, NotKept> {
        let key = self.key(space, &start.workflow, start.key.as_ref());
        let mut keys = self.keys.lock().unwrap();
        if let Some(named) = key.as_ref().and_then(|key| keys.get(key))
            && !self.has(Fault::KeptAgain)
        {
            return Ok(Keep::Named(RunId(named.clone())));
        }
        let at = self.run(space, &start.started.run);
        if self.has(Fault::KeyOfAgain)
            && let Some(key) = &key
        {
            keys.insert(key.clone(), start.started.run.0.clone());
        }
        if self.runs.lock().unwrap().contains_key(&at) && !self.has(Fault::Replaced) {
            return Err(NotKept::Unavailable);
        }
        if let Some(key) = &key {
            keys.insert(key.clone(), start.started.run.0.clone());
        }
        let mut kept = Kept {
            key: key.map(|(_, workflow, text)| (workflow, text)),
            ..Kept::default()
        };
        self.written(&mut kept, &start.record);
        let mut runs = self.runs.lock().unwrap();
        runs.insert(at, kept);
        Ok(Keep::Kept)
    }

    /// Writes `write` of `run` in `space`.
    fn wrote(&self, space: &Space, run: &RunId, write: &RecordWrite) -> Result<(), NotKept> {
        let mut runs = self.runs.lock().unwrap();
        let at = self.run(space, run);
        if !runs.contains_key(&at) && self.has(Fault::AnyRun) {
            runs.insert(at.clone(), Kept::default());
        }
        let Some(kept) = runs.get_mut(&at) else {
            return Err(NotKept::NoRun);
        };
        let late = write.number.get() <= kept.number;
        if kept.ended && !late && !self.has(Fault::PastEnd) {
            return Err(NotKept::Ended);
        }
        let late_taken = if kept.ended {
            self.has(Fault::LateAfterEnd)
        } else {
            self.has(Fault::LateKept)
        };
        if late && !late_taken && !self.has(Fault::LastWins) && !self.has(Fault::NumberFollows) {
            return Ok(());
        }
        self.written(kept, write);
        if kept.ended
            && self.has(Fault::KeyDropped)
            && let Some((workflow, text)) = kept.key.take()
        {
            let mut keys = self.keys.lock().unwrap();
            keys.remove(&(self.space(space), workflow, text));
        }
        Ok(())
    }

    /// Keeps the parts of `write` in `kept`, each where its `changed` is greater than the one held or where none is held, or by its fault, and numbers the record. A late write comes here only by a fault.
    fn written(&self, kept: &mut Kept, write: &RecordWrite) {
        let number = write.number.get();
        for part in &write.parts {
            let known = ["run", "firings", "tokens"].contains(&part.kind.as_str());
            if (self.has(Fault::KnownKinds) && !known)
                || (self.has(Fault::OnlyAtNumber) && part.changed.get() != number)
            {
                continue;
            }
            let kind = if self.has(Fault::NameAlone) {
                String::new()
            } else {
                part.kind.as_str().to_owned()
            };
            let at = (kind, part.name.clone());
            let held = kept.parts.get(&at).map(|held| held.changed);
            if held.is_some_and(|held| held >= part.changed) && !self.has(Fault::LastWins) {
                continue;
            }
            if held.is_none() {
                kept.written.push(at.clone());
            }
            let mut part = part.clone();
            if self.has(Fault::Normalised) {
                part.text = part.text.replace('\r', "").trim().to_owned();
            }
            kept.parts.insert(at, part);
        }
        kept.number = if self.has(Fault::NumberFollows) {
            number
        } else {
            kept.number.max(number)
        };
        kept.ended |= write.ends;
    }

    /// Returns the record of `kept` after `after`, in the port's order or in its fault's.
    fn record(&self, kept: &Kept, after: Option<NonZeroU64>) -> KeptParts {
        let after = after.map_or(0, NonZeroU64::get);
        let mut parts: Vec<PartText> =
            if self.has(Fault::InOrderWritten) || self.has(Fault::KindThenWritten) {
                kept.written
                    .iter()
                    .map(|at| kept.parts[at].clone())
                    .collect()
            } else {
                kept.parts.values().cloned().collect()
            };
        parts.retain(|part| {
            part.changed.get() > after || (self.has(Fault::AtLeast) && part.changed.get() == after)
        });
        if self.has(Fault::KindThenWritten) {
            parts.sort_by(|one, other| one.kind.as_str().cmp(other.kind.as_str()));
        } else if !self.has(Fault::InOrderWritten) {
            let by_name = self.has(Fault::ByName);
            parts.sort_by(|one, other| {
                let order = |part: &PartText| {
                    let within = if by_name { &part.name } else { &part.place };
                    (
                        part.kind.as_str().as_bytes().to_vec(),
                        within.as_bytes().to_vec(),
                        part.name.as_bytes().to_vec(),
                    )
                };
                order(one).cmp(&order(other))
            });
        }
        KeptParts {
            number: NonZeroU64::new(kept.number).unwrap(),
            parts,
        }
    }
}

impl KeptRuns for Keeping {
    fn named(
        &self,
        space: &Space,
        workflow: &WorkflowName,
        key: &StartKey,
    ) -> impl Future<Output = Result<Option<RunId>, NotRead>> + Send {
        ready(self.reading(|| {
            let at = self.key(space, workflow, Some(key))?;
            let keys = self.keys.lock().unwrap();
            keys.get(&at).cloned().map(RunId)
        }))
    }

    fn start(
        &self,
        space: &Space,
        start: &KeptStart,
    ) -> impl Future<Output = Result<Keep, NotKept>> + Send {
        ready(self.keeping(|| self.started(space, start)))
    }

    fn parts(
        &self,
        space: &Space,
        run: &RunId,
        after: Option<NonZeroU64>,
    ) -> impl Future<Output = Result<Option<KeptParts>, NotRead>> + Send {
        ready(self.reading(|| {
            let runs = self.runs.lock().unwrap();
            match runs.get(&self.run(space, run)) {
                Some(kept) => Some(self.record(kept, after)),
                None if self.has(Fault::NeverEmpty) => Some(KeptParts {
                    number: NonZeroU64::MIN,
                    parts: Vec::new(),
                }),
                None => None,
            }
        }))
    }

    fn write(
        &self,
        space: &Space,
        run: &RunId,
        write: &RecordWrite,
    ) -> impl Future<Output = Result<(), NotKept>> + Send {
        ready(self.keeping(|| self.wrote(space, run, write)))
    }
}
