// SPDX-License-Identifier: Apache-2.0
//! The details of the program's own refusals, each under the keys that its reason's row gives (command line §5), and the words that this build writes of four of their sets: the `why` of `credential_unusable`, `listen_refused` and `server_unreachable`, each with `ALL` and `name`, and `credential_unusable`'s `source`, with the same. `file_unreadable`'s `why` is the tag of its cases, which `FileUnreadable::WHYS` lists. In `converting`, the details of the reason of `convert` (converting §5).
//!
//! A details type writes the keys of its reason alone: held by `each_program_refusal_writes_its_reasons_keys_alone`. A key that the page gives "where" something holds is left out where it does not. A text that the caller gave is cut to the bound of a line by the program that makes the details (command line §10), not here. The details of `store_refused` and `store_unreachable` are [`StoreRefused`](crate::StoreRefused) and [`StoreUnreachable`](crate::StoreUnreachable), and those of `read_refused` and `write_refused` share one type, since each says what the system said of a file.

mod converting;

pub use converting::{NotConverted, NotConvertedWhy};

use std::num::NonZeroU32;

use graphs::Finding;
use schemars::JsonSchema;
use serde::Serialize;

use crate::{Code, NotPassedScenario, ProgramReason, RefusedScenario, SettingRefusal};

/// The details of `invalid_word`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct InvalidWord {
    /// The word's number, counted from 1 after the program's name.
    pub index: NonZeroU32,
}

/// The details of `unknown_leaf`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct UnknownLeaf {
    /// The words that were read as a path.
    pub words: String,
}

/// The details of `unknown_option`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct UnknownOption {
    /// The option, as it was given.
    pub option: String,
    /// Where a leaf is named: at most three options of the leaf, those nearest to `option` by edit distance.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub closest: Option<Vec<String>>,
}

/// The details of `invalid_variable`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct InvalidVariable {
    /// The variable's name.
    pub variable: String,
    /// What it is to hold, as a phrase.
    pub expected: String,
}

/// The details of `invalid_argument`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct InvalidArgument {
    /// The argument's name, or the option's; or, for a word that the leaf takes no argument for, that word as it was given, cut as command line §10 item 3 says.
    pub argument: String,
    /// What it is to be, as a phrase.
    pub expected: String,
    /// Where the argument takes one of the words that the leaf's description lists for it: those words.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub valid: Option<Vec<String>>,
}

/// The details of `unconfirmed`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Unconfirmed {
    /// What the leaf would do, as a sentence.
    pub would: String,
}

/// The details of `credential_unusable`. Neither holds the credential.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct CredentialUnusable {
    /// What was to hold the credential.
    pub source: CredentialSource,
    /// Why it holds none that can be sent.
    pub why: CredentialWhy,
}

/// What was to hold the credential (command line §6).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CredentialSource {
    /// The variable `KINEGRAPH_CREDENTIAL`.
    Variable,
    /// The file that `KINEGRAPH_CREDENTIAL_FILE` names.
    File,
}

impl CredentialSource {
    /// Every case, in the order of `credential_unusable`'s row.
    pub const ALL: [Self; 2] = [Self::Variable, Self::File];

    /// Returns the case's name, as the details write it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Variable => "variable",
            Self::File => "file",
        }
    }
}

/// Why what is to hold the credential holds none that can be sent: one of the causes that `credential_unusable`'s row gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CredentialWhy {
    /// The file cannot be read, or what is to hold the credential is not UTF-8.
    Unreadable,
    /// It holds nothing, once the white space around it is left out.
    Empty,
    /// It is longer than 8 KiB.
    TooLong,
    /// It holds white space inside.
    WhiteSpace,
    /// It holds a control character.
    ControlCharacter,
}

impl CredentialWhy {
    /// Every case, in the order of the page's sentence.
    pub const ALL: [Self; 5] = [
        Self::Unreadable,
        Self::Empty,
        Self::TooLong,
        Self::WhiteSpace,
        Self::ControlCharacter,
    ];

    /// Returns the case's name, as the details write it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Unreadable => "unreadable",
            Self::Empty => "empty",
            Self::TooLong => "too_long",
            Self::WhiteSpace => "white_space",
            Self::ControlCharacter => "control_character",
        }
    }
}

/// The details of `no_file`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct NoFile {
    /// The file, as the system resolves it; but where the folder that the program was started in cannot be read, which a relative path is resolved from, as it was given.
    pub path: String,
}

/// The details of `read_refused` and of `write_refused`: a file that the system refuses to read or to write.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct FileRefused {
    /// The file, as the system resolves it; but of `write_refused`, where the folder that the program was started in cannot be read, which a relative path is resolved from, as it was given.
    pub path: String,
    /// What the system says, in its words; but of `write_refused`, where the folder that the program was started in cannot be read, the program's one sentence of that cause, the same each time.
    pub why: String,
}

/// The details of `file_unreadable`: why the file is not read, with the keys beside it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "why", rename_all = "snake_case")]
pub enum FileUnreadable {
    /// It is a folder.
    Folder {
        /// The file, as the system resolves it.
        path: String,
    },
    /// It is not UTF-8.
    NotUtf8 {
        /// The file, as the system resolves it.
        path: String,
    },
    /// It is the file that `--config` names, and is not TOML.
    NotToml {
        /// The file, as the system resolves it.
        path: String,
        /// The line where it stops being TOML, counted from 1.
        line: NonZeroU32,
        /// The column where it stops being TOML, counted from 1, in code points.
        column: NonZeroU32,
    },
}

impl FileUnreadable {
    /// The name of each case, in the order of the page's sentence.
    pub const WHYS: [&'static str; 3] = ["folder", "not_utf8", "not_toml"];
}

/// The details of `settings_refused`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct SettingsRefused {
    /// How many settings do not pass.
    pub count: u32,
    /// As many of them as fit (command line §10).
    pub settings: Vec<SettingRefusal>,
}

/// The details of `listen_refused`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ListenRefused {
    /// Where the server was to listen, as the settings give it.
    pub listen: String,
    /// Why it cannot.
    pub why: ListenWhy,
}

/// The details of `runner_refused`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct RunnerRefused {
    /// What the runner said as it stopped, in its words.
    pub said: String,
}

/// Why a server cannot listen where its `listen` setting says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ListenWhy {
    /// Another program listens there.
    InUse,
    /// The system does not permit it.
    NotPermitted,
    /// No interface of this machine has the address.
    NotAssigned,
}

impl ListenWhy {
    /// Every case, in the order of `listen_refused`'s row.
    pub const ALL: [Self; 3] = [Self::InUse, Self::NotPermitted, Self::NotAssigned];

    /// Returns the case's name, as the details write it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::InUse => "in_use",
            Self::NotPermitted => "not_permitted",
            Self::NotAssigned => "not_assigned",
        }
    }
}

/// The details of `server_unreachable`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ServerUnreachable {
    /// The server's address, as the program parsed it.
    pub server: String,
    /// Why no reply of the server's own came.
    pub why: UnreachableWhy,
}

/// Why no reply of the server's own came: one of the causes that `server_unreachable`'s row gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum UnreachableWhy {
    /// No reply came within the time of command line §6.
    NoReply,
    /// The connection failed.
    ConnectionFailed,
    /// Something in front of the server answered `429`, `502`, `503` or `504` with no problem.
    InFront,
    /// Two streams in a row that a leaf follows sent nothing.
    Silent,
}

impl UnreachableWhy {
    /// Every case, in the order of the page's sentence.
    pub const ALL: [Self; 4] = [
        Self::NoReply,
        Self::ConnectionFailed,
        Self::InFront,
        Self::Silent,
    ];

    /// Returns the case's name, as the details write it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::NoReply => "no_reply",
            Self::ConnectionFailed => "connection_failed",
            Self::InFront => "in_front",
            Self::Silent => "silent",
        }
    }
}

/// The details of `server_unverified`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ServerUnverified {
    /// The server's address, as the program parsed it.
    pub server: String,
}

/// The details of `leaf_timed_out`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct LeafTimedOut {
    /// The time that the leaf's description states, in whole seconds.
    pub timeout_seconds: u32,
}

/// The details of `unchanged_retry`: the reason that repeated, which the program refused as `usage`, and its fix.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct UnchangedRetry {
    /// The reason that repeated.
    #[schemars(with = "String")]
    reason: ProgramReason,
    /// That reason's fix.
    fix: &'static str,
}

impl UnchangedRetry {
    /// Returns the details of a repeat of `reason`, with its fix, or none where `reason` is not one of `usage`: no other refusal is given as an unchanged retry (command line §12).
    #[must_use]
    pub const fn of(reason: ProgramReason) -> Option<Self> {
        match reason.code() {
            Code::Usage => Some(Self {
                reason,
                fix: reason.fix(),
            }),
            Code::Generic
            | Code::NotFound
            | Code::Refused
            | Code::Unauthenticated
            | Code::InvalidInput
            | Code::Transient => None,
        }
    }

    /// Returns the reason that repeated.
    #[must_use]
    pub const fn reason(self) -> ProgramReason {
        self.reason
    }
}

/// The details of `reply_unread`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ReplyUnread {
    /// The reply's status, where it was read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<u32>,
}

/// The details of `document_refused`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct DocumentRefused {
    /// How many findings there are.
    pub count: u32,
    /// As many as fit (command line §10), in the check's order.
    pub findings: Vec<Finding>,
}

/// The details of `scenario_refused`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ScenarioRefused {
    /// How many scenarios do not fit.
    pub count: u32,
    /// As many as fit (command line §10), each by its file, with its name where one was read and each thing that does not fit.
    pub scenarios: Vec<RefusedScenario>,
}

/// The details of `not_passed`.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
pub struct NotPassed {
    /// How many scenarios passed.
    pub passed: u32,
    /// How many did not.
    pub not_passed: u32,
    /// As many of those that did not pass as fit (command line §10), each by its file, with how its rehearsal stopped and its differences.
    pub scenarios: Vec<NotPassedScenario>,
}
