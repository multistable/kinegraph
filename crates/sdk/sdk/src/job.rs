// SPDX-License-Identifier: Apache-2.0
//! The job of which a handler does one attempt (worker §2): what is the same for every attempt of it, and the trace under which it was asked for.

/// The job of which a handler does one attempt. A test makes one with [`Job::new`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Job {
    /// The text that is the same for every attempt of the job (machine §4).
    key: String,
    /// The trace under which the runner asked for the attempt, where it was given one.
    trace: Option<String>,
}

impl Job {
    /// Returns a job of the key given, under no trace, as a test makes one.
    #[must_use]
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            trace: None,
        }
    }

    /// Returns the job under the trace given, as the W3C's Trace Context writes it in `traceparent` (worker §2).
    #[must_use]
    pub fn with_trace(self, trace: impl Into<String>) -> Self {
        Self {
            trace: Some(trace.into()),
            ..self
        }
    }

    /// Returns the text that is the same for every attempt of the job, by which a handler makes its effect safe to repeat.
    #[must_use]
    pub fn key(&self) -> &str {
        &self.key
    }

    /// Returns the trace under which the runner asked for the attempt, which the handler's own spans and calls may join, or none.
    #[must_use]
    pub fn trace(&self) -> Option<&str> {
        self.trace.as_deref()
    }
}
