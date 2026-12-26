// SPDX-License-Identifier: Apache-2.0
//! What a problem writes, against its reason and against the schema that the crate writes for it; and the texts that hold the readers of a problem and of the line to the form of a reason's name.

use std::num::NonZeroU32;

use access::{Check, Permission, Role};
use found::Found;
use graphs::{Unspoken, WorkflowName};
use kinegraph_output::{
    CredentialRefusedDetails, ForbiddenDetails, MalformedDetails, MalformedFound, Problem, Reason,
    Refusal, SenderUnprovenDetails, TooLargeDetails, VersionUnspokenDetails,
};
use pointer::Pointer;
use releases::{AloneReason, GivenReason, Refusal as Deployment};
use runs::{StartRefusal, StartStep, Violation};
use serde_json::{Value, json};

use crate::refusals::refusals;
use crate::schemas::{complaints_at, planted_findings, schema_at, with};

/// Where the crate writes the schema of a problem.
pub(crate) const SCHEMA: &str = "contracts/schemas/problem.v1.json";

/// The reason that the registry lists and of which no code can make a problem yet: `answer_refused` waits for its route.
pub(crate) const NOT_YET: [Reason; 1] = [Reason::AnswerRefused];

/// Returns every text of at most four characters, each of `a`, `z`, `_`, `A`, `1`, `-` and `é`, the empty text among them, 2,801 in all: the texts by which the problem's reader and the line's reader are each held to the schema's form of a reason's name.
pub(crate) fn texts_of_at_most_four_characters() -> Vec<String> {
    let mut texts = vec![String::new()];
    let mut longer = vec![String::new()];
    for _ in 0..4 {
        longer = longer
            .iter()
            .flat_map(|text| {
                ['a', 'z', '_', 'A', '1', '-', 'é'].map(|next| format!("{text}{next}"))
            })
            .collect();
        texts.extend(longer.iter().cloned());
    }
    texts
}

/// Returns the problem of a reason that a later version could add, `gone`, with no details: the schema takes it and names it in no clause.
pub(crate) fn gone() -> Value {
    json!({
        "type": "/v1/reasons/gone",
        "status": 410,
        "title": "It is gone.",
        "code": "not_found",
        "reason": "gone",
        "details": {},
        "fix": "Ask for another.",
    })
}

/// Returns the problem of `gone`, a reason that a later version could add, with a detail of its own.
pub(crate) fn gone_since() -> Value {
    with(&gone(), "", "details", Some(json!({"since": 3})))
}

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
        Reason::VersionUnspoken => Refusal::VersionUnspoken(VersionUnspokenDetails::from(Unspoken)),
        Reason::RunLive => Refusal::RunLive,
        Reason::NotOpen => Refusal::NotOpen,
        Reason::MethodNotAllowed => Refusal::MethodNotAllowed,
        Reason::SenderUnproven => Refusal::SenderUnproven(SenderUnprovenDetails {
            step: NonZeroU32::new(7),
        }),
        Reason::Unavailable => Refusal::Unavailable,
        Reason::InternalError => Refusal::InternalError,
        Reason::DeploymentRefused => Refusal::DeploymentRefused(releases::Refusal::Given {
            reasons: vec![GivenReason::NameTwice {
                workflows: vec![WorkflowName::written("refund").unwrap()],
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

/// The details of `version_unspoken` list the versions that this build speaks: 1 alone.
///
/// Scenario: the problem of `version_unspoken` is written as JSON.
///
/// Expected behavior:
/// - its details are `{"speaks": [1]}`.
#[test]
fn an_unspoken_version_s_details_list_the_one_spoken() {
    let problem = written(Reason::VersionUnspoken).unwrap();

    assert_eq!(problem["details"], json!({"speaks": [1]}));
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
    assert_eq!(complaints_at(SCHEMA, &gone_since()), Ok(Vec::new()));
    let mut wider = written(Reason::StartRefused).unwrap();
    wider["details"]["violation"]["hint"] = json!("a later member");
    assert_eq!(complaints_at(SCHEMA, &wider), Ok(Vec::new()));
}

/// A problem that does not keep to its reason fails the schema; a word that this build does not write, in a set that no page calls closed, is no fault, as a later build may add it (versions §2).
///
/// Scenario: the problem of `forbidden`, and once each those of `credential_refused` and of `start_refused`, are planted with one fault at a time: another status, another class, another address, a key of its details taken out, a refused start's step taken out, a member taken out, and a class that is none for a reason that the schema does not know. Then the problem of `forbidden` is given a permission that this build does not know, and that of `credential_refused` a check that it does not know.
///
/// Expected behavior:
/// - each planted problem has a complaint;
/// - each problem with a later word has none.
#[test]
fn a_problem_that_breaks_its_reason_fails_the_schema() {
    let forbidden = written(Reason::Forbidden).unwrap();
    let refused = written(Reason::CredentialRefused).unwrap();
    let start = written(Reason::StartRefused).unwrap();
    let later = with(&forbidden, "", "reason", Some(json!("gone")));
    let later = with(&later, "", "type", Some(json!("/v1/reasons/gone")));
    let planted = [
        with(&forbidden, "", "status", Some(json!(404))),
        with(&forbidden, "", "code", Some(json!("transient"))),
        with(&forbidden, "", "type", Some(json!("/v1/reasons/not_found"))),
        with(&forbidden, "/details", "permission", None),
        with(&start, "/details", "step", None),
        with(&forbidden, "", "fix", None),
        with(&later, "", "code", Some(json!("lost"))),
    ];
    let later_words = [
        with(&forbidden, "/details", "permission", Some(json!("fly"))),
        with(&refused, "/details", "check", Some(json!("password"))),
    ];

    for problem in planted {
        assert_ne!(complaints_at(SCHEMA, &problem), Ok(Vec::new()), "{problem}");
    }
    for problem in later_words {
        assert_eq!(complaints_at(SCHEMA, &problem), Ok(Vec::new()), "{problem}");
    }
}

/// A finding that a problem holds keeps its form: its place in a file whole or not at all, its line and its column each from 1 to 4,294,967,295, and its rule written as a rule's name.
///
/// Scenario: the problem of `deployment_refused` whose refusal holds a document refused for one finding is given a place in a file at line and column 1, and at line and column 4,294,967,295; then it is planted with one fault at a time in that finding, each one member away from a value that passes: `file` alone; the place at the most with no `column`, and at line 4,294,967,296; the place at the least at column 0; no `rule`; and `rule` as `"Not-A-Name"`.
///
/// Expected behavior:
/// - the problem as it is written has no complaint, and none with its place at the least or at the most;
/// - each planted problem has a complaint.
#[test]
fn a_finding_that_a_problem_holds_keeps_its_form() {
    let refused = (refusals().into_iter())
        .find(|refusal| {
            matches!(
                refusal,
                Deployment::Alone { reasons } if matches!(reasons.first(), Some(AloneReason::DocumentRefused { workflows: _, finding: _ }))
            )
        })
        .unwrap();
    let problem = serde_json::to_value(Problem::from(Refusal::DeploymentRefused(refused))).unwrap();
    let (placed, planted) = planted_findings(&problem, "/details/reasons/0/finding");

    assert_eq!(complaints_at(SCHEMA, &problem), Ok(Vec::new()));
    for problem in placed {
        assert_eq!(complaints_at(SCHEMA, &problem), Ok(Vec::new()), "{problem}");
    }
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
    let later = gone();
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
    let schema = schema_at(SCHEMA).unwrap();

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
