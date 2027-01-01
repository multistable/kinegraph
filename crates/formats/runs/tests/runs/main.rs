// SPDX-License-Identifier: Apache-2.0
//! The published language of runs against its pages: what the worker's calls, a failure and a violation write, how the worker's bodies are read, a request's wait, how many jobs a `take` asks for, a start's key as a server reads it, what a client's `start`, `read` and `message` write and how a server reads their bodies, `read`'s reply as a server writes it from the texts that its store keeps, a failure that the engine made, a firing's phases, a member that is there as `present` reads it for a field that may be left out, a run's statuses, the edition, and the occurrences, the commands and the state that are read back as they are written, what a state holds of an arrival and of a message, what whoever sent a message is answered, what the calls' schema states of their keys, ids, tags and instants, what a run's record and a start's refusal write, a firing and its newest attempt as a record finds them, a record's parts as a store keeps them, their order, and a record read back from them, a server's runner by its word, the form of a queue's name, and how a line of a log names an attempt.

/// What a client asks of runs: the members of its bodies, a key among them, as a server reads them, the calls `start`, `read` and `message`, and `read`'s reply written from kept texts.
mod client {
    mod calls;
    #[cfg(test)]
    mod kept;
    mod keys;
    mod messages;
    #[cfg(test)]
    pub(crate) mod values;
}
mod arrivals;
mod commands;
mod editions;
/// A failure: one that the engine made of an attempt.
mod failure {
    mod made;
}
mod literals;
#[cfg(test)]
mod messages;
mod occurrences;
mod phases;
mod present;
#[cfg(test)]
mod properties;
mod schemas;
mod secret_reads;
mod server_runners;
/// What runs shows outside the engine: a run's record, what it finds of its own parts, a record read back from its parts, and a start's refusal.
#[cfg(test)]
mod shown {
    mod messages;
    mod parts;
    mod read_back;
    mod reads;
    pub(crate) mod record_values;
    mod records;
}
mod states;
mod statuses;
/// What a worker asks of runs and what its calls write: the job that a worker is handed for an attempt, how many jobs a `take` asks for and how long a `take` or a `read` waits, as a server reads them, how each of its bodies is read, the values of every call, and what each call writes.
mod worker {
    mod job;
    mod jobs;
    pub(crate) mod planting;
    mod read;
    #[cfg(test)]
    pub(crate) mod values;
    mod waits;
    mod written;
}

#[cfg(test)]
use shown::record_values;
