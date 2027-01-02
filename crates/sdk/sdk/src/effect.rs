// SPDX-License-Identifier: Apache-2.0
//! `effect`, which makes a kind whose work is done in attempts and settles once of a handler, and the manifest that it works out from the handler's types (manifest §1, §5).
//!
//! The configuration's schema is that of the type that the handler takes, as serde reads it, and the port `main`'s is that of the type that it gives, as serde writes it. The description, the kind and its version, and the examples are stated beside the handler, since no code says them; the failures, the retry, the timeout and the connection may be. What no manifest can state is refused where the manifest is worked out, with its reason.
//!
//! A kind is the Python package's twin, and the two libraries differ in ways that the example kind's pins do not show, each for its reason:
//! - a failure's details are of any type that serde writes, where Python's are a model;
//! - Python's model of a manifest refuses a retry out of its bounds, which `graphs::Retry` does not hold, so that the check alone refuses it here;
//! - where serde reads a value out of what it first took whole, as for a flattened struct and an internally tagged, adjacently tagged or untagged enum, a violation stands at the place that the reader reached and says that what it names was expected inside it, where Python's names the place inside, since serde gives none there;
//! - an attempt installs no panic hook, nor any other state of the whole process, so a panic's message is written where the program's own hook writes it, by default on standard error with whatever the kind's code put there, where Python writes nothing of a crashed attempt;
//! - a number that is not finite, which a handler gives, is written as null, as `serde_json` writes one, where Python's attempt crashes;
//! - a wait that a handler gives past the most that a failure states, 2^53 − 1 seconds (types §2.6), is held to that most, since a `Duration` holds more and `Failed::retry_after` refuses nothing, where Python's model refuses it and the attempt crashes;
//! - the message of `given.violated`, a crash's message, and a violation's `expected` where it keeps serde's words, as the head of `read/said.rs` says, or pydantic's, as the head of `python/kinegraph/src/kinegraph/sdk/manifested.py` says, are each language's own words, since nothing decides by any of them; where a library keeps none, both write one text.

use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;

use graphs::{ConnectionField, EffectPort, EffectPorts, Manifest, One, Retry};
use schemars::JsonSchema;
use schemars::generate::Contract;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use crate::failure::{Details, Sealed};
use crate::manifested::{error_type, exact, example_of, kind_named, schema_of};
use crate::{Failed, Job, NotAnEffect, StatedFailure};

/// What a handler's work is, once it is asked for: what it gives on `main`, or the failure of its own code.
type Work<O> = Pin<Box<dyn Future<Output = Result<O, Failed>> + Send>>;

/// A handler, as a kind holds it.
type Handler<C, O> = dyn Fn(Job, C) -> Work<O> + Send + Sync;

/// Returns the schema of a failure's details, as they are written, or none where the error holds none.
type DetailsSchema = fn() -> Option<Result<Map<String, Value>, NotAnEffect>>;

/// What a kind states of one of its failures: its error type, its description, and the schema of its details.
struct Stated {
    /// The error type, as the kind states it.
    error_type: &'static str,
    /// What went wrong where the kind fails so.
    description: &'static str,
    /// The schema of the error's details, as they are written, or none.
    details: DetailsSchema,
}

/// A kind of shape `effect`: its handler, and what its manifest is worked out of.
pub struct Effect<C, O> {
    /// The kind and its version, as a node writes them.
    kind: String,
    /// What a node of the kind does.
    description: String,
    /// The kind's code.
    handler: Box<Handler<C, O>>,
    /// What the kind gives for what it is given.
    examples: Vec<(C, O)>,
    /// The failures of the kind's own code.
    failures: Vec<Stated>,
    /// What a node of the kind takes where it leaves `retry` out.
    retry: Option<Retry>,
    /// What a node of the kind takes where it leaves `timeout_seconds` out.
    timeout_seconds: Option<u32>,
    /// Whether a node of the kind names a connection.
    connection: Option<ConnectionField>,
}

/// Makes a kind of shape `effect` of a handler, with the kind and its version as a node writes them, such as `shop.refund@1`, and what a node of the kind does.
///
/// The handler is an `async` function that takes the job and then its configuration, and gives what its port `main` emits, or the failure of its own code. The configuration's type is a struct that says `#[serde(deny_unknown_fields)]`, and each field of it, and of the output, has a doc comment, which is its description. The handler puts no secret in what it gives back: that rule is the code's to keep, and withholding is the net under it (worker §2).
///
/// ```
/// use kinegraph_sdk::{Failed, Job, effect};
/// use schemars::JsonSchema;
/// use serde::{Deserialize, Serialize};
///
/// /// What a refund takes.
/// #[derive(Serialize, Deserialize, JsonSchema)]
/// #[serde(deny_unknown_fields)]
/// struct Refund {
///     /// The order to refund.
///     #[schemars(transform = kinegraph_sdk::takes::expression)]
///     order_id: String,
/// }
///
/// /// What a refund gives.
/// #[derive(Serialize, JsonSchema)]
/// struct Receipt {
///     /// The refund's id at the payment desk.
///     refund_id: String,
/// }
///
/// async fn refund(job: Job, config: Refund) -> Result<Receipt, Failed> {
///     Ok(Receipt { refund_id: format!("{}/{}", job.key(), config.order_id) })
/// }
///
/// let kind = effect("shop.refund@1", "Refund an order at the shop's payment desk.", refund).example(
///     Refund { order_id: "o1".to_owned() },
///     Receipt { refund_id: "r1".to_owned() },
/// );
/// assert!(kind.manifest().is_ok());
/// ```
pub fn effect<C, O, F, W>(kind: &str, description: &str, handler: F) -> Effect<C, O>
where
    C: Serialize + DeserializeOwned + JsonSchema + Send + Sync + 'static,
    O: Serialize + JsonSchema + Send + Sync + 'static,
    F: Fn(Job, C) -> W + Send + Sync + 'static,
    W: Future<Output = Result<O, Failed>> + Send + 'static,
{
    Effect {
        kind: kind.to_owned(),
        description: description.to_owned(),
        handler: Box::new(move |job, config| -> Work<O> { Box::pin(handler(job, config)) }),
        examples: Vec::new(),
        failures: Vec::new(),
        retry: None,
        timeout_seconds: None,
        connection: None,
    }
}

impl<C, O> Effect<C, O>
where
    C: Serialize + DeserializeOwned + JsonSchema + Send + Sync + 'static,
    O: Serialize + JsonSchema + Send + Sync + 'static,
{
    /// Returns the kind with one more example: a configuration, as a node writes one with its reads resolved, and what the kind gives for it on `main` (manifest §4). A kind holds one at least.
    #[must_use]
    pub fn example(mut self, config: C, output: O) -> Self {
        self.examples.push((config, output));
        self
    }

    /// Returns the kind with one more failure of its own code that it states (errors §4).
    #[must_use]
    pub fn failure<D: Details>(mut self, stated: &StatedFailure<D>) -> Self {
        self.failures.push(Stated {
            error_type: stated.error_type(),
            description: stated.description(),
            details: <D as Sealed>::schema,
        });
        self
    }

    /// Returns the kind with what a node of it takes where it leaves `retry` out.
    #[must_use]
    pub fn retry(self, retry: Retry) -> Self {
        Self {
            retry: Some(retry),
            ..self
        }
    }

    /// Returns the kind with what a node of it takes where it leaves `timeout_seconds` out: a whole number of seconds, from 1 to 4,294,967,295.
    #[must_use]
    pub fn timeout_seconds(self, seconds: u32) -> Self {
        Self {
            timeout_seconds: Some(seconds),
            ..self
        }
    }

    /// Returns the kind with whether a node of it names a connection. Left out, it names none (providers §3). This build does not tell the handler which connection a node names.
    #[must_use]
    pub fn connection(self, connection: ConnectionField) -> Self {
        Self {
            connection: Some(connection),
            ..self
        }
    }

    /// Returns the kind and its version, as they were given to `effect`.
    pub(crate) fn named(&self) -> &str {
        &self.kind
    }

    /// Does the handler's work for a job, as a test or a worker asks for it.
    pub fn call(
        &self,
        job: Job,
        config: C,
    ) -> impl Future<Output = Result<O, Failed>> + Send + use<C, O> {
        (self.handler)(job, config)
    }

    /// Returns the kind's manifest, as JSON text.
    ///
    /// # Errors
    ///
    /// Where no manifest can be worked out of the kind's code and of what is stated beside it, with the reason.
    pub fn manifest(&self) -> Result<String, NotAnEffect> {
        let stated = Manifest::Effect(self.stated()?);
        // No input is known to reach this arm: a manifest's maps are keyed by text, and serde_json writes every value that a manifest holds. It stands because the writer's type can fail.
        serde_json::to_string(&stated).map_err(|error| {
            NotAnEffect::because(format!(
                "{}: the manifest cannot be written: {error}",
                self.kind
            ))
        })
    }

    /// Returns the kind's manifest, worked out of its code and of what is stated beside it, or why none is, opening with the kind, so that a worker of several kinds says which is refused.
    pub(crate) fn stated(&self) -> Result<graphs::Effect, NotAnEffect> {
        self.worked().map_err(|refused| refused.of(&self.kind))
    }

    /// Returns the kind's manifest, worked out of its code and of what is stated beside it, or why none is.
    fn worked(&self) -> Result<graphs::Effect, NotAnEffect> {
        let (kind, version) = kind_named(&self.kind)?;
        if self.description.trim().is_empty() {
            return Err(NotAnEffect::because(
                "a kind says what its node does, in its description".to_owned(),
            ));
        }
        if self.timeout_seconds == Some(0) {
            return Err(NotAnEffect::because(
                "`timeout_seconds` is a whole number of seconds, from 1 to 4,294,967,295"
                    .to_owned(),
            ));
        }
        if self.examples.is_empty() {
            return Err(NotAnEffect::because(
                "a kind of a handler's library holds one example at least (manifest §4)".to_owned(),
            ));
        }
        let config = schema_of::<C>(Contract::Deserialize)?;
        exact::<C>(&config)?;
        let output = schema_of::<O>(Contract::Serialize)?;
        let mut failures = BTreeMap::new();
        for failure in &self.failures {
            let named = error_type(failure.error_type, &kind)?;
            if failures.contains_key(&named) {
                return Err(NotAnEffect::because(format!(
                    "`{}` is stated twice, and a kind states it once",
                    failure.error_type
                )));
            }
            if failure.description.trim().is_empty() {
                return Err(NotAnEffect::because(format!(
                    "{}: a failure is described, and this one is not",
                    failure.error_type
                )));
            }
            let details = (failure.details)().transpose()?;
            failures.insert(
                named,
                graphs::StatedFailure {
                    description: failure.description.to_owned(),
                    details,
                },
            );
        }
        let examples = (self.examples.iter())
            .map(|(config, output)| example_of(config, output))
            .collect::<Result<_, _>>()?;
        Ok(graphs::Effect {
            manifest: One,
            kind,
            version,
            description: self.description.clone(),
            config,
            ports: EffectPorts {
                main: EffectPort { schema: output },
            },
            failures: (!failures.is_empty()).then_some(failures),
            retry: self.retry.clone(),
            timeout_seconds: self.timeout_seconds,
            connection: self.connection,
            examples: Some(examples),
        })
    }
}
