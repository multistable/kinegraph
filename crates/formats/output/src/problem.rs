// SPDX-License-Identifier: Apache-2.0
//! A problem: the body of every reply that refuses, in the form of RFC 9457 (API §4).
//!
//! A [`Problem`] is made from a [`Refusal`] alone, and writes its seven members from the refusal's reason and details: so its status and its class are its reason's, and its details are under its reason's keys alone (API §10, H2). Its schema states the members, and for each reason of which a problem can be made, the status, the class and the details that go with it. A reason that the schema does not know is still a problem, which a client takes by its class (API §9), so the schema names no reason as the only ones.

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::ser::{SerializeMap, SerializeStruct};
use serde::{Serialize, Serializer};
use serde_json::{Value, json};

use crate::{
    Class, CredentialRefusedDetails, ForbiddenDetails, MalformedDetails, Reason, Refusal,
    SenderUnprovenDetails, TooLargeDetails, VersionUnspokenDetails,
};

/// The body of a reply that refuses.
///
/// # Examples
///
/// ```
/// use kinegraph_output::{Problem, Refusal};
///
/// let problem = Problem::from(Refusal::UnknownRoute);
/// assert_eq!(problem.status(), 404);
/// let written = serde_json::to_value(&problem)?;
/// assert_eq!(written["type"], "/v1/reasons/unknown_route");
/// assert_eq!(written["code"], "not_found");
/// assert_eq!(written["details"], serde_json::json!({}));
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem(Refusal);

impl Problem {
    /// The media type of a problem's reply.
    pub const MEDIA_TYPE: &'static str = "application/problem+json";

    /// Returns the refusal that the problem writes.
    #[must_use]
    pub const fn refusal(&self) -> &Refusal {
        &self.0
    }

    /// Returns the status of the reply that carries the problem.
    #[must_use]
    pub const fn status(&self) -> u16 {
        self.0.reason().status()
    }
}

impl From<Refusal> for Problem {
    fn from(refusal: Refusal) -> Self {
        Self(refusal)
    }
}

impl Serialize for Problem {
    /// Writes the seven members, in the page's order.
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let reason = self.0.reason();
        let mut problem = serializer.serialize_struct("Problem", 7)?;
        problem.serialize_field("type", &reason.address())?;
        problem.serialize_field("status", &reason.status())?;
        problem.serialize_field("title", reason.title())?;
        problem.serialize_field("code", &reason.class())?;
        problem.serialize_field("reason", &reason)?;
        problem.serialize_field("details", &Details(&self.0))?;
        problem.serialize_field("fix", reason.fix())?;
        problem.end()
    }
}

/// A refusal's details, as a problem writes them: the typed details of its case, or an empty object.
struct Details<'a>(&'a Refusal);

impl Serialize for Details<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self.0 {
            Refusal::CredentialRefused(details) => details.serialize(serializer),
            Refusal::Forbidden(details) => details.serialize(serializer),
            Refusal::TooLarge(details) => details.serialize(serializer),
            Refusal::Malformed(details) => details.serialize(serializer),
            Refusal::VersionUnspoken(details) => details.serialize(serializer),
            Refusal::StartRefused(refusal) => refusal.serialize(serializer),
            Refusal::DeploymentRefused(refusal) => refusal.serialize(serializer),
            Refusal::SenderUnproven(details) => details.serialize(serializer),
            Refusal::Unauthenticated
            | Refusal::KeysUnavailable
            | Refusal::ForeignOrigin
            | Refusal::UnknownRoute
            | Refusal::NotFound
            | Refusal::UnsupportedMediaType
            | Refusal::RunLive
            | Refusal::NotOpen
            | Refusal::MethodNotAllowed
            | Refusal::Unavailable
            | Refusal::InternalError => serializer.serialize_map(Some(0))?.end(),
        }
    }
}

/// A reason's name, as a problem, the line and the list of reasons write it: lower-case words joined by `_`, the form of a finding's rule too. [`is_a_reasons_name`] reads the same form, for a problem and a line that are read.
pub(crate) const REASON_PATTERN: &str = graphs::LOWER_WORDS_PATTERN;

/// Returns whether the text is a reason's name, as [`REASON_PATTERN`] writes one: words of `a` to `z`, each joined to the next by one underscore. The reader of a problem and the reader of the line each refuse a reason that is not one.
pub(crate) fn is_a_reasons_name(text: &str) -> bool {
    text.split('_')
        .all(|word| !word.is_empty() && word.bytes().all(|byte| byte.is_ascii_lowercase()))
}

impl JsonSchema for Problem {
    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("Problem")
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        let mut code = generator.subschema_for::<Class>();
        code.insert(
            "description".to_owned(),
            json!("The reason's class, which says what the client may do."),
        );
        let known: Vec<Value> = Reason::ALL
            .into_iter()
            .filter_map(|reason| {
                let details = details(reason, generator)?;
                Some(json!({
                    "if": {"properties": {"reason": {"const": reason.name()}}, "required": ["reason"]},
                    "then": {"properties": {
                        "type": {"const": reason.address()},
                        "status": {"const": reason.status()},
                        "code": {"const": reason.class().name()},
                        "details": details,
                    }},
                }))
            })
            .collect();
        json_schema!({
            "type": "object",
            "description": "The body of a reply that refuses, in the form of RFC 9457.",
            "properties": {
                "type": {
                    "type": "string",
                    "pattern": format!("^{}{}", Reason::ADDRESS, REASON_PATTERN.trim_start_matches('^')),
                    "description": "The address at which the server answers the reason.",
                },
                "status": {
                    "type": "integer",
                    "minimum": Reason::LEAST_STATUS,
                    "maximum": Reason::MOST_STATUS,
                    "description": "The reply's status.",
                },
                "title": {
                    "type": "string",
                    "description": "The reason's sentence, which is the same each time.",
                },
                "code": code,
                "reason": {
                    "type": "string",
                    "pattern": REASON_PATTERN,
                    "description": "The fixed name of why the request was refused.",
                },
                "details": {
                    "type": "object",
                    "description": "What this refusal says beyond its reason, under the keys that the reason states, and an empty object where it states none.",
                },
                "fix": {
                    "type": "string",
                    "description": "One sentence that says what the client does next, the same each time for a reason.",
                },
            },
            "required": ["type", "status", "title", "code", "reason", "details", "fix"],
            "allOf": known,
        })
    }
}

/// Returns the schema of a reason's details, as a problem of that reason writes them, or none for the reason of which no problem can be made yet: `answer_refused`, which waits for its route.
///
/// The problem's file closes no object, of the details nor of the problem: a client reads past a member that it does not know (API §1, §9), and the file is written with every object open (see `generated`). The schema that this type states closes none of its own, and states a type of another context as that context does: runs' violation is closed in it. That a problem writes the seven members, and details under its reason's keys alone, is held by the test `a_problem_writes_its_reasons_keys_alone`.
pub(crate) fn details(reason: Reason, generator: &mut SchemaGenerator) -> Option<Schema> {
    match reason {
        Reason::CredentialRefused => Some(generator.subschema_for::<CredentialRefusedDetails>()),
        Reason::Forbidden => Some(generator.subschema_for::<ForbiddenDetails>()),
        Reason::TooLarge => Some(generator.subschema_for::<TooLargeDetails>()),
        Reason::Malformed => Some(generator.subschema_for::<MalformedDetails>()),
        Reason::VersionUnspoken => Some(generator.subschema_for::<VersionUnspokenDetails>()),
        Reason::SenderUnproven => Some(generator.subschema_for::<SenderUnprovenDetails>()),
        Reason::StartRefused => Some(generator.subschema_for::<runs::StartRefusal>()),
        Reason::DeploymentRefused => Some(generator.subschema_for::<releases::Refusal>()),
        Reason::Unauthenticated
        | Reason::KeysUnavailable
        | Reason::ForeignOrigin
        | Reason::UnknownRoute
        | Reason::NotFound
        | Reason::UnsupportedMediaType
        | Reason::RunLive
        | Reason::NotOpen
        | Reason::MethodNotAllowed
        | Reason::Unavailable
        | Reason::InternalError => Some(json_schema!({"type": "object"})),
        Reason::AnswerRefused => None,
    }
}
