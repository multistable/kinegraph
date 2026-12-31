// SPDX-License-Identifier: Apache-2.0
//! What the program prints for an invocation: its line, of the form of command line §2, with the codes and the reasons of its refusals (command line §4, §5), and the events of a leaf that stays (command line §1 item 5).

mod asked;
mod code;
mod details;
mod event;
mod printed;
mod program_reason;
mod project;
mod read;
mod refusal;
mod result;
mod said;
mod scenarios;
mod schema;
mod setting;
mod text;

pub use asked::{LaterPlace, Named, NextAction, ServerAsked, Source, SpaceAsked};
pub use code::Code;
pub use details::{
    CredentialSource, CredentialUnusable, CredentialWhy, DocumentRefused, FileRefused,
    FileUnreadable, InvalidArgument, InvalidVariable, InvalidWord, LeafTimedOut, ListenRefused,
    ListenWhy, NoFile, NotConverted, NotConvertedWhy, NotPassed, ReplyUnread, RunnerRefused,
    ScenarioRefused, ServerUnreachable, ServerUnverified, SettingsRefused, UnchangedRetry,
    Unconfirmed, UnknownLeaf, UnknownOption, UnreachableWhy,
};
pub use event::{
    CheckedEvent, Deployed, DeployedEvent, DevReady, ENDING, End, Ended, Event, EventName,
    HEARTBEAT, Heartbeat, Readied, Ready, RefusedEvent, ReloadedEvent, SaidEvent, SaidStream,
    ServeReady, WorkerEvent,
};
pub use printed::{Line, Unmade};
pub use program_reason::ProgramReason;
pub use project::{LockStale, ManifestsNotGiven, NoKind, NotGivenWhy, PathTaken, ProjectRefused};
pub use read::NotALine;
pub use refusal::ProgramRefusal;
pub use result::{
    ChangeWord, Checked, Converted, ConvertedChange, ConvertedLeft, ConvertedWhat, CutChanges,
    CutRecord, CutRun, DeployResult, DeploymentResult, FirstWord, Group, KindFrom, LeafItem,
    LeafResult, LeftWhat, ListedKind, ListedKinds, Listing, LockedKinds, Migrated, NewFile,
    PlanResult, ReadResult, ShownKind, Tested, Version, WrittenProject,
};
pub use said::{LineError, LineReason, Out, Ran, Refused, Said};
pub use scenarios::{NotPassedScenario, RefusedScenario};
pub use setting::{Layer, SettingRefusal};
pub use text::{Unwritten, written_bytes, written_json};
