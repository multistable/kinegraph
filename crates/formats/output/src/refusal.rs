// SPDX-License-Identifier: Apache-2.0
//! A refusal that a server can give: a reason, with its details typed.
//!
//! A [`Refusal`] is the one way to make a [`Problem`](crate::Problem), so a problem holds a reason of the list, with its status and its class, and details under that reason's keys alone (API §10, H2). One reason has no case here, and no problem can be made of it: `answer_refused`, whose details are runs' violation, and which waits for the route that answers a question. The details of two reasons are another context's words, each in that context's own type: `start_refused`'s are runs' refusal of a start, and `deployment_refused`'s are releases' refusal of a deployment.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::num::NonZeroU32;

use access::{Check, Permission, Role};
use found::Found;
use graphs::Unspoken;
use pointer::Pointer;
use releases::{LabelName, Labels};
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Serialize, Serializer};
use serde_json::{Map, Value};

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
    /// A start is refused, with the step of its judging that refused it, and the violation where there is one (starts §2).
    StartRefused(runs::StartRefusal),
    /// A deployment is refused, with the stage that refused it and each reason of that stage (deployments §8).
    DeploymentRefused(releases::Refusal),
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
            Self::StartRefused(_) => Reason::StartRefused,
            Self::DeploymentRefused(_) => Reason::DeploymentRefused,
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
    /// The kind of value that is there, or `not JSON` where the body is not JSON.
    pub found: MalformedFound,
}

impl MalformedDetails {
    /// Returns the details of the first label of `body`, in the order of the names, whose text [`Labels`] does not take, since it holds U+0000 (starts §1) or is past a value's bound (bounds §1): the label's place under `/labels`, the whole form of a label's text as what was expected, no U+0000 and at most [`Labels::MOST_TEXT_BYTES`] bytes written as JSON with its quotes, and a string as what was found; none where [`Labels`] takes each text. It is asked of a body that its schema passed, so each name is a label's and each text a text; one that is not is left to the type's reading. The schema states that a text holds no U+0000, and cannot state the bound, since it counts characters: so of a body that it passed, what is found is past the bound. A call whose body holds a run's labels or a deployment's gives this between its schema and its type.
    #[must_use]
    pub fn label_out_of_form(body: &Map<String, Value>) -> Option<Self> {
        let labels = body.get("labels")?.as_object()?;
        let mut named: Vec<(&String, &str)> = (labels.iter())
            .filter_map(|(name, text)| Some((name, text.as_str()?)))
            .collect();
        named.sort_unstable();
        let (name, _) = named.into_iter().find(|(name, text)| {
            name.parse::<LabelName>().is_ok_and(|label| {
                Labels::new(BTreeMap::from([(label, (*text).to_owned())])).is_none()
            })
        })?;
        Some(Self {
            at: Pointer::root().key("labels").key(name),
            expected: format!(
                "text with no U+0000, of at most {} bytes written as JSON with its quotes",
                Labels::MOST_TEXT_BYTES
            ),
            found: MalformedFound::Kind(Found::String),
        })
    }
}

/// What `malformed` found at its position: the kind of value that is there, said as a violation says it (types §2.5), or `not JSON` where the body is not JSON (API §4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MalformedFound {
    /// The kind of value that is there: one of JSON's six, or `missing` where a member that the route needs, or the whole body, is not there. It is written as `Found`'s word.
    Kind(Found),
    /// The body is not JSON. It is written as [`MalformedFound::NOT_JSON`].
    NotJson,
}

impl MalformedFound {
    /// The text that says that the body is not JSON, which the case [`MalformedFound::NotJson`] writes and its schema states.
    pub const NOT_JSON: &'static str = "not JSON";
}

impl Serialize for MalformedFound {
    /// Writes `Found`'s word for a kind, and [`MalformedFound::NOT_JSON`] for a body that is not JSON.
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Kind(found) => found.serialize(serializer),
            Self::NotJson => serializer.serialize_str(Self::NOT_JSON),
        }
    }
}

impl JsonSchema for MalformedFound {
    fn schema_name() -> Cow<'static, str> {
        "MalformedFound".into()
    }

    /// States the two cases: a reference to `Found`, whose seven words it writes, and the one text [`MalformedFound::NOT_JSON`].
    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        let mut kind = generator.subschema_for::<Found>();
        kind.insert(
            "description".to_owned(),
            "The kind of value that is there: one of JSON's six, or `missing` where a member that the route needs, or the whole body, is not there.".into(),
        );
        json_schema!({
            "description": "What `malformed` found at its position: the kind of value that is there, said as a violation says it (types §2.5), or `not JSON` where the body is not JSON (API §4).",
            "anyOf": [
                kind,
                {
                    "description": "The body is not JSON.",
                    "type": "string",
                    "const": Self::NOT_JSON,
                },
            ],
        })
    }
}

/// The details of `version_unspoken`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct VersionUnspokenDetails {
    /// The versions of the protocol that the server speaks.
    speaks: Vec<u32>,
}

impl From<Unspoken> for VersionUnspokenDetails {
    /// Makes the details from an [`Unspoken`], the one way to make them, so that the versions that they list are those that this build speaks.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphs::Unspoken;
    /// use kinegraph_output::VersionUnspokenDetails;
    ///
    /// let details = VersionUnspokenDetails::from(Unspoken);
    /// assert_eq!(serde_json::to_value(details).unwrap(), serde_json::json!({"speaks": [1]}));
    /// ```
    fn from(unspoken: Unspoken) -> Self {
        Self {
            speaks: unspoken.speaks(),
        }
    }
}

/// The details of `sender_unproven`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct SenderUnprovenDetails {
    /// The number of the step that did not hold, where the proof has steps (starts §4.2).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<NonZeroU32>,
}
