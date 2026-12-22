// SPDX-License-Identifier: Apache-2.0
//! The library's part of one attempt at a job (worker §2, errors §3.1): the secrets put in, the configuration read, the kind's code run, and the body that settles the attempt, withheld.
//!
//! Every way that the attempt can end gives a body. A secret that is not found fails it with `secret.not_found`, and the kind's code is not run. A configuration that its type does not read fails it with `config.violated`, whose details are the violation. What the handler gives is the result; a failure that it gives back fails the attempt with its own error type. A panic of the kind's code, wherever it stands, an output that serde cannot write, details that it could not write and a failure that the format would not read back fail the attempt with `attempt.crashed`, which another attempt may mend.
//!
//! Everything of the kind's code runs inside one future whose panics are caught: the reading of the configuration into its type, whose reader may be written by hand, the handler's call and each poll of what it returns, and the writing of its output. The library installs no panic hook, as it installs no other state of the whole process, so a panic's message is written where the program's own hook writes it.

use std::any::Any;
use std::future::Future;
use std::panic::{self, AssertUnwindSafe};
use std::path::Path;
use std::pin::Pin;
use std::task::{Context, Poll};

use graphs::{EngineErrorType, ErrorType};
use runs::{Error, Failure, Settle, Settlement, Violation, Work};
use schemars::JsonSchema;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use crate::read::read;
use crate::secret::{Filled, NotInForm, filled};
use crate::{Effect, Failed, Job, Retryable, Withheld};

impl<C, O> Effect<C, O>
where
    C: Serialize + DeserializeOwned + JsonSchema + Send + Sync + 'static,
    O: Serialize + JsonSchema + Send + Sync + 'static,
{
    /// Does one attempt at a job as a worker is handed it, and returns the body that settles it, withheld.
    ///
    /// `secrets` is the folder of secrets, as `KINEGRAPH_SECRETS` names it, or none where nothing names one. Each secret that the configuration reads is found in its file there, now, and put at its position; the first that is not found fails the attempt with `secret.not_found`, and the kind's code is not run. The configuration with its secrets in is read by the library's one reader into the type that the handler takes; one that it does not read fails the attempt with `config.violated`. This build's library does not hold a filled configuration to the kind's schema (worker §2): it reads it into the type that the handler takes, so a keyword that the type does not hold, such as a bound that an attribute states, is not judged here. The handler's output is the result. A failure that the handler gives back fails the attempt with its error type, and a panic, an output that serde cannot write, details that it could not write, or a failure that the format would not read back, such as a wait too long for it, with `attempt.crashed`. The library installs no panic hook, so a panic's message is written by the program's own. The body is then withheld of each secret's value that the attempt was given.
    ///
    /// # Errors
    ///
    /// Where a read of a secret names no position of the configuration that holds null, which is not a job as worker §2 writes one: nothing is filled, and the kind's code is not run.
    pub async fn attempt(
        &self,
        job: &runs::Job,
        secrets: Option<&Path>,
    ) -> Result<Withheld, NotInForm> {
        let Work::Effect {
            kind: _,
            version: _,
            run: _,
            node: _,
            tag: _,
            config,
            connection: _,
            secrets: reads,
        } = &job.work;
        let (settlement, values) = match filled(config, job.space.as_str(), reads, secrets)? {
            Filled::Missing(failure) => (Settlement::Failure(failure), Vec::new()),
            Filled::In { config, values } => (self.attempted(job, &config).await, values),
        };
        let body = Settle {
            key: job.key.clone(),
            attempt: job.attempt,
            settlement,
        };
        Ok(Withheld::of(body, &values))
    }

    /// Does one attempt with its configuration given, its secrets in, and returns how it ended.
    async fn attempted(&self, job: &runs::Job, given: &Value) -> Settlement {
        let handed = Job::new(job.key.0.clone()).with_trace(job.trace.clone());
        let work = async {
            let config = match read::<C>(given) {
                Ok(config) => config,
                Err(violation) => return Ran::Refused(violation),
            };
            match self.call(handed, config).await {
                Ok(output) => Ran::Gave(serde_json::to_value(&output)),
                Err(failed) => Ran::Failed(failed),
            }
        };
        match Caught(Box::pin(work)).await {
            Err(Panicked(said)) => crashed(format!("the kind's code panicked: {said}")),
            Ok(Ran::Refused(violation)) => self.violated(&violation),
            Ok(Ran::Failed(failed)) => failed_with(&failed),
            Ok(Ran::Gave(Ok(result))) => Settlement::Result(result),
            Ok(Ran::Gave(Err(error))) => crashed(format!(
                "what the kind's code gave cannot be written as JSON: {error}"
            )),
        }
    }

    /// Returns the failure `config.violated` of a configuration that the handler's type does not read, whose details are the violation.
    fn violated(&self, violation: &Violation) -> Settlement {
        let message = format!(
            "The configuration is refused by the type that `{}` takes: it expected {} at `{}`, and found {}.",
            self.named(),
            violation.expected,
            violation.at,
            violation.found
        );
        let details = Some(violation.details());
        failure(
            EngineErrorType::ConfigViolated,
            message,
            details,
            Retryable::No,
        )
    }
}

/// How the kind's code ran, where it did not panic: its configuration refused, a failure given back, or an output, as serde writes it.
enum Ran {
    /// The configuration that the handler's type does not read, and where.
    Refused(Violation),
    /// A failure that the handler gave back.
    Failed(Failed),
    /// The handler's output, as serde writes it, or why it cannot.
    Gave(serde_json::Result<Value>),
}

/// Returns the failure that a handler gave back, as the attempt settles with it, or `attempt.crashed` where its details could not be written.
fn failed_with(failed: &Failed) -> Settlement {
    if let Some(said) = failed.unwritten() {
        return crashed(format!(
            "the details of `{}` cannot be written as JSON: {said}",
            failed.error_type()
        ));
    }
    let details = match failed.details() {
        Some(Value::Object(details)) => Some(details.clone()),
        Some(
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_),
        ) => {
            return crashed(format!(
                "the details of `{}` are written as JSON that is not an object, and an error's details are an object (errors §1)",
                failed.error_type()
            ));
        }
        None => None,
    };
    let given = Failure {
        error: Error {
            error_type: ErrorType(failed.error_type().to_owned()),
            message: failed.message().to_owned(),
            details,
        },
        retryable: failed.retryable() == Retryable::Yes,
        retry_after_seconds: failed.wait(),
    };
    // The failure is judged by the format's own reader, as the engine reads it: a wait too long for it is not read back.
    let read_back = serde_json::to_value(&given).and_then(serde_json::from_value::<Failure>);
    match read_back {
        Ok(_) => Settlement::Failure(given),
        Err(said) => crashed(format!(
            "the failure `{}` is not one that the format reads: {said}",
            failed.error_type()
        )),
    }
}

/// Returns the failure of an error type that the library makes, as an attempt settles with it.
fn failure(
    made: EngineErrorType,
    message: String,
    details: Option<Map<String, Value>>,
    retryable: Retryable,
) -> Settlement {
    Settlement::Failure(Failure {
        error: Error {
            error_type: made.error_type(),
            message,
            details,
        },
        retryable: retryable == Retryable::Yes,
        retry_after_seconds: None,
    })
}

/// Returns the failure `attempt.crashed`, with the message given, which another attempt may mend.
fn crashed(message: String) -> Settlement {
    failure(
        EngineErrorType::AttemptCrashed,
        message,
        None,
        Retryable::Yes,
    )
}

/// The kind's work, whose panic is caught as it is polled and given back as what it said.
struct Caught<W>(Pin<Box<W>>);

/// A panic of the kind's code: what it said, where it said it in text.
struct Panicked(String);

impl<W: Future> Future for Caught<W> {
    type Output = Result<W::Output, Panicked>;

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        let work = self.0.as_mut();
        match panic::catch_unwind(AssertUnwindSafe(|| work.poll(context))) {
            Ok(Poll::Ready(given)) => Poll::Ready(Ok(given)),
            Ok(Poll::Pending) => Poll::Pending,
            Err(payload) => Poll::Ready(Err(Panicked(said(payload.as_ref())))),
        }
    }
}

/// Returns what a panic said, where it said it in text.
fn said(payload: &(dyn Any + Send)) -> String {
    if let Some(text) = payload.downcast_ref::<&str>() {
        (*text).to_owned()
    } else if let Some(text) = payload.downcast_ref::<String>() {
        text.clone()
    } else {
        "a value that is not text".to_owned()
    }
}
