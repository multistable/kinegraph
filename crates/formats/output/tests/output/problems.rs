// SPDX-License-Identifier: Apache-2.0
//! What a problem writes, against its reason and against the schema that the crate writes for it.

use std::num::NonZeroU8;

use access::{Check, Permission, Role};
use found::Found;
use graphs::WorkflowName;
use kinegraph_output::{
    CredentialRefusedDetails, ForbiddenDetails, MalformedDetails, MalformedFound, Problem, Reason,
    Refusal, SenderUnprovenDetails, TooLargeDetails, VersionUnspokenDetails, generated,
};
use pointer::Pointer;
use releases::GivenReason;
use runs::{StartRefusal, StartStep, Violation};
use serde_json::{Value, json};

use crate::schemas::complaints_at;

/// Where the crate writes the schema of a problem.
pub(crate) const SCHEMA: &str = "contracts/schemas/problem.v1.json";

/// The reason that the registry lists and of which no code can make a problem yet: `answer_refused` waits for its route.
pub(crate) const NOT_YET: [Reason; 1] = [Reason::AnswerRefused];

/// Returns a refusal for the reason, with every key of details that the reason states, or none where no problem can be made of the reason.
fn refusal(reason: Reason) -> Option<Refusal> {
    Some(match reason {
        Reason::Unauthenticated => Refusal::Unauthenticated,
        Reason::CredentialRefused => Refusal::CredentialRefused(CredentialRefusedDetails {
            check: Check::Listed,
        }),
        Reason::KeysUnavailable => Refusal::KeysUnavailable,
        Reason::ForeignOrigin => Refusal::ForeignOrigin,
        Reason::UnknownRoute => Refusal::UnknownRoute,
        Reason::NotFound => Refusal::NotFound,
        Reason::Forbidden => Refusal::Forbidden(ForbiddenDetails {
            permission: Permission::HandIn,
            role: Some(Role::Viewer),
        }),
        Reason::UnsupportedMediaType => Refusal::UnsupportedMediaType,
        Reason::TooLarge => Refusal::TooLarge(TooLargeDetails {
            limit_bytes: 2_097_152,
        }),
        Reason::Malformed => Refusal::Malformed(MalformedDetails {
            at: Pointer::root().key("limit"),
            expected: "an integer from 1 to 100".to_owned(),
            found: MalformedFound::Kind(Found::String),
        }),
        Reason::VersionUnspoken => {
            Refusal::VersionUnspoken(VersionUnspokenDetails { speaks: vec![1] })
        }
        Reason::RunLive => Refusal::RunLive,
        Reason::NotOpen => Refusal::NotOpen,
        Reason::MethodNotAllowed => Refusal::MethodNotAllowed,
        Reason::SenderUnproven => Refusal::SenderUnproven(SenderUnprovenDetails {
            step: NonZeroU8::new(7),
        }),
        Reason::Unavailable => Refusal::Unavailable,
        Reason::InternalError => Refusal::InternalError,
        Reason::DeploymentRefused => Refusal::DeploymentRefused(releases::Refusal::Given {
            reasons: vec![GivenReason::NameTwice {
                workflows: vec![WorkflowName("refund".to_owned())],
            }],
        }),
        Reason::StartRefused => Refusal::StartRefused(StartRefusal {
            step: StartStep::Input,
            violation: Some(Violation {
                at: Pointer::root().key("cents"),
                expected: "an integer".to_owned(),
                found: Found::String,
            }),
        }),
        Reason::AnswerRefused => return None,
    })
}

/// Returns the problem of the reason as JSON, written from a refusal with every key of details that the reason states, or none where no problem can be made of the reason.
pub(crate) fn written(reason: Reason) -> Option<Value> {
    serde_json::to_value(Problem::from(refusal(reason)?)).ok()
}

/// A problem is made of every reason but `answer_refused`, which waits for its route, and each refusal is of the reason that it is made for.
///
/// Scenario: a refusal is made for each reason that the registry lists.
///
/// Expected behavior:
/// - one is made for each reason but `answer_refused`;
/// - each gives the reason that it was made for, and so does its problem's status.
#[test]
fn a_problem_is_made_of_every_reason_but_one() {
    let mut none = Vec::new();
    for reason in Reason::ALL {
        match refusal(reason) {
            Some(made) => {
                assert_eq!(made.reason(), reason);
                assert_eq!(Problem::from(made).status(), reason.status());
            }
            None => none.push(reason),
        }
    }

    assert_eq!(none, NOT_YET);
}

/// A problem writes its seven members in the page's order, each its reason's, and details under its reason's keys alone.
///
/// Scenario: the problem of each reason of which one can be made is written as JSON, with every key of details that the reason states; and those of `forbidden`, `sender_unproven` and `start_refused` with the key that may be left out left out.
///
/// Expected behavior:
/// - each holds `type`, `status`, `title`, `code`, `reason`, `details` and `fix`, in that order, and nothing else;
/// - its `type` is `/v1/reasons/` and the reason, and its status, title, class, reason and fix are the reason's;
/// - its details hold the keys that the reason states, in the page's order, and an empty object where it states none;
/// - a key that is left out is not written, not even as null.
#[test]
fn a_problem_writes_its_reasons_keys_alone() {
    for reason in Reason::ALL
        .into_iter()
        .filter(|reason| !NOT_YET.contains(reason))
    {
        let problem = written(reason).unwrap();

        let members: Vec<&String> = problem.as_object().unwrap().keys().collect();
        assert_eq!(
            members,
            [
                "type", "status", "title", "code", "reason", "details", "fix"
            ]
        );
        assert_eq!(problem["type"], format!("/v1/reasons/{}", reason.name()));
        assert_eq!(problem["status"], reason.status());
        assert_eq!(problem["title"], reason.title());
        assert_eq!(problem["code"], reason.class().name());
        assert_eq!(problem["reason"], reason.name());
        assert_eq!(problem["fix"], reason.fix());
        let keys: Vec<&String> = problem["details"].as_object().unwrap().keys().collect();
        assert_eq!(keys, reason.details(), "{}", reason.name());
    }
    let bare = [
        Refusal::Forbidden(ForbiddenDetails {
            permission: Permission::Read,
            role: None,
        }),
        Refusal::SenderUnproven(SenderUnprovenDetails { step: None }),
        Refusal::StartRefused(StartRefusal {
            step: StartStep::Workflow,
            violation: None,
        }),
    ];
    let [forbidden, unproven, start] =
        bare.map(|made| serde_json::to_value(Problem::from(made)).unwrap());
    assert_eq!(forbidden["details"], json!({"permission": "read"}));
    assert_eq!(unproven["details"], json!({}));
    assert_eq!(start["details"], json!({"step": "workflow"}));
}

/// The problem of each reason passes the schema, and so do one of a reason that the schema does not know and one whose details hold a member that it does not know.
///
/// Scenario: the problem of each reason of which one can be made is validated against `contracts/schemas/problem.v1.json`; so is a problem of a reason that a later version could add, with details of its own; and so is the problem of `start_refused` with one more member in its violation, which a type of another context states and closes for its own readers.
///
/// Expected behavior:
/// - none has a complaint.
#[test]
fn every_problem_passes_its_schema() {
    for reason in Reason::ALL
        .into_iter()
        .filter(|reason| !NOT_YET.contains(reason))
    {
        assert_eq!(
            complaints_at(SCHEMA, &written(reason).unwrap()),
            Ok(Vec::new()),
            "{}",
            reason.name()
        );
    }
    let later = json!({
        "type": "/v1/reasons/gone",
        "status": 410,
        "title": "It is gone.",
        "code": "not_found",
        "reason": "gone",
        "details": {"since": 3},
        "fix": "Ask for another.",
    });
    assert_eq!(complaints_at(SCHEMA, &later), Ok(Vec::new()));
    let mut wider = written(Reason::StartRefused).unwrap();
    wider["details"]["violation"]["hint"] = json!("a later member");
    assert_eq!(complaints_at(SCHEMA, &wider), Ok(Vec::new()));
}

/// A problem that does not keep to its reason fails the schema.
///
/// Scenario: the problem of `forbidden`, and once each those of `credential_refused` and of `start_refused`, are planted with one fault at a time: another status, another class, another address, a key of its details taken out, a permission that is none, a check that is none, a refused start's step taken out, a member taken out, and a class that is none for a reason that the schema does not know.
///
/// Expected behavior:
/// - each planted problem has a complaint.
#[test]
fn a_problem_that_breaks_its_reason_fails_the_schema() {
    let forbidden = written(Reason::Forbidden).unwrap();
    let refused = written(Reason::CredentialRefused).unwrap();
    let start = written(Reason::StartRefused).unwrap();
    let plant = |mut problem: Value, pointer: &str, value: Option<Value>| {
        let (parent, key) = pointer.rsplit_once('/').unwrap();
        let object = problem
            .pointer_mut(parent)
            .unwrap()
            .as_object_mut()
            .unwrap();
        match value {
            Some(value) => object.insert(key.to_owned(), value),
            None => object.remove(key),
        };
        problem
    };
    let mut later = plant(forbidden.clone(), "/reason", Some(json!("gone")));
    later = plant(later, "/type", Some(json!("/v1/reasons/gone")));
    let planted = [
        plant(forbidden.clone(), "/status", Some(json!(404))),
        plant(forbidden.clone(), "/code", Some(json!("transient"))),
        plant(
            forbidden.clone(),
            "/type",
            Some(json!("/v1/reasons/not_found")),
        ),
        plant(forbidden.clone(), "/details/permission", None),
        plant(forbidden.clone(), "/details/permission", Some(json!("fly"))),
        plant(refused, "/details/check", Some(json!("password"))),
        plant(start, "/details/step", None),
        plant(forbidden, "/fix", None),
        plant(later, "/code", Some(json!("lost"))),
    ];

    for problem in planted {
        assert_ne!(complaints_at(SCHEMA, &problem), Ok(Vec::new()), "{problem}");
    }
}

/// A problem of a reason that the schema does not know is still held to the form of its members: the address, the status and the reason's name.
///
/// Scenario: a problem of the reason `gone`, which no clause of the schema names and which passes it, is planted with one fault at a time: an address of another form, a status of 200 and of 600, and a name with a capital.
///
/// Expected behavior:
/// - each planted problem has a complaint, which only the member's own form can give.
#[test]
fn a_problem_of_a_later_reason_keeps_the_form_of_its_members() {
    let later = json!({
        "type": "/v1/reasons/gone",
        "status": 410,
        "title": "It is gone.",
        "code": "not_found",
        "reason": "gone",
        "details": {},
        "fix": "Ask for another.",
    });
    assert_eq!(complaints_at(SCHEMA, &later), Ok(Vec::new()));

    for (member, value) in [
        ("type", json!("/v2/reasons/gone")),
        ("status", json!(200)),
        ("status", json!(600)),
        ("reason", json!("Gone")),
    ] {
        let mut planted = later.clone();
        planted[member] = value;
        assert_ne!(complaints_at(SCHEMA, &planted), Ok(Vec::new()), "{planted}");
    }
}

/// The schema binds the status, the class and the details of each reason of which a problem can be made, and of no other.
///
/// Scenario: the clauses of the generated schema that each name one reason are read.
///
/// Expected behavior:
/// - they name the reasons of which a problem can be made, in the registry's order: every reason but the one.
#[test]
fn the_schema_binds_the_reasons_of_which_a_problem_can_be_made() {
    let schema: Value = serde_json::from_str(
        &generated()
            .into_iter()
            .find(|file| file.path == SCHEMA)
            .unwrap()
            .text,
    )
    .unwrap();

    let bound: Vec<&str> = schema["allOf"]
        .as_array()
        .unwrap()
        .iter()
        .map(|clause| {
            clause["if"]["properties"]["reason"]["const"]
                .as_str()
                .unwrap()
        })
        .collect();
    let made: Vec<&str> = Reason::ALL
        .into_iter()
        .filter(|reason| refusal(*reason).is_some())
        .map(Reason::name)
        .collect();
    assert_eq!(bound, made);
}
