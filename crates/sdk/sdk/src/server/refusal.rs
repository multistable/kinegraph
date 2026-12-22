// SPDX-License-Identifier: Apache-2.0
//! What a call to the server gives, and why a worker does not start: the call's reply, a refusal as a leaf of the command line says one, and the refusal of a start (command line §5).
//!
//! A refusal that comes from the server is its problem, carried whole. Where none came, the reason is the program's own, of the three that command line §5 gives a call: `server_unreachable`, `server_unverified` and `reply_unread`. Their titles and fixes are this library's words, as the Python package's are its own; their classes and their details' keys are the page's.

use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

use output::Class;
use serde_json::{Map, Value, json};

/// A call that the server answered with the call's reply.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answered<R> {
    /// The call's reply, as its type reads it.
    pub reply: R,
}

/// A call that was refused, or may not have been done, as a leaf's refusal says it.
///
/// A problem that comes from the server is carried whole: its `code` as the class, its `reason`, its `title` as the message, its `details` and its `fix`. Where no problem came, the reason is the program's own: `transient`'s `server_unreachable`, `refused`'s `server_unverified` or `generic`'s `reply_unread` (command line §5). What to do with a refusal is the caller's to say, by its class.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused(Box<Said>);

/// What a refusal says, held apart so that a refusal is as small as a pointer.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Said {
    /// The refusal's class.
    class: Class,
    /// The fixed name of why.
    reason: String,
    /// The reason's sentence.
    message: String,
    /// What this refusal says beyond its reason.
    details: Map<String, Value>,
    /// What to do next.
    fix: String,
    /// The wait that the reply's `Retry-After` header gives in seconds.
    retry_after_seconds: Option<u64>,
}

impl Refused {
    /// Returns a refusal of a class and a reason, with its sentence, its details, its fix and the wait that a reply gave.
    pub(crate) fn new(
        class: Class,
        reason: &str,
        message: &str,
        details: Map<String, Value>,
        fix: &str,
        retry_after_seconds: Option<u64>,
    ) -> Self {
        Self(Box::new(Said {
            class,
            reason: reason.to_owned(),
            message: message.to_owned(),
            details,
            fix: fix.to_owned(),
            retry_after_seconds,
        }))
    }

    /// Returns the refusal's class, which says what the caller may do.
    #[must_use]
    pub fn class(&self) -> Class {
        self.0.class
    }

    /// Returns the fixed name of why.
    #[must_use]
    pub fn reason(&self) -> &str {
        &self.0.reason
    }

    /// Returns the reason's sentence, which is the same each time.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.0.message
    }

    /// Returns what this refusal says beyond its reason, under the keys that the reason states.
    #[must_use]
    pub fn details(&self) -> &Map<String, Value> {
        &self.0.details
    }

    /// Returns what to do next, the same each time for a reason.
    #[must_use]
    pub fn fix(&self) -> &str {
        &self.0.fix
    }

    /// Returns the wait that the reply's `Retry-After` header gives in seconds, where it gives one so.
    #[must_use]
    pub fn retry_after_seconds(&self) -> Option<u64> {
        self.0.retry_after_seconds
    }

    /// Returns the refusal of a call to which no reply came, with why, and the wait where something in front of the server gave one.
    pub(crate) fn unreachable(server: &str, why: &str, wait: Option<u64>) -> Self {
        Self::new(
            Class::Transient,
            "server_unreachable",
            "No reply came from the server.",
            object(json!({"server": server, "why": why})),
            "Make the same request again once the server answers.",
            wait,
        )
    }

    /// Returns the refusal of a call to a server whose certificate is not verified.
    pub(crate) fn unverified(server: &str) -> Self {
        Self::new(
            Class::Refused,
            "server_unverified",
            "The server's certificate is not verified by this machine's certificates.",
            object(json!({"server": server})),
            "Where the library finds none of the system's certificates, set SSL_CERT_FILE to a file that holds those that verify the server.",
            None,
        )
    }

    /// Returns the refusal of a reply that is neither the call's nor a problem, with its status where one was read.
    pub(crate) fn unread(status: Option<u16>) -> Self {
        Self::new(
            Class::Generic,
            "reply_unread",
            "The server's reply is neither what the call answers nor a problem.",
            status.map_or_else(Map::new, |status| object(json!({"status": status}))),
            "Ask whoever runs the server, or what stands in front of it, why it answers so.",
            None,
        )
    }
}

/// Returns the members of an object that `json!` writes.
fn object(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(members) => members,
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_) => {
            Map::new()
        }
    }
}

/// Why a worker does not start: the command line's reason for what refuses a leaf (command line §5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unstarted {
    /// A variable that the worker reads holds what is not understood, or both of the credential's variables are given.
    InvalidVariable,
    /// What the code that starts the worker names is not understood.
    InvalidArgument,
    /// No space is named.
    NoSpace,
    /// The credential's file cannot be read, or what is read is no credential.
    CredentialUnusable,
}

impl Unstarted {
    /// Returns the reason's name, as the command line writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::InvalidVariable => "invalid_variable",
            Self::InvalidArgument => "invalid_argument",
            Self::NoSpace => "no_space",
            Self::CredentialUnusable => "credential_unusable",
        }
    }
}

/// A worker is not started, as what it is told would refuse a leaf of the command line.
///
/// `reason` is the command line's reason, and `details` what it states under the keys that the reason names (command line §5): `variable` and `expected` for `invalid_variable`, `argument` and `expected` for `invalid_argument`, none for `no_space`, and `source` and `why` for `credential_unusable`. The message says which variable, or what the code names, is wrong, and what to set. None of them holds the credential.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotStarted {
    /// The command line's reason.
    pub reason: Unstarted,
    /// What the reason states, under its keys.
    pub details: BTreeMap<String, String>,
    /// What is wrong, and what to set.
    why: String,
}

impl NotStarted {
    /// Returns the refusal of a start, with what is wrong and what to set, for its reason.
    pub(crate) fn new(why: String, reason: Unstarted, details: &[(&str, &str)]) -> Self {
        Self {
            reason,
            details: details
                .iter()
                .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                .collect(),
            why,
        }
    }
}

impl fmt::Display for NotStarted {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.why)
    }
}

impl Error for NotStarted {}
