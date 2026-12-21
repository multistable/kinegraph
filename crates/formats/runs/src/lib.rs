// SPDX-License-Identifier: Apache-2.0
//! The published language of runs: what a worker and the engine say to each other, a failure, a violation, an instant, a firing's phase, a run's status and its edition, and what happens to a run, what its steps ask for, and its state.
//!
//! The types of the worker's calls are the source of the schema by which a worker's library in another language reads and writes the three calls that `docs/spec/worker.md` states, and of the forms that errors §1 gives a failure and a violation. A violation's place is a pointer and its kind one of seven, and a secret's place is a pointer inside the configuration, never the whole of it. A schema says what each member holds and in what form; whether an attempt that a call names was handed out, and what a result must pass, is the engine's to judge. The calls' bodies and answers are written and never read here.
//!
//! An [`Occurrence`] and a [`Command`] are read back as well as written, since a runner goes on from the occurrences that it recorded (machine §1), and carries out the commands that a step asked for. So is what they hold: an [`Instant`], an [`Error`], the ids and the keys, a [`Settlement`] with its [`Failure`], and a [`SecretRead`]. Neither has a schema yet, since no reader outside Rust reads them. An occurrence and a command, and what they hold, are read past a member that they do not know, as this crate reads versions §2 and §3: under one edition a written form grows only by what it adds, and what a build does not know cannot change what it answers. A kind, a command or a member's value in a shape that it does not know is refused, and so is a settlement with a second member, since its one member tells it apart. A reader that serde derives here takes an object written as the list of its members in their order too, so `["timer_fired", "k"]` is read as a timer that fired; nothing writes one. Two that an occurrence holds refuse a list: a [`Settlement`], which is told apart by its one member and so is read from an object alone, and a [`Failure`], which takes its error's members as its own and so is read from an object alone. A state is read only where its value is one that this build writes, and what it holds is read so within it; a part read alone is read as serde derives its reader.
//!
//! A firing's [`Phase`], a run's [`Status`] and an [`Edition`] are written as the pages write them and read back as written. A phase or a status that the build does not know is refused, and so is an edition that it does not carry.
//!
//! A run's [`State`] holds them, and is written as one object, as a runner saves it as a snapshot (machine §7). What it holds by a key is written as a list in the order of the keys: firings by node, then by tag, each by its text; taken ids by kind, then by key; and jobs and timers by the key's text. A state is read only where its value is one that this build writes, since an edition fixes how a state is written (versions §2) and a runner reads a snapshot to save the next: a state that the build would write otherwise, with a member more, a list out of order or a key twice, is refused, with the place of the first difference, written as a JSON text. The value is judged and not the text: the order of an object's members, white space, how a text is spelled and how a number inside a payload is spelled are not, and of a member named twice the last is read; a whole-number member written with a fraction or an exponent is refused.

mod calls;
mod command;
mod edition;
mod error;
mod failure;
mod instant;
mod keys;
mod occurrence;
mod phase;
mod state;
mod status;
mod violation;

pub use calls::{
    Beat, BeatReply, BeatVerdict, Job, SecretRead, Settle, SettleReply, Settlement, Take,
    TakeReply, Work,
};
pub use command::{Command, Ended, Run};
pub use edition::Edition;
pub use error::Error;
pub use failure::Failure;
pub use instant::{Instant, NotAnInstant};
pub use keys::{AttemptKey, FinishKey, JobKey, RunId, Tag, TimerKey};
pub use occurrence::Occurrence;
pub use phase::Phase;
pub use state::{Firing, OpenJob, OpenTimer, Reached, State, Taken, TimerName, Token, TokenId};
pub use status::Status;
pub use violation::Violation;
