// SPDX-License-Identifier: Apache-2.0
//! The server's two activities, on the server's queue (Temporal runner §2, §8): the reading of a written start, which a run's program asks for first, and the write of the run's record, which it asks for after each step. Each is the server's own, and each can be made twice: a reading changes nothing, and a write that arrives late or twice changes nothing (record §1, law R1).

use std::marker::PhantomData;
use std::num::NonZeroU64;
use std::sync::Arc;

use access::Space;
use deploying::NotChecked;
use futures_util::future::BoxFuture;
use graphs::{Digest, WorkflowName};
use kept_deployments::KeptDeployments;
use kept_runs::{KeptRuns, NotKept, NotRead};
use kept_starts::{KeptStarts, Written};
use runs::RunId;
use runs::record::{PartKind, PartText, Record, RecordWrite as Write};
use serde_json::{Map, Value, json};
use starting::{CheckedGraphs, rule_names};
use temporalio_common::ActivityDefinition;
use temporalio_common::data_converters::RawValue;
use temporalio_common::error::ApplicationFailure;
use temporalio_sdk::activities::{
    ActivityContext, ActivityDefinitions, ActivityError, ActivityImplementer, ExecutableActivity,
};

use crate::begun::Begun;
use crate::crossing::{raw, read};

/// The type of the activity that reads a written start back: `kinegraph.start_read`.
pub const START_READ: &str = "kinegraph.start_read";

/// The type of the activity that writes a run's record: `kinegraph.record_write`.
pub const RECORD_WRITE: &str = "kinegraph.record_write";

/// What the server's two activities are made of: what keeps the runs, which reads a start back and writes a record, what keeps the deployments, and the map of checked graphs, which the program reads a graph from.
pub(crate) struct Served<S, D> {
    /// What keeps the runs.
    pub(crate) store: Arc<S>,
    /// What keeps the deployments.
    pub(crate) deployments: Arc<D>,
    /// The map of checked graphs.
    pub(crate) graphs: Arc<CheckedGraphs>,
}

/// The reading of a written start, as an activity of Temporal's.
pub(crate) struct StartRead<S, D>(PhantomData<fn() -> (S, D)>);

/// The write of a run's record, as an activity of Temporal's.
pub(crate) struct RecordWrite<S, D>(PhantomData<fn() -> (S, D)>);

impl<S, D> ActivityDefinition for StartRead<S, D> {
    type Input = RawValue;
    type Output = RawValue;

    fn name(&self) -> &str {
        START_READ
    }
}

impl<S, D> ActivityDefinition for RecordWrite<S, D> {
    type Input = RawValue;
    type Output = RawValue;

    fn name(&self) -> &str {
        RECORD_WRITE
    }
}

impl<S, D> ExecutableActivity for StartRead<S, D>
where
    S: KeptRuns + KeptStarts + Send + Sync + 'static,
    D: KeptDeployments + Send + Sync + 'static,
{
    type Implementer = Served<S, D>;
    const REQUIRES_INSTANCE: bool = true;

    fn definition() -> Self {
        Self(PhantomData)
    }

    fn execute(
        receiver: Option<Arc<Served<S, D>>>,
        context: ActivityContext,
        input: RawValue,
    ) -> BoxFuture<'static, Result<RawValue, ActivityError>> {
        let tried = if context.info().attempt <= 1 {
            Try::First
        } else {
            Try::Again
        };
        Box::pin(async move {
            let served = receiver.ok_or_else(|| failed("no server", "the server is not handed"))?;
            served.start_read(&input, tried).await
        })
    }
}

impl<S, D> ExecutableActivity for RecordWrite<S, D>
where
    S: KeptRuns + KeptStarts + Send + Sync + 'static,
    D: KeptDeployments + Send + Sync + 'static,
{
    type Implementer = Served<S, D>;
    const REQUIRES_INSTANCE: bool = true;

    fn definition() -> Self {
        Self(PhantomData)
    }

    fn execute(
        receiver: Option<Arc<Served<S, D>>>,
        _: ActivityContext,
        input: RawValue,
    ) -> BoxFuture<'static, Result<RawValue, ActivityError>> {
        Box::pin(async move {
            let served = receiver.ok_or_else(|| failed("no server", "the server is not handed"))?;
            served.record_write(&input).await
        })
    }
}

impl<S, D> ActivityImplementer for Served<S, D>
where
    S: KeptRuns + KeptStarts + Send + Sync + 'static,
    D: KeptDeployments + Send + Sync + 'static,
{
    fn register_all(self: Arc<Self>, definitions: &mut ActivityDefinitions) {
        definitions.register_activity::<StartRead<S, D>>(Arc::clone(&self));
        definitions.register_activity::<RecordWrite<S, D>>(self);
    }
}

impl<S, D> Served<S, D>
where
    S: KeptRuns + KeptStarts + Send + Sync + 'static,
    D: KeptDeployments + Send + Sync + 'static,
{
    /// Reads the written start of the run that `input` names, `{"space", "run"}`, and answers with what the run's program goes on from ([`Begun`]): `{"written": null}` where the start is read as none, its run having ended or never been written; and else the start with what the runner saw of it, once the revision's graph is in the map of checked graphs. A store or a map that does not give what the reading needs fails the activity, which Temporal tries again; `tried` says whether this is the reading's first try, at which alone a graph that is not given for a cause other than a call not served is said.
    async fn start_read(&self, input: &RawValue, tried: Try) -> Result<RawValue, ActivityError> {
        let (space, run) = named(input)?;
        let written = (self.store.written(&space, &run).await)
            .map_err(|not_read| unread("the start", &space, &run, not_read))?;
        let Some(Written {
            started,
            at,
            revision,
        }) = written
        else {
            return answer(&json!({"written": null}));
        };
        let parts = (self.store.parts(&space, &run, None).await)
            .map_err(|not_read| unread("the record", &space, &run, not_read))?
            .ok_or_else(|| failed("unreadable", "the start's record is kept nowhere"))?;
        let record = Record::from_parts(parts.number, &parts.parts)
            .map_err(|_| failed("unreadable", "the start's record cannot be read"))?;
        self.load(&space, &record.run.workflow, &revision, &run, tried)
            .await?;
        let begun = Begun::new(started, at, revision, &record);
        answer(&json!({"written": begun.written()}))
    }

    /// Puts the graph of the revision `revision` of `workflow` in `space` in the map of checked graphs, as [`CheckedGraphs::graph`] reads it, for the run `run`. A graph that is not given is said as the local runner says it: at `warn` at each try where what keeps the deployments did not serve the call, and else at `error` once, at the reading's first try (`tried`), and not at a later try of it.
    async fn load(
        &self,
        space: &Space,
        workflow: &WorkflowName,
        revision: &Digest,
        run: &RunId,
        tried: Try,
    ) -> Result<(), ActivityError> {
        let graph = self
            .graphs
            .graph(&*self.deployments, space, workflow, revision)
            .await;
        graph.map(|_| ()).map_err(|not_checked| {
            let why = not_given(revision, &not_checked);
            match not_checked {
                NotChecked::Unavailable => log::warn!(
                    "the graph of the run {} of the space {} is not given: {why}; Temporal tries again",
                    run.0,
                    space.as_str()
                ),
                NotChecked::NotFound | NotChecked::Unreadable | NotChecked::Refused(_) => {
                    if tried == Try::First {
                        log::error!(
                            "the graph of the run {} of the space {} is not given: {why}; Temporal tries again, and says nothing more of it",
                            run.0,
                            space.as_str()
                        );
                    }
                }
            }
            failed("graph_not_given", &why)
        })
    }

    /// Writes the record's write that `input` holds, `{"space", "run", "number", "ends", "parts"}`, and answers `{"kept": true}` where it was made, or where it changes nothing, and `{"kept": false}` where the store keeps no run of the name or the run ended before it; a store that did not serve the write, or cannot read back what the write reads, fails the activity, which Temporal tries again.
    async fn record_write(&self, input: &RawValue) -> Result<RawValue, ActivityError> {
        let (space, run) = named(input)?;
        let value = read(input).map_err(|_| failed("unread", "the write cannot be read"))?;
        let write = write_of(&value).ok_or_else(|| failed("unread", "the write cannot be read"))?;
        match self.store.write(&space, &run, &write).await {
            Ok(()) => answer(&json!({"kept": true})),
            Err(NotKept::NoRun | NotKept::Ended) => answer(&json!({"kept": false})),
            Err(NotKept::Unavailable) => {
                log::warn!(
                    "the store did not serve a write of the record of the run {} of the space {}: Temporal tries it again",
                    run.0,
                    space.as_str()
                );
                Err(failed(
                    "unavailable",
                    "the store did not serve the record's write",
                ))
            }
            Err(NotKept::Unreadable) => {
                log::error!(
                    "a write of the record of the run {} of the space {} is not made: the store cannot read back what it holds of the run; Temporal tries it again",
                    run.0,
                    space.as_str()
                );
                Err(failed(
                    "unreadable",
                    "the store cannot read back what it holds of the run",
                ))
            }
        }
    }
}

/// Returns the space and the run that `input` names, `{"space", "run"}`.
fn named(input: &RawValue) -> Result<(Space, RunId), ActivityError> {
    let value = read(input).map_err(|_| failed("unread", "the argument cannot be read"))?;
    crate::program::named(&value).ok_or_else(|| failed("unread", "the argument names no run"))
}

/// Returns the write of a run's record that `value` holds, as the program writes it ([`written`]).
fn write_of(value: &Value) -> Option<Write> {
    let number = NonZeroU64::new(value.get("number")?.as_u64()?)?;
    let ends = value.get("ends")?.as_bool()?;
    let mut parts = Vec::new();
    for part in value.get("parts")?.as_array()? {
        let text = |name: &str| part.get(name).and_then(Value::as_str).map(str::to_owned);
        parts.push(PartText {
            kind: PartKind::new(text("kind")?),
            name: text("name")?,
            place: text("place")?,
            changed: NonZeroU64::new(part.get("changed")?.as_u64()?)?,
            text: text("text")?,
        });
    }
    Some(Write {
        number,
        parts,
        ends,
    })
}

/// Returns `write`, a write of the record of `run` in `space`, as the record's write activity takes it: `{"space", "run", "number", "ends", "parts"}`, each part with its kind, name, place, number and text.
pub(crate) fn written(space: &Space, run: &RunId, write: &Write) -> Value {
    let parts: Vec<Value> = (write.parts.iter())
        .map(|part| {
            let mut written = Map::new();
            written.insert("kind".to_owned(), json!(part.kind.as_str()));
            written.insert("name".to_owned(), json!(part.name));
            written.insert("place".to_owned(), json!(part.place));
            written.insert("changed".to_owned(), json!(part.changed.get()));
            written.insert("text".to_owned(), json!(part.text));
            Value::Object(written)
        })
        .collect();
    let mut value = crate::program::argument(space, run);
    if let Value::Object(object) = &mut value {
        object.insert("number".to_owned(), json!(write.number.get()));
        object.insert("ends".to_owned(), json!(write.ends));
        object.insert("parts".to_owned(), Value::Array(parts));
    }
    value
}

/// Which try of an activity Temporal hands the worker, as the library numbers it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Try {
    /// The first.
    First,
    /// One after it.
    Again,
}

/// Returns what the server says of why a revision's graph is not given, `not_checked`, of `revision`, naming nothing that the run holds (security §4), as the local runner says it.
fn not_given(revision: &Digest, not_checked: &NotChecked) -> String {
    match not_checked {
        NotChecked::Unavailable => "what keeps the deployments did not serve the call".to_owned(),
        NotChecked::NotFound => "no revision is kept under its revision's digest".to_owned(),
        NotChecked::Unreadable => {
            "its revision cannot be read back, or its texts are not the revision that they were kept as".to_owned()
        }
        NotChecked::Refused(findings) => format!(
            "this build's check refuses its revision {}, by the rules {}",
            revision.as_str(),
            rule_names(findings)
        ),
    }
}

/// Returns the failure of an activity whose read of `what`, of the run `run` of `space`, the store answered with `not_read`, said at `warn` where it did not serve the read and at `error` where it cannot read back what it holds.
fn unread(what: &str, space: &Space, run: &RunId, not_read: NotRead) -> ActivityError {
    match not_read {
        NotRead::Unavailable => {
            log::warn!(
                "the store did not serve the read of {what} of the run {} of the space {}: Temporal tries it again",
                run.0,
                space.as_str()
            );
            failed("unavailable", "the store did not serve the read")
        }
        NotRead::Unreadable => {
            log::error!(
                "{what} of the run {} of the space {} is not read: the store cannot read back what it holds of it; Temporal tries again",
                run.0,
                space.as_str()
            );
            failed("unreadable", "the store cannot read back what it holds")
        }
    }
}

/// Returns an activity's failure of the type `failure_type`, with `message`, which Temporal tries again.
fn failed(failure_type: &str, message: &str) -> ActivityError {
    let failure = ApplicationFailure::builder(message.to_owned())
        .type_name(failure_type.to_owned())
        .build();
    ActivityError::Application(Box::new(failure))
}

/// Returns `value` as an activity's answer.
fn answer(value: &Value) -> Result<RawValue, ActivityError> {
    raw(value).map_err(|_| failed("unwritten", "the answer cannot be written"))
}
