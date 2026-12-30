// SPDX-License-Identifier: Apache-2.0
//! The wrapper's calls of the port that keeps the runs: each read of the tables, at the call that a test names its planted answer, and a record's parts given as a damaged record, as naming another revision, or with no part of a firing, where a test plants that.

use std::future::Future;
use std::num::NonZeroU64;

use access::Space;
use graphs::WorkflowName;
use kept_runs::{Keep, KeptParts, KeptRuns, KeptStart, NotKept};
use runs::record::{PartKind, RecordWrite};
use runs::{RunId, StartKey};

use super::{Store, answer_or_never};
use crate::plants::{Method, Plant, misplanted};

impl KeptRuns for Store {
    fn named(
        &self,
        space: &Space,
        workflow: &WorkflowName,
        key: &StartKey,
    ) -> impl Future<Output = Result<Option<RunId>, kept_runs::NotRead>> + Send {
        if let Some(plant) = self.planted(Method::Named) {
            misplanted(Method::Named, &plant);
        }
        answer_or_never(self.read(self.tables.named(space, workflow, key)))
    }

    fn start(
        &self,
        space: &Space,
        start: &KeptStart,
    ) -> impl Future<Output = Result<Keep, NotKept>> + Send {
        if let Some(plant) = self.planted(Method::Start) {
            misplanted(Method::Start, &plant);
        }
        answer_or_never(self.read(self.tables.start(space, start)))
    }

    fn parts(
        &self,
        space: &Space,
        run: &RunId,
        after: Option<NonZeroU64>,
    ) -> impl Future<Output = Result<Option<KeptParts>, kept_runs::NotRead>> + Send {
        let read = self.read(self.tables.parts(space, run, after));
        let answer = match self.planted(Method::Parts) {
            Some(Plant::Unread(not_read)) => Some(Err(not_read)),
            Some(Plant::PartsDamaged) => read.map(|read| {
                read.map(|kept| {
                    kept.map(|mut kept| {
                        if let Some(first) = kept.parts.first_mut() {
                            first.text = "[]".to_owned();
                        }
                        kept
                    })
                })
            }),
            Some(Plant::RevisionNamed { was, named }) => read.map(|read| {
                read.map(|kept| {
                    kept.map(|mut kept| {
                        for part in &mut kept.parts {
                            part.text = part.text.replace(was.as_str(), named.as_str());
                        }
                        kept
                    })
                })
            }),
            Some(Plant::FiringsLeftOut) => read.map(|read| {
                read.map(|kept| {
                    kept.map(|mut kept| {
                        (kept.parts).retain(|part| part.kind != PartKind::FIRINGS);
                        kept
                    })
                })
            }),
            Some(
                plant @ (Plant::Stepped(_)
                | Plant::HandedOut(_)
                | Plant::Fired(_)
                | Plant::Settled(_)
                | Plant::StartedDropped
                | Plant::Beaten(_)
                | Plant::AnswerLost),
            ) => misplanted(Method::Parts, &plant),
            None => read,
        };
        answer_or_never(answer)
    }

    fn write(
        &self,
        space: &Space,
        run: &RunId,
        write: &RecordWrite,
    ) -> impl Future<Output = Result<(), NotKept>> + Send {
        if let Some(plant) = self.planted(Method::Write) {
            misplanted(Method::Write, &plant);
        }
        answer_or_never(self.read(self.tables.write(space, run, write)))
    }
}
