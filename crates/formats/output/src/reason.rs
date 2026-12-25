// SPDX-License-Identifier: Apache-2.0
//! The reasons: every fixed name of why a request is refused that this build answers, in one list (API §4). A later server may add one, which a client takes by its class (API §9).
//!
//! Each reason has one status, one [`Class`], one [`Answers`], a title, a fix, the keys of its details, and the challenge that a reply refusing for it carries, where there is one. The title and the fix are the same each time, and stand in `reason/texts.rs`; what differs from one refusal to the next is in the details alone. A reason is added by a member of [`Reason`], its place in [`Reason::ALL`], and an arm in each `match` here and in `reason/texts.rs`, which the compiler asks for. The test `the_reasons_are_the_apis_table` holds the list to the table of `docs/spec/api.md` §4.
//!
//! A reason is listed here once the page states it, and a problem can be made of it once its details have a type, and `answer_refused`, whose details are a violation, once its route comes (see [`Refusal`](crate::Refusal)).

mod texts;

use serde::{Serialize, Serializer};

use crate::{Answers, Class};

/// The fixed name of why a request was refused.
///
/// # Examples
///
/// ```
/// use kinegraph_output::{Class, Reason};
///
/// let reason = Reason::Forbidden;
/// assert_eq!(reason.name(), "forbidden");
/// assert_eq!((reason.status(), reason.class()), (403, Class::Refused));
/// assert_eq!(reason.details(), ["permission", "role"]);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Reason {
    /// The request is to present a credential and presents none.
    Unauthenticated,
    /// Its credential fails a check.
    CredentialRefused,
    /// The server cannot read the identity provider's keys.
    KeysUnavailable,
    /// The origin rule refuses it.
    ForeignOrigin,
    /// Its method and its address name no route.
    UnknownRoute,
    /// What it names is not there, or not there for its principal: its principal has no role in the space, or what it names is not in the space; or, at the door, no live trigger of the space has the slug.
    NotFound,
    /// Its principal's role does not hold the permission that the request needs, or the request needs a credential for every space and its credential is for some.
    Forbidden,
    /// It names a media type that is not JSON.
    UnsupportedMediaType,
    /// Its body is longer than its route takes.
    TooLarge,
    /// Its body is not JSON, or nests deeper than 256; or, at a `POST` route other than the door, its body is no object, names a key twice in one object, lacks a member that its route needs, or holds one that its route does not take or does not take so.
    Malformed,
    /// Its `protocol` is a version that the server does not speak.
    VersionUnspoken,
    /// A start is refused.
    StartRefused,
    /// A deployment is refused.
    DeploymentRefused,
    /// It asks to delete the record of a run that is live.
    RunLive,
    /// It names no open approval and no held firing, or gives what it names an answer that is not one of its own.
    NotOpen,
    /// The `value` that it gives a question does not pass the question's `answer_schema`.
    AnswerRefused,
    /// At the door: its method is not among the trigger's.
    MethodNotAllowed,
    /// At the door: it does not prove its sender.
    SenderUnproven,
    /// The server could not finish what was asked, which may or may not have been done, or it holds as many requests open as it may.
    Unavailable,
    /// The server met a fault of its own.
    InternalError,
}

impl Reason {
    /// Every reason, in the order of the page's table.
    pub const ALL: [Self; 20] = [
        Self::Unauthenticated,
        Self::CredentialRefused,
        Self::KeysUnavailable,
        Self::ForeignOrigin,
        Self::UnknownRoute,
        Self::NotFound,
        Self::Forbidden,
        Self::UnsupportedMediaType,
        Self::TooLarge,
        Self::Malformed,
        Self::VersionUnspoken,
        Self::StartRefused,
        Self::DeploymentRefused,
        Self::RunLive,
        Self::NotOpen,
        Self::AnswerRefused,
        Self::MethodNotAllowed,
        Self::SenderUnproven,
        Self::Unavailable,
        Self::InternalError,
    ];

    /// The path under which the server answers the reasons, each at this and its name (API §2).
    pub const ADDRESS: &'static str = "/v1/reasons/";

    /// Returns the reason's name, as a problem writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Unauthenticated => "unauthenticated",
            Self::CredentialRefused => "credential_refused",
            Self::KeysUnavailable => "keys_unavailable",
            Self::ForeignOrigin => "foreign_origin",
            Self::UnknownRoute => "unknown_route",
            Self::NotFound => "not_found",
            Self::Forbidden => "forbidden",
            Self::UnsupportedMediaType => "unsupported_media_type",
            Self::TooLarge => "too_large",
            Self::Malformed => "malformed",
            Self::VersionUnspoken => "version_unspoken",
            Self::StartRefused => "start_refused",
            Self::DeploymentRefused => "deployment_refused",
            Self::RunLive => "run_live",
            Self::NotOpen => "not_open",
            Self::AnswerRefused => "answer_refused",
            Self::MethodNotAllowed => "method_not_allowed",
            Self::SenderUnproven => "sender_unproven",
            Self::Unavailable => "unavailable",
            Self::InternalError => "internal_error",
        }
    }

    /// Returns the reason that has the name, or none where no reason has it.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|reason| reason.name() == name)
    }

    /// Returns the address at which the server answers the reason, which a problem writes as its `type`.
    #[must_use]
    pub fn address(self) -> String {
        format!("{}{}", Self::ADDRESS, self.name())
    }

    /// The least status of a reply that refuses: 400, the first of HTTP's client errors (RFC 9110 §15.5).
    pub const LEAST_STATUS: u16 = 400;

    /// The most status of a reply that refuses: 599, the last of HTTP's server errors (RFC 9110 §15.6).
    pub const MOST_STATUS: u16 = 599;

    /// Returns the status of a reply that refuses for the reason, from [`Reason::LEAST_STATUS`] to [`Reason::MOST_STATUS`].
    #[must_use]
    pub const fn status(self) -> u16 {
        match self {
            Self::Malformed | Self::VersionUnspoken => 400,
            Self::Unauthenticated | Self::CredentialRefused | Self::SenderUnproven => 401,
            Self::ForeignOrigin | Self::Forbidden => 403,
            Self::UnknownRoute | Self::NotFound => 404,
            Self::MethodNotAllowed => 405,
            Self::RunLive | Self::NotOpen => 409,
            Self::TooLarge => 413,
            Self::UnsupportedMediaType => 415,
            Self::StartRefused | Self::DeploymentRefused | Self::AnswerRefused => 422,
            Self::InternalError => 500,
            Self::KeysUnavailable | Self::Unavailable => 503,
        }
    }

    /// Returns the challenge that a reply refusing for the reason carries in its header `WWW-Authenticate`, or none. It is `Bearer` for the two 401s that API §3 gives, `unauthenticated` and `credential_refused`, as HTTP asks (API §4). `sender_unproven` is a 401 that the door gives, and carries none.
    #[must_use]
    pub const fn challenge(self) -> Option<&'static str> {
        match self {
            Self::Unauthenticated | Self::CredentialRefused => Some("Bearer"),
            Self::KeysUnavailable
            | Self::ForeignOrigin
            | Self::UnknownRoute
            | Self::NotFound
            | Self::Forbidden
            | Self::UnsupportedMediaType
            | Self::TooLarge
            | Self::Malformed
            | Self::VersionUnspoken
            | Self::StartRefused
            | Self::DeploymentRefused
            | Self::RunLive
            | Self::NotOpen
            | Self::AnswerRefused
            | Self::MethodNotAllowed
            | Self::SenderUnproven
            | Self::Unavailable
            | Self::InternalError => None,
        }
    }

    /// Returns the reason's class.
    #[must_use]
    pub const fn class(self) -> Class {
        match self {
            Self::Unauthenticated | Self::CredentialRefused | Self::SenderUnproven => {
                Class::Unauthenticated
            }
            Self::UnknownRoute | Self::NotFound => Class::NotFound,
            Self::UnsupportedMediaType
            | Self::TooLarge
            | Self::Malformed
            | Self::VersionUnspoken
            | Self::MethodNotAllowed => Class::InvalidInput,
            Self::ForeignOrigin
            | Self::Forbidden
            | Self::StartRefused
            | Self::DeploymentRefused
            | Self::RunLive
            | Self::NotOpen
            | Self::AnswerRefused => Class::Refused,
            Self::KeysUnavailable | Self::Unavailable => Class::Transient,
            Self::InternalError => Class::Generic,
        }
    }

    /// Returns who can clear a refusal for the reason: `server` for `forbidden` and `internal_error`, where nothing that the caller changes clears it, and `caller` for every other.
    #[must_use]
    pub const fn answers(self) -> Answers {
        match self {
            Self::Forbidden | Self::InternalError => Answers::Server,
            Self::Unauthenticated
            | Self::CredentialRefused
            | Self::KeysUnavailable
            | Self::ForeignOrigin
            | Self::UnknownRoute
            | Self::NotFound
            | Self::UnsupportedMediaType
            | Self::TooLarge
            | Self::Malformed
            | Self::VersionUnspoken
            | Self::StartRefused
            | Self::DeploymentRefused
            | Self::RunLive
            | Self::NotOpen
            | Self::AnswerRefused
            | Self::MethodNotAllowed
            | Self::SenderUnproven
            | Self::Unavailable => Answers::Caller,
        }
    }

    /// Returns the keys that a refusal for the reason may write in its details, in the page's order. A reason that states none has none.
    #[must_use]
    pub const fn details(self) -> &'static [&'static str] {
        match self {
            Self::CredentialRefused => &["check"],
            Self::Forbidden => &["permission", "role"],
            Self::TooLarge => &["limit_bytes"],
            Self::Malformed => &["at", "expected", "found"],
            Self::VersionUnspoken => &["speaks"],
            Self::StartRefused => &["step", "violation"],
            Self::DeploymentRefused => &["stage", "reasons"],
            Self::AnswerRefused => &["violation"],
            Self::SenderUnproven => &["step"],
            Self::Unauthenticated
            | Self::KeysUnavailable
            | Self::ForeignOrigin
            | Self::UnknownRoute
            | Self::NotFound
            | Self::UnsupportedMediaType
            | Self::RunLive
            | Self::NotOpen
            | Self::MethodNotAllowed
            | Self::Unavailable
            | Self::InternalError => &[],
        }
    }
}

impl Serialize for Reason {
    /// Writes the reason as its name.
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.name())
    }
}
