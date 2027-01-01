// SPDX-License-Identifier: Apache-2.0
//! The published language of runs: what a worker and the engine say to each other, what a client asks of runs to start a run, read its record and send it a message, and what it is answered, a failure, a violation, an instant, as the engine writes one and as one is given to it ([`GivenInstant`]), each exported again from graphs' format, which states them (types §2.6), a firing's phase, a run's status and its edition, and what happens to a run, what its steps ask for, its state, what a reader is shown of it in its record, why a start is refused, and the two numbers of a value's bound (bounds §1).
//!
//! The types of the worker's calls are the source of the schema by which a worker's library in another language reads and writes the three calls that `docs/spec/worker.md` states, and of the forms that errors §1 gives a failure and a violation. A violation's place is a pointer and its kind one of seven, and a secret's place is a pointer inside the configuration, never the whole of it. A schema says what each member holds and in what form; whether an attempt that a call names was handed out, and what a result must pass, is the engine's to judge. A call's body is written, and read as the call's schema takes it, as the head of `calls.rs` says; each answer is read as a worker reads it, past a member that it does not know (API §9), and with a word that it does not know as that word (versions §2); a reply whose verdict is known and that is not in that verdict's form, or whose `verdict` is no text, is refused.
//!
//! The bodies of `start` and `read`, [`Start`] and [`Read`], with their replies, are the source of the schemas by which a client in another language writes and reads those two calls (API §7.1). Each body, that of `message` among them, [`MessageBody`], is read as a server reads it, so that what the server refuses as `malformed` (API §4) is refused, and each reply is written and never read here: its type holds what this build writes, and its schema takes beside it a word that a later build adds (versions §2).
//!
//! An [`Occurrence`] is read back as well as written, since a runner goes on from the occurrences that it recorded (machine §1). A [`Command`] has a reader too, the one that serde derives; the head of `command.rs` says what it takes. What the two hold is read back too: an [`Instant`], an [`Error`], the ids and the keys, a [`Settled`], which is a [`Settlement`] that was given, a failure that the engine [`Made`], or nothing, with its [`Failure`], and a [`SecretRead`]. Neither has a schema yet, since no reader outside Rust reads them. An occurrence and a command, and what they hold, are read past a member that they do not know, as this crate reads versions §2 and §3: under one edition a written form grows only by what it adds, and what a build does not know cannot change what it answers. A kind, a command or a member's value in a shape that it does not know is refused, and so is a [`Settled`], a [`MessageFor`] or a [`Sender`] with a second member, since its one member tells it apart. A reader that serde derives here takes an object written as the list of its members in their order too, so `["timer_fired", "k"]` is read as a timer that fired; nothing writes one. Five that an occurrence holds refuse a list, and are read from an object alone: a [`Settled`], which is told apart by its one member; a [`Failure`], which takes its error's members as its own; an [`Emitted`], which takes its firing's members as its own; and a [`MessageFor`] and a [`Sender`], each told apart by its one member. Within a [`State`], what it holds is read by the state's exact reader, below; what it holds, read alone, is read as serde derives its reader.
//!
//! A firing's [`Phase`], a run's [`Status`] and an [`Edition`] are written as the pages write them and read back as written. A phase or a status that the build does not know is refused, and so is an edition that it does not carry.
//!
//! A run's [`State`] holds them, and is written as one object, as a runner saves it as a snapshot (machine §7). It is read by an exact reader: what this build writes reads back as itself, and nothing else is read. [`State`] says how it is stored, and what the reader refuses. A token's id has two forms, each reached through its module: [`state::TokenId`], by what made the token, and [`record::TokenId`], as machine §4 writes it.
//!
//! Six other names are each two types, one reached at the root and one in [`record`], which a reader is shown. [`Phase`] at the root is the name alone of where a firing stands, which [`Reached::phase`] gives; [`Reached`] is the state's phase with what it holds, the counterpart of [`record::Phase`], that phase as the record writes it. [`Status`], where a run stands, which a state holds, and [`record::Status`], that status with what its ending holds. [`Firing`], a firing by the two parts of its key, which a state holds, from [`state`], and [`record::Firing`], one part of the record. [`Token`], a token in a state's log, from [`state`], and [`record::Token`], a token as the record holds it. [`Message`], a message as it arrived for a run, which an occurrence holds, and [`record::Message`], a message as the record holds it. And [`Attempt`], what a step's `run` command holds ([`Command::Run`]), and [`record::Attempt`], an attempt as the record holds it.
//!
//! A run's [`record`] is what a reader is shown of the run (record §2), one type for each part that this build writes, each with its schema; a [`StartRefusal`] says which step of a start's judging refused it (starts §2), and a [`StartKey`] is a start's key, a text of at least one character, which a record names. A record is read back from the texts of its parts by [`Record::from_parts`](record::Record::from_parts), and a refusal is written and never read. A start's key, and a run's [`Labels`], each by its [`LabelName`] (starts §1), are read as well as written, as a server reads a start's body. Of record §2, these are not written yet, and each comes with what first writes it: a run's `caller`, `stop` and `expires_at`, the statuses that a runner writes, with `written_by` of `runner`, a firing's `asked`, `turns`, `turn_totals` and `called_run`, receipts (§2.5), what a process asked for (§2.7), the summaries of turns (§2.8), and what is open of a called run, an approval, a held firing and a process.
//!
//! The root holds [`ServerRunner`], a server's runner, the local runner or the Temporal runner, by its word, with [`Whose`], whose a store is as a server of one runner finds it, which [`whose`] says; [`ServerTemporal`], with [`TemporalTls`], what a server's settings say of the Temporal runner, which the settings give and the Temporal runner is made from; [`SPACE_IN_A_QUEUE`], what a queue's name writes for a job's space, with [`is_queue`], whether a text is a queue's name, and [`QUEUE_NAME`], the sentence of what one is; and [`RUNNER_WORD`], that of what [`ServerRunner::named`] takes. It names once [`RUNNER_KIND_VARIABLE`], the variable of a runner's word (settings §2), and the five by which a server and a worker alike are told where Temporal is reached (settings §2, worker §5), [`TEMPORAL_ADDRESS_VARIABLE`], [`TEMPORAL_NAMESPACE_VARIABLE`], [`TEMPORAL_TLS_VARIABLE`], [`TEMPORAL_CA_VARIABLE`] and [`TEMPORAL_API_KEY_FILE_VARIABLE`], with [`DEFAULT_TEMPORAL_NAMESPACE`]. And it names [`JSON_PLAIN`], the encoding of a value that crosses Temporal (Temporal runner §10), and [`ENCODING`], the key under which a payload's metadata names it, and gives [`named`], how a line of a log names an attempt (security §4).
//!
//! Of the four error types that a library or a provider makes (errors §4), each of the three for which errors §3.1 states details has them as a type: a [`Violation`] for `given.violated`, and a [`SecretNotFound`] and a [`ConnectionNotFound`] for the two that say what was not found. Each gives its schema, and [`attempt_error_details`] gives, for each error of an attempt, the schema of the details that errors §3.1 states for its type. The worker's contract states the details of `given.violated` and of `secret.not_found`, whose failures a worker's library writes, so that a library in another language can write their details from the contract; no library writes the failure of `connection.not_found` yet, and its details come into the contract with the first that does. The three failures that the engine makes of an attempt past one of its limits are [`LimitFailure`]'s, with [`LOST_AFTER`], the 90 seconds with no beat after which an attempt is lost (worker §4).
//!
//! A [`Violation`] and a [`SecretRead`] hold a [`Pointer`], and a violation a [`Found`]: two types of the workspace's plumbing, which this crate exports again so that whoever names a [`Violation`] or a [`SecretRead`] names what it holds from the crate that holds it, as a worker's library does. It exports again, too, the reading of a whole number, [`WholeNumber`] and [`whole_number`], with the most of a published number, [`MOST_AGREED`], and the reading of a JSON text within its bound, [`read_json`] and [`Unread`], so that a pack, which may not import the plumbing (`crates/map.toml`), can read a whole number as types §2.6 does, and read a text as deep as anything that is read may nest (bounds §1).
//!
//! # Examples
//!
//! ```
//! use kinegraph_runs::{Found, Pointer, Violation};
//!
//! let violation = Violation {
//!     at: Pointer::root().key("cents"),
//!     expected: "\"type\": \"integer\"".to_owned(),
//!     found: Found::Missing,
//! };
//! assert_eq!(violation.at.as_str(), "/cents");
//! ```

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Deserializer};

mod calls;
mod command;
mod edition;
mod error;
mod failure;
mod keys;
mod message;
mod occurrence;
mod phase;
pub mod record;
mod refusal;
pub mod state;
mod status;
mod violation;

pub use calls::{
    Beat, BeatReply, BeatReplyRead, BeatVerdict, Job, MaxJobs, MessageBody, NotYetWritten, Read,
    ReadReply, SecretRead, Settle, SettleReply, SettleReplyRead, Settlement, Start, StartReply,
    StartVerdict, Take, TakeReply, Unwritten, WaitSeconds, Word, Work, named, trace_of,
};
pub use command::{Attempt, Command, Ended};
pub use edition::Edition;
pub use error::{ConnectionNotFound, Error, SecretNotFound, SecretWhat, attempt_error_details};
pub use failure::{Failure, LOST_AFTER, LimitFailure, MOST_RETRY_AFTER, Made, NotMade};
pub use found::Found;
pub use graphs::{
    GivenInstant, Instant, NotAnInstant, VALUE_DEEPEST, VALUE_MOST_BYTES, duration_of,
};
pub use keys::{ArrivalId, AttemptKey, FinishKey, JobKey, RunId, StartKey, Tag, TimerKey, hashed};
pub use message::{MessageFor, MessageReply, MessageVerdict, Sender};
/// Exported again for a pack, which may not import the plumbing (`crates/map.toml`).
pub use nesting::{Unread, read_json};
/// Exported again for a pack, which may not import the plumbing (`crates/map.toml`).
pub use number::{MOST_AGREED, WholeNumber, whole_number};
pub use occurrence::{Emitted, Message, Occurrence, Settled, Started};
pub use phase::Phase;
pub use pointer::Pointer;
pub use refusal::{StartRefusal, StartStep};
pub use releases::{LabelName, Labels, NotALabelName};
pub use state::{
    Firing, JudgedMessage, OpenJob, OpenTimer, Reached, State, Taken, TimerName, Token,
};
pub use status::Status;
pub use violation::{Violation, ViolationRead};

/// What a queue's name writes for a job's space, which stands for the space's name where the job is issued (settings §2, Temporal runner §5): one name gives every space a queue of its own.
pub const SPACE_IN_A_QUEUE: &str = "{space}";

/// The variable of `runner.kind` (settings §2): the word of the runner, as [`ServerRunner::named`] reads it.
pub const RUNNER_KIND_VARIABLE: &str = "KINEGRAPH_RUNNER_KIND";

/// The variable of `runner.temporal.address`: where Temporal is reached (settings §2).
pub const TEMPORAL_ADDRESS_VARIABLE: &str = "KINEGRAPH_RUNNER_TEMPORAL_ADDRESS";

/// The variable of `runner.temporal.namespace`: the Temporal namespace (settings §2).
pub const TEMPORAL_NAMESPACE_VARIABLE: &str = "KINEGRAPH_RUNNER_TEMPORAL_NAMESPACE";

/// The variable of `runner.temporal.tls`: whether Temporal is spoken to over TLS (settings §2).
pub const TEMPORAL_TLS_VARIABLE: &str = "KINEGRAPH_RUNNER_TEMPORAL_TLS";

/// The variable of `runner.temporal.ca`: the file of certificates against which Temporal's is verified (settings §2).
pub const TEMPORAL_CA_VARIABLE: &str = "KINEGRAPH_RUNNER_TEMPORAL_CA";

/// The variable of `runner.temporal.api_key_file`: the file that holds the API key (settings §2).
pub const TEMPORAL_API_KEY_FILE_VARIABLE: &str = "KINEGRAPH_RUNNER_TEMPORAL_API_KEY_FILE";

/// The Temporal namespace that a program works in unless it is told another (settings §2).
pub const DEFAULT_TEMPORAL_NAMESPACE: &str = "default";

/// The key of a payload's metadata that names its encoding, as Temporal's libraries write it.
pub const ENCODING: &str = "encoding";

/// The encoding of one JSON text in plain JSON, as Temporal's libraries write it under [`ENCODING`]: `json/plain`, in which each value crosses Temporal (Temporal runner §10).
pub const JSON_PLAIN: &[u8] = b"json/plain";

/// What [`is_queue`] takes, as a refusal of another text says it.
pub const QUEUE_NAME: &str = "a queue's name: a text of one character or more that holds no `{` or `}` but in `{space}`, which stands for the job's space";

/// Returns whether `name` is a queue's name, as `runner.temporal.queues` gives a namespace of kinds one (settings §2): a text of one character or more that holds no `{` or `}` once each [`SPACE_IN_A_QUEUE`] is taken out of it.
///
/// # Examples
///
/// ```
/// use kinegraph_runs::is_queue;
///
/// assert!(is_queue("shop-{space}"));
/// assert!(!is_queue("shop-{run}"));
/// ```
#[must_use]
pub fn is_queue(name: &str) -> bool {
    !name.is_empty() && !name.replace(SPACE_IN_A_QUEUE, "").contains(['{', '}'])
}

/// What [`ServerRunner::named`] takes, as a refusal of another text says it.
pub const RUNNER_WORD: &str = "`local` or `temporal`";

/// A server's runner: the local runner or the Temporal runner. The rehearsal is a runner too (foundations §5), and no server's.
///
/// Each is written by its word, `local` or `temporal`, as settings §2 says them. [`ServerRunner::name`] gives the word, and [`ServerRunner::named`] reads a word back through it, so that the two agree.
///
/// # Examples
///
/// ```
/// use kinegraph_runs::ServerRunner;
///
/// assert_eq!(ServerRunner::Temporal.name(), "temporal");
/// assert_eq!(ServerRunner::named("local"), Some(ServerRunner::Local));
/// assert_eq!(ServerRunner::named("rehearsal"), None);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServerRunner {
    /// The local runner, on this one server (local runner §1).
    Local,
    /// The Temporal runner.
    Temporal,
}

impl ServerRunner {
    /// The two, in the order of settings §2.
    pub const ALL: [Self; 2] = [Self::Local, Self::Temporal];

    /// Returns the runner's word, as `runner.kind` writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Temporal => "temporal",
        }
    }

    /// Returns the runner whose word `word` is, or none where it is the word of neither.
    #[must_use]
    pub fn named(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|runner| runner.name() == word)
    }
}

/// Whose a store is, as a server whose runner is the one that it names finds it: its own runner's, or another's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whose {
    /// The store is the server's own runner's: its runner is written there, by this server or by one before it; or none is written there and the store keeps a run, which was the local runner's, and the server's is the local runner.
    This,
    /// The store is another runner's: the other runner is written there, or a word that this build does not know, which is another runner's too; or none is written there and the store keeps a run, which was the local runner's, and the server's is not.
    Other,
}

/// Returns whose a store of the runner `named`, or of a word of no runner that this build knows, is, as a server whose runner is `runner` finds it.
#[must_use]
pub fn whose(named: Option<ServerRunner>, runner: ServerRunner) -> Whose {
    if named == Some(runner) {
        Whose::This
    } else {
        Whose::Other
    }
}

/// What a server's settings say of the Temporal runner, under `runner.temporal` (settings §2): where Temporal is reached, the Temporal namespace, how TLS is spoken, the server's queue and the queues of each namespace of kinds. The settings give it, and the Temporal runner is made from it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServerTemporal {
    /// Where Temporal is reached: a host and a port, as `runner.temporal.address` writes them.
    pub address: String,
    /// The Temporal namespace that the server works in.
    pub namespace: String,
    /// How the server speaks TLS to Temporal, or none where `runner.temporal.tls` is `false`.
    pub tls: Option<TemporalTls>,
    /// The server's queue.
    pub queue: String,
    /// The queue's name of each namespace of kinds that `runner.temporal.queues` names, by the namespace, [`SPACE_IN_A_QUEUE`] in it as it is written.
    pub queues: BTreeMap<String, String>,
}

/// How the server speaks TLS to Temporal, verifying its certificate and its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TemporalTls {
    /// The file of certificates against which Temporal's is verified, in place of the system's own, read from the folder that the program was started in where `runner.temporal.ca` is relative.
    pub ca: Option<PathBuf>,
    /// The file that holds the API key that proves the server to Temporal, its path read as `ca`'s is, and the file at each try to connect to Temporal (settings §1).
    pub api_key_file: Option<PathBuf>,
}

/// Reads a member that is there as its value, so that null is refused where the member's type refuses it and is the value null where it takes one; a member that is left out is none, by the field's `default`. For `#[serde(default, deserialize_with = "…")]`: of a client's or a worker's body, as a member that is left out is never written as null (API §1), of an error's details, which errors §1 leaves out where there are none, and of a result, an event or a payload that may be null, which is told from none (types §2.6).
///
/// # Errors
///
/// Fails where `T`'s reader refuses the value, as it fails.
pub fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    T::deserialize(deserializer).map(Some)
}
