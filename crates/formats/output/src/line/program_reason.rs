// SPDX-License-Identifier: Apache-2.0
//! The program's own reasons: every fixed name of why the program refuses an invocation where no server gave a problem, in one closed sum of the reasons that this build knows (command line §5).
//!
//! Each reason has one [`Code`], one [`Answers`], a message, a fix, and the keys of its details. The message and the fix are the same each time, and stand in `program_reason/texts.rs`; what differs from one refusal to the next is in the details alone. A reason is added by a member of [`ProgramReason`], its place in [`ProgramReason::ALL`], and an arm in each `match` here and in `program_reason/texts.rs`, which the compiler asks for. The test `the_programs_reasons_are_section_5s_table` holds the list to the table of `docs/spec/cli.md` §5, then to that of `docs/spec/project.md` §7 and then to that of `docs/spec/converting.md` §5, and `no_name_is_both_the_programs_and_the_apis` holds the two lists apart, so that a reason's name says whose it is.

mod texts;

use serde::{Serialize, Serializer};

use crate::{Answers, Code};

/// The fixed name of why the program refused an invocation, where no server gave a problem.
///
/// # Examples
///
/// ```
/// use kinegraph_output::{Answers, Code, ProgramReason};
///
/// let reason = ProgramReason::ServerUnverified;
/// assert_eq!(reason.name(), "server_unverified");
/// assert_eq!((reason.code(), reason.answers()), (Code::Refused, Answers::Server));
/// assert_eq!(reason.details(), ["server"]);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ProgramReason {
    /// A word of the invocation is not text: its bytes are not UTF-8.
    InvalidWord,
    /// The first positional words spell no path of the tree, and the positional words, all of them, do not spell the first words of one; or the words that `describe` is given are a name of none of the six kinds of command line §7.
    UnknownLeaf,
    /// A word that opens with `--` is no option of the leaf, or stands where no option does.
    UnknownOption,
    /// A variable that the program reads holds a value that is not understood, or both of the credential's variables are given.
    InvalidVariable,
    /// An argument or an option's value is not of the form that the leaf states, one that it needs is missing, or a word is given that it takes no argument for.
    InvalidArgument,
    /// A leaf whose effect is `destructive` was not given `--yes`.
    Unconfirmed,
    /// A leaf that asks a server about a space was given none.
    NoSpace,
    /// What is to hold the credential holds no credential, or cannot be read.
    CredentialUnusable,
    /// A file that the invocation names is not there.
    NoFile,
    /// The system refuses to read a file that the invocation names.
    ReadRefused,
    /// A file that the invocation names is not text, or the settings' file is not TOML.
    FileUnreadable,
    /// A leaf that reads a server's settings is given settings that do not pass.
    SettingsRefused,
    /// A server does not start on its store, or `migrate` does not move it.
    StoreRefused,
    /// The store that the settings name does not answer, or cannot serve the server for now.
    StoreUnreachable,
    /// A server cannot listen where its `listen` setting says.
    ListenRefused,
    /// A server ends, since its runner can carry out no command of its runs any longer.
    RunnerRefused,
    /// No reply came from the server, or none that is the server's own.
    ServerUnreachable,
    /// The server's certificate is not verified.
    ServerUnverified,
    /// The leaf did not finish within the time that its description states.
    LeafTimedOut,
    /// A check of `doctor` failed.
    NotReady,
    /// A session gave the same invocation a third time, refused as `usage` the same way.
    UnchangedRetry,
    /// The server's reply is neither what the call answers nor a problem.
    ReplyUnread,
    /// The check refuses a document that `check` is given, or its lock file.
    DocumentRefused,
    /// A scenario does not fit its document, so none is rehearsed.
    ScenarioRefused,
    /// A scenario that was rehearsed does not pass.
    NotPassed,
    /// The system refuses a write that the leaf was asked to make.
    WriteRefused,
    /// `init` would make a folder, or `convert` would write a file, where something stands (project §7).
    PathTaken,
    /// A project file is TOML and is not what project §2 states.
    ProjectRefused,
    /// A worker's program, started with `--manifests`, did not give a lock file as manifest §5 says.
    ManifestsNotGiven,
    /// `kinds lock --check` finds that the lock file is not what `kinds lock` would write.
    LockStale,
    /// `kinds show` is asked for a kind of which neither the build nor the folder's lock file holds a manifest.
    NoKind,
    /// The file that `convert` is given is text and cannot be converted: it is no JSON, it is none that the invocation converts, or it is a scenario that cannot be converted beside its document (converting §5).
    NotConverted,
}

impl ProgramReason {
    /// Every reason, in the order of the command line's table, then of project §7's and then of converting §5's.
    pub const ALL: [Self; 32] = [
        Self::InvalidWord,
        Self::UnknownLeaf,
        Self::UnknownOption,
        Self::InvalidVariable,
        Self::InvalidArgument,
        Self::Unconfirmed,
        Self::NoSpace,
        Self::CredentialUnusable,
        Self::NoFile,
        Self::ReadRefused,
        Self::FileUnreadable,
        Self::SettingsRefused,
        Self::StoreRefused,
        Self::StoreUnreachable,
        Self::ListenRefused,
        Self::RunnerRefused,
        Self::ServerUnreachable,
        Self::ServerUnverified,
        Self::LeafTimedOut,
        Self::NotReady,
        Self::UnchangedRetry,
        Self::ReplyUnread,
        Self::DocumentRefused,
        Self::ScenarioRefused,
        Self::NotPassed,
        Self::WriteRefused,
        Self::PathTaken,
        Self::ProjectRefused,
        Self::ManifestsNotGiven,
        Self::LockStale,
        Self::NoKind,
        Self::NotConverted,
    ];

    /// Returns the reason's name, as the line's `error` writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::InvalidWord => "invalid_word",
            Self::UnknownLeaf => "unknown_leaf",
            Self::UnknownOption => "unknown_option",
            Self::InvalidVariable => "invalid_variable",
            Self::InvalidArgument => "invalid_argument",
            Self::Unconfirmed => "unconfirmed",
            Self::NoSpace => "no_space",
            Self::CredentialUnusable => "credential_unusable",
            Self::NoFile => "no_file",
            Self::ReadRefused => "read_refused",
            Self::FileUnreadable => "file_unreadable",
            Self::SettingsRefused => "settings_refused",
            Self::StoreRefused => "store_refused",
            Self::StoreUnreachable => "store_unreachable",
            Self::ListenRefused => "listen_refused",
            Self::RunnerRefused => "runner_refused",
            Self::ServerUnreachable => "server_unreachable",
            Self::ServerUnverified => "server_unverified",
            Self::LeafTimedOut => "leaf_timed_out",
            Self::NotReady => "not_ready",
            Self::UnchangedRetry => "unchanged_retry",
            Self::ReplyUnread => "reply_unread",
            Self::DocumentRefused => "document_refused",
            Self::ScenarioRefused => "scenario_refused",
            Self::NotPassed => "not_passed",
            Self::WriteRefused => "write_refused",
            Self::PathTaken => "path_taken",
            Self::ProjectRefused => "project_refused",
            Self::ManifestsNotGiven => "manifests_not_given",
            Self::LockStale => "lock_stale",
            Self::NoKind => "no_kind",
            Self::NotConverted => "not_converted",
        }
    }

    /// Returns the reason that has the name, or none where no reason of the program's has it.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|reason| reason.name() == name)
    }

    /// Returns the reason's code, which sets the exit class (command line §4).
    #[must_use]
    pub const fn code(self) -> Code {
        match self {
            Self::InvalidWord
            | Self::UnknownLeaf
            | Self::UnknownOption
            | Self::InvalidVariable
            | Self::InvalidArgument
            | Self::Unconfirmed
            | Self::NoSpace
            | Self::CredentialUnusable => Code::Usage,
            Self::NoFile | Self::NoKind => Code::NotFound,
            Self::ReadRefused
            | Self::StoreRefused
            | Self::ListenRefused
            | Self::RunnerRefused
            | Self::ServerUnverified
            | Self::UnchangedRetry
            | Self::WriteRefused
            | Self::PathTaken => Code::Refused,
            Self::FileUnreadable
            | Self::SettingsRefused
            | Self::DocumentRefused
            | Self::ScenarioRefused
            | Self::ProjectRefused
            | Self::ManifestsNotGiven
            | Self::NotConverted => Code::InvalidInput,
            Self::StoreUnreachable | Self::ServerUnreachable | Self::LeafTimedOut => {
                Code::Transient
            }
            Self::NotReady | Self::ReplyUnread | Self::NotPassed | Self::LockStale => Code::Generic,
        }
    }

    /// Returns who can clear a refusal for the reason: `server` for `server_unverified` and `reply_unread`, which ask a server and which nothing that the caller changes clears, and `caller` for every other. A leaf that asks no server works on what its caller runs, so each of its reasons answers `caller`.
    #[must_use]
    pub const fn answers(self) -> Answers {
        match self {
            Self::ServerUnverified | Self::ReplyUnread => Answers::Server,
            Self::InvalidWord
            | Self::UnknownLeaf
            | Self::UnknownOption
            | Self::InvalidVariable
            | Self::InvalidArgument
            | Self::Unconfirmed
            | Self::NoSpace
            | Self::CredentialUnusable
            | Self::NoFile
            | Self::ReadRefused
            | Self::FileUnreadable
            | Self::SettingsRefused
            | Self::StoreRefused
            | Self::StoreUnreachable
            | Self::ListenRefused
            | Self::RunnerRefused
            | Self::ServerUnreachable
            | Self::LeafTimedOut
            | Self::NotReady
            | Self::UnchangedRetry
            | Self::DocumentRefused
            | Self::ScenarioRefused
            | Self::NotPassed
            | Self::WriteRefused
            | Self::PathTaken
            | Self::ProjectRefused
            | Self::ManifestsNotGiven
            | Self::LockStale
            | Self::NoKind
            | Self::NotConverted => Answers::Caller,
        }
    }

    /// Returns the keys that a refusal for the reason may write in its details, in the page's order. `store_refused` writes beside its `why` the keys that the case of `why` gives, which the page's table of `why` states. A reason that states none has none.
    #[must_use]
    pub const fn details(self) -> &'static [&'static str] {
        match self {
            Self::InvalidWord => &["index"],
            Self::UnknownLeaf => &["words"],
            Self::UnknownOption => &["option", "closest"],
            Self::InvalidVariable => &["variable", "expected"],
            Self::InvalidArgument => &["argument", "expected", "valid"],
            Self::Unconfirmed => &["would"],
            Self::NoSpace => &[],
            Self::CredentialUnusable => &["source", "why"],
            Self::NoFile | Self::PathTaken => &["path"],
            Self::ReadRefused | Self::WriteRefused => &["path", "why"],
            Self::FileUnreadable => &["path", "why", "line", "column"],
            Self::SettingsRefused => &["count", "settings"],
            Self::StoreRefused => &["why"],
            Self::StoreUnreachable => &["why", "sqlstate"],
            Self::ListenRefused => &["listen", "why"],
            Self::RunnerRefused => &["said"],
            Self::ServerUnreachable => &["server", "why"],
            Self::ServerUnverified => &["server"],
            Self::LeafTimedOut => &["timeout_seconds"],
            Self::NotReady => &["count", "checks"],
            Self::UnchangedRetry => &["reason", "fix"],
            Self::ReplyUnread => &["status"],
            Self::DocumentRefused => &["count", "findings"],
            Self::ScenarioRefused => &["count", "scenarios"],
            Self::NotPassed => &["passed", "not_passed", "scenarios"],
            Self::ProjectRefused => &["path", "violation"],
            Self::ManifestsNotGiven => &["command", "why", "status", "kind", "said", "said_count"],
            Self::LockStale => &[
                "path",
                "added",
                "changed",
                "removed",
                "added_count",
                "changed_count",
                "removed_count",
            ],
            Self::NoKind => &["kind"],
            Self::NotConverted => &["path", "why", "line", "column", "trigger"],
        }
    }
}

impl Serialize for ProgramReason {
    /// Writes the reason as its name.
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.name())
    }
}
