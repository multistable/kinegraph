// SPDX-License-Identifier: Apache-2.0
//! The bodies of `deploy`, `plan` and `deployment` as the calls read them (API §1, §3, §4; types §2.5): every body that a call's published schema refuses is `malformed` at its place, in the validator's words, and every body that it passes reaches the deployment's stages, but a label's text or evidence past a value's bound, `malformed` at its place; a body of `deploy` or of `plan` is read within their own bound, past the bound of every other call; and each call needs its permission, which access's judge holds a request to before the call reads its body.

use access::Role;
use output::{deploy_schema, deployment_schema, plan_schema};
use serde_json::{Value, json};

use crate::replied::first_unmet;
use crate::{
    Asked, deployed, document, on_one_thread, planned, read_back, sent, sent_to, stating, tables,
};

/// Returns what the validator says of `body` against the definition of `deploy`'s body in its published schema: the place, the words and the kind found of the first keyword that it does not meet.
fn by_the_schema(body: &Value) -> Option<(String, String, String)> {
    first_unmet(&deploy_schema(), "/$defs/Deploy", body)
}

/// Every body that the call's published schema refuses is `malformed` at its place, with what the validator says was expected there and the kind of value found, whether `deploy` or `plan` is sent it.
///
/// Scenario: `deploy`, and then `plan`, is sent, in `shop`, a body with no `workflows`; `workflows` an object; a workflow stated by both a document and a name; one stated by a name alone; one stated by a name of 64 letters with a revision; `manifests` an object; and a body that states no workflow with `prune` a text, with a label whose name is not written as a space's name is, with a label whose text is a number, with one whose text holds U+0000, with `evidence` a list, and with a member that no deployment is given.
///
/// Expected behavior:
/// - each is replied to with status 400, `malformed`, at `/workflows`, `/workflows`, `/workflows/0`, `/workflows/0`, `/workflows/0`, `/manifests`, `/prune`, `/labels`, `/labels/commit`, `/labels/commit`, `/evidence` and `/notes`;
/// - each with the place, the words and the kind found of the validator's first unmet keyword, the same of both calls.
#[test]
fn every_body_that_the_schema_refuses_is_malformed_at_its_place() {
    let stated = json!({"document": document("orders", &json!(1)), "name": "orders"});
    let long = json!({"name": "w".repeat(64), "revision": "sha256:1"});
    let refused = [
        (json!({}), "/workflows"),
        (json!({"workflows": {}}), "/workflows"),
        (json!({"workflows": [stated]}), "/workflows/0"),
        (json!({"workflows": [{"name": "orders"}]}), "/workflows/0"),
        (json!({"workflows": [long]}), "/workflows/0"),
        (json!({"workflows": [], "manifests": {}}), "/manifests"),
        (json!({"workflows": [], "prune": "yes"}), "/prune"),
        (
            json!({"workflows": [], "labels": {"Not A Name": "x"}}),
            "/labels",
        ),
        (
            json!({"workflows": [], "labels": {"commit": 1}}),
            "/labels/commit",
        ),
        (
            json!({"workflows": [], "labels": {"commit": "a\0b"}}),
            "/labels/commit",
        ),
        (json!({"workflows": [], "evidence": []}), "/evidence"),
        (json!({"workflows": [], "notes": "x"}), "/notes"),
    ];

    on_one_thread(async {
        for (body, at) in refused {
            let replies = [
                deployed(&tables(None), &body).await,
                planned(&tables(None), &body).await,
            ];

            for reply in replies {
                assert_eq!(reply.status, 400, "{body}: {}", reply.json());
                let (reason, details) = reply.problem();
                assert_eq!(reason, "malformed", "{body}");
                let said = (
                    details["at"].as_str().unwrap().to_owned(),
                    details["expected"].as_str().unwrap().to_owned(),
                    details["found"].as_str().unwrap().to_owned(),
                );
                assert_eq!(said.0, at, "{body}");
                assert_eq!(Some(said.clone()), by_the_schema(&body), "{body}");
                assert_eq!(
                    Some(said),
                    first_unmet(&plan_schema(), "/$defs/Deploy", &body),
                    "{body}"
                );
            }
        }
    });
}

/// A label's text and the evidence are held to a value's bound, which a schema cannot state: one past it is `malformed` at its place, and one at it reaches the deployment, whether `deploy` or `plan` is sent it (bounds §1).
///
/// Scenario: `deploy`, and then `plan`, is sent, in `shop`, bodies that state no workflow: with the label `commit` whose text is 1,048,576 bytes written as JSON with its quotes, and one byte more; with evidence whose canonical form is 1,048,576 bytes, and one byte more; and with evidence that nests 128 deep, and 129.
///
/// Expected behavior:
/// - each at the bound is answered with status 200;
/// - the label past it is `malformed` at `/labels/commit`, expecting "text with no U+0000, of at most 1048576 bytes written as JSON with its quotes", found `string`;
/// - the evidence past its bytes is `malformed` at `/evidence`, expecting "a value of at most 1048576 bytes, written in its canonical form", found `object`;
/// - the evidence past its depth is `malformed` at `/evidence`, expecting "a value that nests no deeper than 128", found `object`.
#[test]
fn a_label_or_evidence_past_a_value_s_bound_is_malformed_at_its_place() {
    let label =
        |bytes: usize| json!({"workflows": [], "labels": {"commit": "x".repeat(bytes - 2)}});
    let sized = |bytes: usize| json!({"workflows": [], "evidence": {"a": "x".repeat(bytes - 8)}});
    let nested = |depth: usize| {
        let mut value = json!([]);
        for _ in 2..depth {
            value = json!([value]);
        }
        json!({"workflows": [], "evidence": {"a": value}})
    };
    let within = [label(1_048_576), sized(1_048_576), nested(128)];
    let past = [
        (
            label(1_048_577),
            "/labels/commit",
            "text with no U+0000, of at most 1048576 bytes written as JSON with its quotes",
            "string",
        ),
        (
            sized(1_048_577),
            "/evidence",
            "a value of at most 1048576 bytes, written in its canonical form",
            "object",
        ),
        (
            nested(129),
            "/evidence",
            "a value that nests no deeper than 128",
            "object",
        ),
    ];

    on_one_thread(async {
        for body in within {
            assert_eq!(by_the_schema(&body), None);
            let replies = [
                deployed(&tables(None), &body).await,
                planned(&tables(None), &body).await,
            ];
            for reply in replies {
                assert_eq!(reply.status, 200, "{}", reply.json());
            }
        }
        for (body, at, expected, found) in past {
            let replies = [
                deployed(&tables(None), &body).await,
                planned(&tables(None), &body).await,
            ];
            for reply in replies {
                assert_eq!(reply.status, 400, "{at}: {}", reply.json());
                assert_eq!(
                    reply.problem(),
                    (
                        "malformed".to_owned(),
                        json!({"at": at, "expected": expected, "found": found})
                    )
                );
            }
        }
    });
}

/// Every body of `deployment` that its published schema refuses is `malformed` at its place, in the validator's words, and a number written with a zero fraction is read as the number that it is.
///
/// Scenario: in `shop`, where one deployment was made, `deployment` is sent a body with no `number`; `number` 0; `number` 4,294,967,296; `number` 1.5; `number` a text; a member beside `number`; and `number` 1.0.
///
/// Expected behavior:
/// - each but the last is replied to with status 400, `malformed`, at the place, with the words and the kind found of the validator's first unmet keyword;
/// - the last is replied to with status 200, the deployment numbered 1.
#[test]
fn every_body_of_deployment_that_its_schema_refuses_is_malformed_at_its_place() {
    let refused = [
        json!({}),
        json!({"number": 0}),
        json!({"number": 4_294_967_296_u64}),
        json!({"number": 1.5}),
        json!({"number": "1"}),
        json!({"number": 1, "workflow": "orders"}),
    ];

    on_one_thread(async {
        let kept = tables(None);
        deployed(&kept, &stating(&[document("orders", &json!(1))])).await;
        for body in refused {
            let reply = read_back(&kept, &body).await;

            assert_eq!(reply.status, 400, "{body}: {}", reply.json());
            let (reason, details) = reply.problem();
            assert_eq!(reason, "malformed", "{body}");
            let said = (
                details["at"].as_str().unwrap().to_owned(),
                details["expected"].as_str().unwrap().to_owned(),
                details["found"].as_str().unwrap().to_owned(),
            );
            assert_eq!(
                Some(said),
                first_unmet(&deployment_schema(), "/$defs/DeploymentBody", &body),
                "{body}"
            );
        }
        let whole = read_back(&kept, &json!({"number": 1.0})).await;
        assert_eq!((whole.status, &whole.json()["number"]), (200, &json!(1)));
    });
}

/// Each body that the call's published schema passes is read, and reaches the deployment's stages, which make it or refuse it: nothing between the schema and the use case refuses it.
///
/// Scenario: `deploy` is sent, in `shop` where nothing was deployed, a body that states no workflow; one with an empty list of manifests; one whose document and manifest have no member; one that states `orders` by a revision's text written as no digest is; one that states it so twice; one with every member given, a document, that revision's text, a manifest, `prune`, a label and evidence; and one with no label and evidence of no member.
///
/// Expected behavior:
/// - each is replied to with status 200, or with status 422, `deployment_refused`: none is `malformed` or `internal_error`.
#[test]
fn each_body_that_the_schema_passes_reaches_the_deployment() {
    let stated = json!({"name": "orders", "revision": "sha256:NOT-A-DIGEST"});
    let manifest = json!({"manifest": 1, "kind": "shop.refund", "version": "1", "shape": "effect"});
    let passed = [
        json!({"workflows": []}),
        json!({"workflows": [{"document": document("orders", &json!(1))}], "manifests": []}),
        json!({"workflows": [{"document": {}}], "manifests": [{}]}),
        json!({"workflows": [stated]}),
        json!({"workflows": [stated, stated]}),
        json!({
            "workflows": [{"document": document("refunds", &json!(1))}, stated],
            "manifests": [manifest],
            "prune": true,
            "labels": {"commit": "4fc4313"},
            "evidence": {"scenarios": [{"name": "refund", "passed": true}]},
        }),
        json!({"workflows": [], "prune": false, "labels": {}, "evidence": {}}),
    ];

    on_one_thread(async {
        for body in passed {
            assert_eq!(by_the_schema(&body), None, "{body}");
            let reply = deployed(&tables(None), &body).await;

            match reply.status {
                200 => {}
                422 => assert_eq!(reply.problem().0, "deployment_refused", "{body}"),
                _ => panic!("{body}: {}", reply.json()),
            }
        }
    });
}

/// Returns `body` written out with `spaces` spaces after its first brace, which JSON reads past: as many bytes more, and the same body.
fn padded(body: &Value, spaces: usize) -> Vec<u8> {
    let text = body.to_string();
    let (brace, rest) = text.split_at(1);
    format!("{brace}{}{rest}", " ".repeat(spaces)).into_bytes()
}

/// A body of `deploy` is read within the call's own bound, 16,777,216 bytes, past the 2,097,152 of every other call, and no further (API §1).
///
/// Scenario: an admin of `shop` sends `deploy` a body that states `orders` by its document, padded with spaces to 3,145,728 bytes; then an empty object padded to 16,777,216 bytes, and one to 16,777,217.
///
/// Expected behavior:
/// - the first is read, and the deployment made: status 200;
/// - the second is read, and is `malformed` for its want of `workflows`;
/// - the third is `too_large`, with `limit_bytes` 16,777,216.
#[test]
fn a_body_past_two_mib_is_read_and_one_past_sixteen_is_too_large() {
    let body = stating(&[document("orders", &json!(1))]);
    let three = padded(&body, 3_145_728 - body.to_string().len());
    let empty = |length: usize| padded(&json!({}), length - 2);
    assert_eq!(three.len(), 3_145_728);

    on_one_thread(async {
        let kept = tables(None);
        let made = sent(&kept, Role::Admin, three).await;
        let at_the_bound = sent(&kept, Role::Admin, empty(16_777_216)).await;
        let past = sent(&kept, Role::Admin, empty(16_777_217)).await;

        assert_eq!(made.status, 200, "{}", made.json());
        assert_eq!(at_the_bound.status, 400, "{}", at_the_bound.json());
        assert_eq!(at_the_bound.problem().1["at"], "/workflows");
        assert_eq!(
            (past.status, past.problem()),
            (
                413,
                ("too_large".to_owned(), json!({"limit_bytes": 16_777_216}))
            )
        );
    });
}

/// `deploy` needs the permission `deploy`, which an admin holds and an operator does not (principals §3).
///
/// Scenario: an operator of `shop`, then an admin, sends `deploy` a body that states `orders` by its document.
///
/// Expected behavior:
/// - the operator's is `forbidden`, with status 403, the permission `deploy` and the role `operator`;
/// - the admin's is answered, with status 200.
#[test]
fn the_call_needs_the_permission_deploy() {
    let body = stating(&[document("orders", &json!(1))]).to_string();

    on_one_thread(async {
        let kept = tables(None);
        let operator = sent(&kept, Role::Operator, body.clone().into_bytes()).await;
        let admin = sent(&kept, Role::Admin, body.into_bytes()).await;

        assert_eq!(operator.status, 403, "{}", operator.json());
        let (reason, details) = operator.problem();
        assert_eq!(
            (reason, details),
            (
                "forbidden".to_owned(),
                json!({"permission": "deploy", "role": "operator"})
            )
        );
        assert_eq!(admin.status, 200, "{}", admin.json());
    });
}

/// `plan` and `deployment` each need their permission, `plan` and `read`, which a viewer holds and a worker does not (principals §3); a body of `plan` is read within `deploy`'s bound.
///
/// Scenario: in `shop`, where an admin deployed `orders`, a worker and then a viewer each send `plan` a body that states `orders` by its document, and `deployment` the number 1; then a viewer sends `plan` an empty object padded to 16,777,216 bytes, and one to 16,777,217.
///
/// Expected behavior:
/// - the worker's are `forbidden`, with status 403, the permissions `plan` and `read` and the role `worker`;
/// - the viewer's are answered, with status 200;
/// - the padded body at the bound is `malformed` for its want of `workflows`, and the one past it `too_large`, with `limit_bytes` 16,777,216.
#[test]
fn plan_and_deployment_need_their_permissions() {
    let body = stating(&[document("orders", &json!(1))]).to_string();
    let number = json!({"number": 1}).to_string();
    let empty = |length: usize| padded(&json!({}), length - 2);

    on_one_thread(async {
        let kept = tables(None);
        let made = sent(&kept, Role::Admin, body.clone().into_bytes()).await;
        assert_eq!(made.status, 200, "{}", made.json());
        let mut answers = Vec::new();
        for role in [Role::Worker, Role::Viewer] {
            answers.push(sent_to(Asked::Plan, &kept, role, body.clone().into_bytes()).await);
            answers
                .push(sent_to(Asked::Deployment, &kept, role, number.clone().into_bytes()).await);
        }
        let at_the_bound = sent_to(Asked::Plan, &kept, Role::Viewer, empty(16_777_216)).await;
        let past = sent_to(Asked::Plan, &kept, Role::Viewer, empty(16_777_217)).await;

        let forbidden = |permission: &str| {
            (
                403,
                (
                    "forbidden".to_owned(),
                    json!({"permission": permission, "role": "worker"}),
                ),
            )
        };
        assert_eq!((answers[0].status, answers[0].problem()), forbidden("plan"));
        assert_eq!((answers[1].status, answers[1].problem()), forbidden("read"));
        assert_eq!(
            (answers[2].status, answers[3].status),
            (200, 200),
            "{} {}",
            answers[2].json(),
            answers[3].json()
        );
        assert_eq!(at_the_bound.problem().1["at"], "/workflows");
        assert_eq!(
            (past.status, past.problem()),
            (
                413,
                ("too_large".to_owned(), json!({"limit_bytes": 16_777_216}))
            )
        );
    });
}
