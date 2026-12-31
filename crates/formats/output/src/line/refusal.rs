// SPDX-License-Identifier: Apache-2.0
//! A refusal of the program's own: one of its reasons, with the details that its row gives (command line §5, project §7, converting §5).
//!
//! A [`ProgramRefusal`] is made from its details alone, so its reason is the one that its details are of, and its details are under its reason's keys alone. Its code, its message, its fix and who answers it are its reason's.

use serde::Serialize;
use serde_json::{Map, Value};

use crate::line::details::{
    CredentialUnusable, DocumentRefused, FileRefused, FileUnreadable, InvalidArgument,
    InvalidVariable, InvalidWord, LeafTimedOut, ListenRefused, NoFile, NotConverted, NotPassed,
    ReplyUnread, RunnerRefused, ScenarioRefused, ServerUnreachable, ServerUnverified,
    SettingsRefused, UnchangedRetry, Unconfirmed, UnknownLeaf, UnknownOption,
};
use crate::line::project::{LockStale, ManifestsNotGiven, NoKind, PathTaken, ProjectRefused};
use crate::{NotReady, ProgramReason, StoreRefused, StoreUnreachable};

/// Why the program refused an invocation where no server gave a problem, with what this refusal says beyond its reason.
///
/// # Examples
///
/// ```
/// use kinegraph_output::{Code, NoFile, ProgramReason, ProgramRefusal};
///
/// let refusal = ProgramRefusal::NoFile(NoFile {
///     path: "/srv/flows/refunds.yaml".to_owned(),
/// });
/// assert_eq!(refusal.reason(), ProgramReason::NoFile);
/// assert_eq!(refusal.reason().code(), Code::NotFound);
/// assert_eq!(
///     serde_json::Value::Object(refusal.details()),
///     serde_json::json!({"path": "/srv/flows/refunds.yaml"})
/// );
/// ```
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum ProgramRefusal {
    /// `invalid_word`.
    InvalidWord(InvalidWord),
    /// `unknown_leaf`.
    UnknownLeaf(UnknownLeaf),
    /// `unknown_option`.
    UnknownOption(UnknownOption),
    /// `invalid_variable`.
    InvalidVariable(InvalidVariable),
    /// `invalid_argument`.
    InvalidArgument(InvalidArgument),
    /// `unconfirmed`.
    Unconfirmed(Unconfirmed),
    /// `no_space`, whose details are empty.
    NoSpace,
    /// `credential_unusable`.
    CredentialUnusable(CredentialUnusable),
    /// `no_file`.
    NoFile(NoFile),
    /// `read_refused`.
    ReadRefused(FileRefused),
    /// `file_unreadable`.
    FileUnreadable(FileUnreadable),
    /// `settings_refused`.
    SettingsRefused(SettingsRefused),
    /// `store_refused`.
    StoreRefused(StoreRefused),
    /// `store_unreachable`.
    StoreUnreachable(StoreUnreachable),
    /// `listen_refused`.
    ListenRefused(ListenRefused),
    /// `runner_refused`.
    RunnerRefused(RunnerRefused),
    /// `server_unreachable`.
    ServerUnreachable(ServerUnreachable),
    /// `server_unverified`.
    ServerUnverified(ServerUnverified),
    /// `leaf_timed_out`.
    LeafTimedOut(LeafTimedOut),
    /// `unchanged_retry`.
    UnchangedRetry(UnchangedRetry),
    /// `reply_unread`.
    ReplyUnread(ReplyUnread),
    /// `document_refused`.
    DocumentRefused(DocumentRefused),
    /// `scenario_refused`.
    ScenarioRefused(ScenarioRefused),
    /// `not_passed`.
    NotPassed(NotPassed),
    /// `not_ready`, whose details are the checks of `doctor` (command line §8).
    NotReady(NotReady),
    /// `write_refused`.
    WriteRefused(FileRefused),
    /// `path_taken`.
    PathTaken(PathTaken),
    /// `project_refused`, boxed, as the other two of project §7 with lists, so that a refusal stays small.
    ProjectRefused(Box<ProjectRefused>),
    /// `manifests_not_given`, boxed.
    ManifestsNotGiven(Box<ManifestsNotGiven>),
    /// `lock_stale`, boxed.
    LockStale(Box<LockStale>),
    /// `no_kind`.
    NoKind(NoKind),
    /// `not_converted`.
    NotConverted(NotConverted),
}

impl ProgramRefusal {
    /// Returns the reason that the refusal is of.
    #[must_use]
    pub const fn reason(&self) -> ProgramReason {
        match self {
            Self::InvalidWord(_) => ProgramReason::InvalidWord,
            Self::UnknownLeaf(_) => ProgramReason::UnknownLeaf,
            Self::UnknownOption(_) => ProgramReason::UnknownOption,
            Self::InvalidVariable(_) => ProgramReason::InvalidVariable,
            Self::InvalidArgument(_) => ProgramReason::InvalidArgument,
            Self::Unconfirmed(_) => ProgramReason::Unconfirmed,
            Self::NoSpace => ProgramReason::NoSpace,
            Self::CredentialUnusable(_) => ProgramReason::CredentialUnusable,
            Self::NoFile(_) => ProgramReason::NoFile,
            Self::ReadRefused(_) => ProgramReason::ReadRefused,
            Self::FileUnreadable(_) => ProgramReason::FileUnreadable,
            Self::SettingsRefused(_) => ProgramReason::SettingsRefused,
            Self::StoreRefused(_) => ProgramReason::StoreRefused,
            Self::StoreUnreachable(_) => ProgramReason::StoreUnreachable,
            Self::ListenRefused(_) => ProgramReason::ListenRefused,
            Self::RunnerRefused(_) => ProgramReason::RunnerRefused,
            Self::ServerUnreachable(_) => ProgramReason::ServerUnreachable,
            Self::ServerUnverified(_) => ProgramReason::ServerUnverified,
            Self::LeafTimedOut(_) => ProgramReason::LeafTimedOut,
            Self::UnchangedRetry(_) => ProgramReason::UnchangedRetry,
            Self::ReplyUnread(_) => ProgramReason::ReplyUnread,
            Self::DocumentRefused(_) => ProgramReason::DocumentRefused,
            Self::ScenarioRefused(_) => ProgramReason::ScenarioRefused,
            Self::NotPassed(_) => ProgramReason::NotPassed,
            Self::NotReady(_) => ProgramReason::NotReady,
            Self::WriteRefused(_) => ProgramReason::WriteRefused,
            Self::PathTaken(_) => ProgramReason::PathTaken,
            Self::ProjectRefused(_) => ProgramReason::ProjectRefused,
            Self::ManifestsNotGiven(_) => ProgramReason::ManifestsNotGiven,
            Self::LockStale(_) => ProgramReason::LockStale,
            Self::NoKind(_) => ProgramReason::NoKind,
            Self::NotConverted(_) => ProgramReason::NotConverted,
        }
    }

    /// Returns the refusal's details, as the line's `error` writes them: an object under its reason's keys, and an empty one for `no_space`.
    #[must_use]
    pub fn details(&self) -> Map<String, Value> {
        match serde_json::to_value(self) {
            Ok(Value::Object(details)) => details,
            Ok(
                Value::Null
                | Value::Bool(_)
                | Value::Number(_)
                | Value::String(_)
                | Value::Array(_),
            )
            | Err(_) => Map::new(),
        }
    }
}
