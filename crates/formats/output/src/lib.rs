// SPDX-License-Identifier: Apache-2.0
//! What the program says of itself, and the schemas by which other languages read the published language.
//!
//! [`Described`] is what `kinegraph describe` gives: the [`Program`], which a server answers too, one [`LeafDescription`], or a name's [`Senses`]. [`Checks`] are what `doctor` gives, which [`Checks::split`] says are its result, [`NoneFailed`], or the details of `not_ready`, [`NotReady`]; and an [`Event`] is what a leaf that stays writes, within its two bounds, [`HEARTBEAT`] and [`ENDING`], which the program and `dev` both take from here. [`Problem`] is the body of every reply that refuses, made from a [`Refusal`]; [`ProblemRead`] is that body as a client reads it, which may name a reason that this build does not know, and [`ReplyRead`] is what a client reads a reply to a call as: the call's reply, a problem, what something in front of a server answers, or none of these; and [`Reasons`] is what the server answers of the reasons that a refusal names. [`Line`] is what the program prints for an invocation, with what it says, a [`Said`]; [`ProgramRefusal`] is a refusal of the program's own, where no server gave a problem, with its [`ProgramReason`] and the [`Code`] that sets the exit class. These types, and those of each context's crate in `crates/formats`, are the source: the files that [`generated`] lists are written from them, and every other language's types are written from those files.

mod answers;
mod class;
mod context;
mod described;
mod doctor;
mod generated;
mod line;
mod open;
mod problem;
mod problem_read;
mod reason;
mod reasons;
mod refusal;
mod store;

pub use answers::Answers;
pub use class::Class;
pub use context::Context;
pub use described::{
    Asks, Described, Effect, EventSense, Lasting, Leaf, LeafDescription, LeafError, NotALeaf,
    PROGRAM, Program, ProgramReasonItem, ReasonSense, ResultSchema, RuleItem, Sense, Senses,
    SettingSense, WordSense,
};
pub use doctor::{
    Check, CheckId, CheckOutcome, Checks, Found, NoneFailed, NotAsChecked, NotReady, NotRun,
};
pub use generated::{
    Generated, deploy_schema, deployment_schema, generated, message_schema, plan_schema,
    read_schema, scenario_schema, start_schema, worker_schema,
};
pub use line::{
    ChangeWord, Checked, CheckedEvent, Code, Converted, ConvertedChange, ConvertedLeft,
    ConvertedWhat, CredentialSource, CredentialUnusable, CredentialWhy, CutChanges, CutRecord,
    CutRun, DeployResult, Deployed, DeployedEvent, DeploymentResult, DevReady, DocumentRefused,
    ENDING, End, Ended, Event, EventName, FileRefused, FileUnreadable, FirstWord, Group, HEARTBEAT,
    Heartbeat, InvalidArgument, InvalidVariable, InvalidWord, KindFrom, LaterPlace, Layer,
    LeafItem, LeafResult, LeafTimedOut, LeftWhat, Line, LineError, LineReason, ListedKind,
    ListedKinds, ListenRefused, ListenWhy, Listing, LockStale, LockedKinds, ManifestsNotGiven,
    Migrated, Named, NewFile, NextAction, NoFile, NoKind, NotALine, NotConverted, NotConvertedWhy,
    NotGivenWhy, NotPassed, NotPassedScenario, Out, PathTaken, PlanResult, ProgramReason,
    ProgramRefusal, ProjectRefused, Ran, ReadResult, Readied, Ready, Refused, RefusedEvent,
    RefusedScenario, ReloadedEvent, ReplyUnread, RunnerRefused, Said, SaidEvent, SaidStream,
    ScenarioRefused, ServeReady, ServerAsked, ServerUnreachable, ServerUnverified, SettingRefusal,
    SettingsRefused, ShownKind, Source, SpaceAsked, Tested, UnchangedRetry, Unconfirmed,
    UnknownLeaf, UnknownOption, Unmade, UnreachableWhy, Unwritten, Version, WorkerEvent,
    WrittenProject, written_bytes, written_json,
};
pub use problem::Problem;
pub use problem_read::{ProblemRead, REPLY_SECONDS, ReplyRead, seconds_waited};
pub use reason::Reason;
pub use reasons::{ReasonItem, Reasons};
pub use refusal::{
    CredentialRefusedDetails, ForbiddenDetails, MalformedDetails, MalformedFound, Refusal,
    SenderUnprovenDetails, TooLargeDetails, VersionUnspokenDetails,
};
pub use store::{MoveNotMade, StoreRefused, StoreUnreachable};
