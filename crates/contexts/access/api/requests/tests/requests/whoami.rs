// SPDX-License-Identifier: Apache-2.0
//! access's own call, `POST /v1/access/whoami`: no permission, no body, and the principal's role in each space that its credential is for (API §7.4).

use std::collections::BTreeSet;

use access::Role;
use deployed_spaces::NotRead;
use output::Reason;
use serde_json::json;

use crate::answering::Answering;
use crate::by_name::spaces;
use crate::served::{Asked, For, Replied, bearer, development, problem_of, production, served};

/// Returns the reply to `whoami`, sent with `header` where there is one and `body`, by a server in production mode whose deployments are `deployed`.
fn whoami(header: Option<&str>, body: &str, deployed: &Answering) -> Option<Replied> {
    let asked = Asked::post("/v1/access/whoami").body(body);
    let asked = match header {
        Some(header) => asked.with("authorization", header),
        None => asked,
    };
    served(&production()?, deployed, &asked)
}

/// Each kind of principal is answered with its name and its role in each space that its credential is for.
///
/// Scenario: with deployments in `north` and `south`, `whoami` is asked by the operator's credential for `north`, by the worker's for every space, and, in development mode, with no credential.
///
/// Expected behavior:
/// - the operator: `north` as operator, and no `every_space`;
/// - the worker: `every_space` worker, and both spaces as worker;
/// - the development identity: `dev`, `every_space` dev, and both spaces as dev.
#[test]
fn whoami_answers_each_kind_of_principal() {
    let deployed = Answering::new(Ok(spaces(&["south", "north"]).unwrap()));
    let both =
        |role: &str| json!([{"space": "north", "role": role}, {"space": "south", "role": role}]);

    let operator = whoami(Some(&bearer(Role::Operator, For::Own)), "", &deployed).unwrap();
    assert_eq!(
        operator.json().unwrap(),
        json!({"principal": "listed:operator-north", "spaces": [{"space": "north", "role": "operator"}]})
    );

    let worker = whoami(Some(&bearer(Role::Worker, For::Every)), "{}", &deployed).unwrap();
    assert_eq!(
        worker.json().unwrap(),
        json!({"principal": "listed:worker-every", "spaces": both("worker"), "every_space": "worker"})
    );

    let dev = served(
        &development().unwrap(),
        &deployed,
        &Asked::post("/v1/access/whoami"),
    )
    .unwrap();
    assert_eq!(
        dev.json().unwrap(),
        json!({"principal": "dev", "spaces": both("dev"), "every_space": "dev"})
    );
}

/// `whoami` takes nothing: a body with a member is `malformed` at it; and it is asked with `POST` alone.
///
/// Scenario: `whoami` is asked with a body `{"space": 1}`, and with `GET`.
///
/// Expected behavior:
/// - the first is `malformed` at `/space`, which expected no member and found a number;
/// - the second is `unknown_route`.
#[test]
fn whoami_takes_nothing_and_is_asked_with_post() {
    let deployed = Answering::new(Ok(BTreeSet::new()));
    let admin = bearer(Role::Admin, For::Every);

    let member = whoami(Some(&admin), r#"{"space": 1}"#, &deployed).unwrap();
    assert_eq!(problem_of(&member), Some(Reason::Malformed));
    assert_eq!(
        member.json().unwrap()["details"],
        json!({"at": "/space", "expected": "no member", "found": "number"})
    );

    let got = served(
        &production().unwrap(),
        &deployed,
        &Asked::get("/v1/access/whoami").with("authorization", &admin),
    )
    .unwrap();
    assert_eq!(problem_of(&got), Some(Reason::UnknownRoute));
}

/// A credential for every space and the development identity are refused where the port does not say the spaces: `unavailable` where what keeps the deployments did not serve the call, and `internal_error` where what it holds of them cannot be read back; one for one space is answered without them.
///
/// Scenario: with a port that answers that it is unavailable, and then with one that answers that what it holds is unreadable, `whoami` is asked by the admin's credential for every space, by the admin's for `north`, and, in development mode, with no credential.
///
/// Expected behavior:
/// - the admin's for every space and the development identity are each `unavailable`, with status 503, beside the port that is unavailable, and `internal_error`, with status 500, beside the one that is unreadable;
/// - the admin's for `north` is answered beside either.
#[test]
fn whoami_says_why_the_deployments_were_not_read() {
    for (not_read, reason, status) in [
        (NotRead::Unavailable, Reason::Unavailable, 503),
        (NotRead::Unreadable, Reason::InternalError, 500),
    ] {
        let deployed = Answering::new(Err(not_read));

        let every = whoami(Some(&bearer(Role::Admin, For::Every)), "", &deployed).unwrap();
        assert_eq!(
            (problem_of(&every), every.status),
            (Some(reason), status),
            "{not_read:?}"
        );

        let one = whoami(Some(&bearer(Role::Admin, For::Own)), "", &deployed).unwrap();
        assert_eq!(one.status, 200, "{not_read:?}");

        let dev = served(
            &development().unwrap(),
            &deployed,
            &Asked::post("/v1/access/whoami"),
        )
        .unwrap();
        assert_eq!(
            (problem_of(&dev), dev.status),
            (Some(reason), status),
            "development, {not_read:?}"
        );
    }
}
