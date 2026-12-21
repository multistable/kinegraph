// SPDX-License-Identifier: Apache-2.0
//! A refusal that a server can give: a reason, with its details typed.
//!
//! A [`Refusal`] is the one way to make a [`Problem`](crate::Problem), so a problem holds a reason of the list, with its status and its class, and details under that reason's keys alone (API §10, H2). Three reasons have no case here, and no problem can be made of them: `start_refused` and `deployment_refused`, whose details, a start's step and a deployment's stage, are another context's words with no type yet; and `answer_refused`, whose details are runs' violation, and which waits for the route that answers a question.

use std::num::NonZeroU8;

use access::{Check, Permission, Role};
use pointer::Pointer;
use schemars::JsonSchema;
use serde::Serialize;

use crate::Reason;

/// A refusal, by its reason and with what it says beyond it.
///
/// # Examples
///
/// ```
/// use access::{Permission, Role};
/// use kinegraph_output::{ForbiddenDetails, Reason, Refusal};
///
/// let refusal = Refusal::Forbidden(ForbiddenDetails {
///     permission: Permission::Deploy,
///     role: Some(Role::Viewer),
/// });
/// assert_eq!(refusal.reason(), Reason::Forbidden);
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The request is to present a credential and presents none.
    Unauthenticated,
    /// Its credential fails a check.
    CredentialRefused(CredentialRefusedDetails),
    /// The server cannot read the identity provider's keys.
    KeysUnavailable,
    /// The origin rule refuses it.
    ForeignOrigin,
    /// Its method and its address name no route.
    UnknownRoute,
    /// What it names is not there, or not there for its principal.
    NotFound,
    /// Its principal's role does not hold the permission that the request needs, or the request needs a credential for every space and its credential is for some.
    Forbidden(ForbiddenDetails),
    /// It names a media type that is not JSON.
    UnsupportedMediaType,
    /// Its body is longer than its route takes.
    TooLarge(TooLargeDetails),
    /// Its body is not a JSON object that holds what its route takes and nothing else.
    Malformed(MalformedDetails),
    /// Its `protocol` is a version that the server does not speak.
    VersionUnspoken(VersionUnspokenDetails),
    /// It asks to delete the record of a run that is live.
    RunLive,
    /// It names no open approval and no held firing, or gives what it names an answer that is not one of its own.
    NotOpen,
    /// At the door: its method is not among the trigger's.
    MethodNotAllowed,
    /// At the door: it does not prove its sender.
    SenderUnproven(SenderUnprovenDetails),
    /// The server could not finish what was asked, which may or may not have been done, or it holds as many requests open as it may.
    Unavailable,
    /// The server met a fault of its own.
    InternalError,
}

impl Refusal {
    /// Returns the refusal's reason.
    #[must_use]
    pub const fn reason(&self) -> Reason {
        match self {
            Self::Unauthenticated => Reason::Unauthenticated,
            Self::CredentialRefused(_) => Reason::CredentialRefused,
            Self::KeysUnavailable => Reason::KeysUnavailable,
            Self::ForeignOrigin => Reason::ForeignOrigin,
            Self::UnknownRoute => Reason::UnknownRoute,
            Self::NotFound => Reason::NotFound,
            Self::Forbidden(_) => Reason::Forbidden,
            Self::UnsupportedMediaType => Reason::UnsupportedMediaType,
            Self::TooLarge(_) => Reason::TooLarge,
            Self::Malformed(_) => Reason::Malformed,
            Self::VersionUnspoken(_) => Reason::VersionUnspoken,
            Self::RunLive => Reason::RunLive,
            Self::NotOpen => Reason::NotOpen,
            Self::MethodNotAllowed => Reason::MethodNotAllowed,
            Self::SenderUnproven(_) => Reason::SenderUnproven,
            Self::Unavailable => Reason::Unavailable,
            Self::InternalError => Reason::InternalError,
        }
    }
}

/// The details of `credential_refused`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct CredentialRefusedDetails {
    /// The check that the credential fails. Nothing is said of what was expected, nor of what the credential holds.
    pub check: Check,
}

/// The details of `forbidden`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ForbiddenDetails {
    /// The permission that the request needs.
    pub permission: Permission,
    /// The principal's role in the space. Where a route names no space, it is there only where the credential is for every space.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<Role>,
}

/// The details of `too_large`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct TooLargeDetails {
    /// The most bytes that the route takes in a body.
    pub limit_bytes: u64,
}

/// The details of `malformed`, said as a violation says them (types §2.5). They never hold the value.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct MalformedDetails {
    /// A JSON Pointer (RFC 6901) to the position in the body, empty where the whole body is meant.
    pub at: Pointer,
    /// What the route takes there.
    pub expected: String,
    /// The kind of value that is there; `missing` where a member that the route needs, or the whole body, is not there; or `not JSON` where the body is not JSON.
    pub found: String,
}

/// The details of `version_unspoken`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct VersionUnspokenDetails {
    /// The versions of the protocol that the server speaks.
    pub speaks: Vec<u32>,
}

/// The details of `sender_unproven`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct SenderUnprovenDetails {
    /// The number of the step that did not hold, where the proof has steps (starts §4.2).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<NonZeroU8>,
}
