// SPDX-License-Identifier: Apache-2.0
//! H1 and H2: every request is judged in one order, and every refusal is a problem (API §10). A request that fails several steps is refused by the earliest, with the reply that it would get had it failed that step alone.

use access::Role;
use output::{Context, Reason};

use crate::served::{Asked, For, OTHER, OWN, PLANTED, bearer, in_production, problem_of};

/// A way in which a request fails one step of API §3's order; the steps are in the order's own, the three of the body among them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fault {
    /// Step 1: a credential that the settings do not list.
    Credential,
    /// Step 2: an address that names no call.
    Route,
    /// Step 3: a space in which the principal has no role.
    Space,
    /// Step 4: a role that does not hold the call's permission.
    Permission,
    /// Step 5: a media type that is not JSON.
    MediaType,
    /// Step 5: a body past the call's bound.
    Length,
    /// Step 5: a body that is no object.
    Object,
}

impl Fault {
    /// Every fault, in the order's own.
    const ALL: [Self; 7] = [
        Self::Credential,
        Self::Route,
        Self::Space,
        Self::Permission,
        Self::MediaType,
        Self::Length,
        Self::Object,
    ];

    /// The reason that a request with this fault alone is refused for.
    const fn reason(self) -> Reason {
        match self {
            Self::Credential => Reason::CredentialRefused,
            Self::Route => Reason::UnknownRoute,
            Self::Space => Reason::NotFound,
            Self::Permission => Reason::Forbidden,
            Self::MediaType => Reason::UnsupportedMediaType,
            Self::Length => Reason::TooLarge,
            Self::Object => Reason::Malformed,
        }
    }
}

/// Returns a request that fails the steps of `faults`, and passes every other: a call that needs `deploy`, asked in `north`, by the admin's credential for `north`, with an empty object for its body.
fn asked(faults: &[Fault]) -> Asked {
    let has = |fault| faults.contains(&fault);
    let space = if has(Fault::Space) { OTHER } else { OWN };
    let call = if has(Fault::Route) {
        "nothing"
    } else {
        "deploy"
    };
    let credential = if has(Fault::Credential) {
        format!("Bearer {}", "u".repeat(43))
    } else if has(Fault::Permission) {
        bearer(Role::Operator, For::Own)
    } else {
        bearer(Role::Admin, For::Own)
    };
    let (open, close) = if has(Fault::Object) {
        ("[", "]")
    } else {
        ("{", "}")
    };
    let padding = if has(Fault::Length) { PLANTED } else { 0 };
    let asked = Asked::post(&format!("/v1/spaces/{space}/runs/{call}"))
        .with("authorization", &credential)
        .body(format!("{open}{}{close}", " ".repeat(padding)));
    if has(Fault::MediaType) {
        asked.with("content-type", "text/plain")
    } else {
        asked
    }
}

/// Each fault alone gives its own refusal, and a request with none passes.
///
/// Scenario: the request with no fault is asked, then a request with each fault alone.
///
/// Expected behavior:
/// - the first passes, with status 200;
/// - each other is a problem with its fault's reason.
#[test]
fn each_fault_alone_gives_its_own_refusal() {
    assert_eq!(in_production(&asked(&[])).unwrap().status, 200);

    for fault in Fault::ALL {
        let replied = in_production(&asked(&[fault])).unwrap();

        assert_eq!(problem_of(&replied), Some(fault.reason()), "{fault:?}");
    }
}

/// A call in a space is named by `POST` alone: by another method, its address names no route.
///
/// Scenario: the request with no fault is asked by `GET`, `PUT`, `PATCH` and `DELETE`.
///
/// Expected behavior:
/// - each is a problem of `unknown_route`, since its method and its address name no call (API §3, step 2).
#[test]
fn a_call_in_a_space_by_another_method_names_no_route() {
    for method in ["GET", "PUT", "PATCH", "DELETE"] {
        let replied = in_production(&asked(&[]).by(method)).unwrap();

        assert_eq!(problem_of(&replied), Some(Reason::UnknownRoute), "{method}");
    }
}

/// A call in a space is named under its own context's segment alone: under another's, its address names no route.
///
/// Scenario: runs' call `deploy`, with no fault, is asked under the segment of each other context.
///
/// Expected behavior:
/// - each is a problem of `unknown_route`, since its address names no call (API §3, step 2).
#[test]
fn a_call_in_a_space_under_another_context_names_no_route() {
    for context in Context::ALL
        .into_iter()
        .filter(|&context| context != Context::Runs)
    {
        let asked = Asked::post(&format!("/v1/spaces/{OWN}/{}/deploy", context.name()))
            .with("authorization", &bearer(Role::Admin, For::Own))
            .body("{}");
        let replied = in_production(&asked).unwrap();

        assert_eq!(
            problem_of(&replied),
            Some(Reason::UnknownRoute),
            "{context:?}"
        );
    }
}

/// A request with several faults is refused by the earliest, with the very reply of that fault alone, and the reply is a problem.
///
/// Scenario: a request is asked for each of the 120 sets of two faults or more: every pair, and every larger set.
///
/// Expected behavior:
/// - each reply is a problem of its earliest fault's reason;
/// - its status, headers and bytes are those of the earliest fault alone.
#[test]
fn a_request_with_several_faults_is_refused_by_the_earliest() {
    let mut judged = 0;
    for set in 0_u32..(1 << Fault::ALL.len()) {
        let faults: Vec<Fault> = (Fault::ALL.iter().enumerate())
            .filter(|&(index, _)| set & (1 << index) != 0)
            .map(|(_, &fault)| fault)
            .collect();
        let [first, _, ..] = faults[..] else {
            continue;
        };

        let replied = in_production(&asked(&faults)).unwrap();
        assert_eq!(problem_of(&replied), Some(first.reason()), "{faults:?}");
        assert_eq!(
            replied,
            in_production(&asked(&[first])).unwrap(),
            "{faults:?}"
        );
        judged += 1;
    }
    assert_eq!(judged, 120);
}
