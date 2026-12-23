// SPDX-License-Identifier: Apache-2.0
//! What the program prints for an invocation: its line, of the form of command line §2, with the codes and the reasons of its refusals (command line §4, §5).

mod code;
mod details;
mod program_reason;
mod refusal;
mod setting;

pub use code::Code;
pub use details::{
    CredentialSource, CredentialUnusable, CredentialWhy, DocumentRefused, FileRefused,
    FileUnreadable, InvalidArgument, InvalidVariable, InvalidWord, LeafTimedOut, ListenRefused,
    ListenWhy, NoFile, NotPassed, ReplyUnread, ScenarioRefused, ServerUnreachable,
    ServerUnverified, SettingsRefused, UnchangedRetry, Unconfirmed, UnknownLeaf, UnknownOption,
    UnreachableWhy,
};
pub use program_reason::ProgramReason;
pub use refusal::ProgramRefusal;
pub use setting::{Layer, SettingRefusal};
