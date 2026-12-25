// SPDX-License-Identifier: Apache-2.0
//! The body of `deploy` as the call reads it (API §1, §3, §4; types §2.5): every body that the call's published schema refuses is `malformed` at its place, in the validator's words, and every body that it passes reaches the deployment's stages; a body is read within the call's own bound, past the bound of every other call; and the call needs the permission `deploy`, which access's judge holds a request to before the call reads its body.

use access::Role;
use output::deploy_schema;
use serde_json::{Value, json};
use validator::Validator;

use crate::{deployed, document, on_one_thread, sent, stating, tables};

/// Returns what the validator says of `body` held to the definition of `deploy`'s body in its published schema: the place, the words and the kind found of the first keyword that it does not meet.
fn by_the_schema(body: &Value) -> Option<(String, String, String)> {
    let definition = Validator::new(&deploy_schema())
        .ok()?
        .at(&"/$defs/Deploy".parse().ok()?)?;
    let unmet = definition.unmet(body);
    let first = unmet.first()?;
    Some((
        first.at.as_str().to_owned(),
        first.expectation(),
        first.found.to_string(),
    ))
}

/// Every body that the call's published schema refuses is `malformed` at its place, with what the validator says was expected there and the kind of value found: `prune`, `labels` and `evidence` among them, which this build does not take.
///
/// Scenario: `deploy` is sent, in `shop`, a body with no `workflows`; `workflows` an object; a workflow stated by both a document and a name; one stated by a name alone; `manifests` an object; and a body that states no workflow with `prune`, with `labels`, and with `evidence`.
///
/// Expected behavior:
/// - each is replied to with status 400, `malformed`, at `/workflows`, `/workflows`, `/workflows/0`, `/workflows/0`, `/manifests`, `/prune`, `/labels` and `/evidence`;
/// - each with the place, the words and the kind found of the validator's first unmet keyword.
#[test]
fn every_body_that_the_schema_refuses_is_malformed_at_its_place() {
    let stated = json!({"document": document("orders", &json!(1)), "name": "orders"});
    let refused = [
        (json!({}), "/workflows"),
        (json!({"workflows": {}}), "/workflows"),
        (json!({"workflows": [stated]}), "/workflows/0"),
        (json!({"workflows": [{"name": "orders"}]}), "/workflows/0"),
        (json!({"workflows": [], "manifests": {}}), "/manifests"),
        (json!({"workflows": [], "prune": true}), "/prune"),
        (json!({"workflows": [], "labels": {}}), "/labels"),
        (json!({"workflows": [], "evidence": {}}), "/evidence"),
    ];

    on_one_thread(async {
        for (body, at) in refused {
            let reply = deployed(&tables(None), &body).await;

            assert_eq!(reply.status, 400, "{body}: {}", reply.json());
            let (reason, details) = reply.problem();
            assert_eq!(reason, "malformed", "{body}");
            let said = (
                details["at"].as_str().unwrap().to_owned(),
                details["expected"].as_str().unwrap().to_owned(),
                details["found"].as_str().unwrap().to_owned(),
            );
            assert_eq!(said.0, at, "{body}");
            assert_eq!(Some(said), by_the_schema(&body), "{body}");
        }
    });
}

/// Each body that the call's published schema passes is read, and reaches the deployment's stages, which make it or refuse it: nothing between the schema and the use case refuses it.
///
/// Scenario: `deploy` is sent, in `shop` where nothing was deployed, a body that states no workflow; one with an empty list of manifests; one whose document and manifest have no member; one that states `orders` by a revision's text written as no digest is; one that states it so twice; and one with every member given, a document, that revision's text and a manifest.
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
        }),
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
