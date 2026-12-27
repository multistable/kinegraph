// SPDX-License-Identifier: Apache-2.0
//! What a server reads of the calls of releases: the body of `deploy`, which `plan` takes too, and the body of `deployment`, each read once its schema has passed it (API §7.2, deployments §2).

use kinegraph_releases::{Deploy, DeploymentBody};
use serde_json::{Value, json};

use crate::values::{self, written};

/// Each body of `deploy` that its schema passes, with no label's text past a value's bound, is read, and reads back as it was written: the reader refuses nothing else that the schema passes, and judges nothing that a stage of the deployment judges.
///
/// Scenario: bodies that the schema of `deploy` passes are read as a server reads them, then written again: one workflow by its document with no manifest; every member given, a workflow stated by its name with a revision's text written as no digest is among them; no workflow; an empty list of manifests; a document of no member, and a manifest of no member, which the deployment's stages refuse; and a workflow stated by its name twice.
///
/// Expected behavior:
/// - each is read;
/// - each, written again, is the body as it was.
#[test]
fn each_deploy_that_its_schema_passes_is_read_and_reads_back_as_it_was_written() {
    let document = Value::Object(values::document());
    let stated = json!({"name": "orders", "revision": "sha256:NOT-A-DIGEST"});
    let bodies = [
        written(&values::bare_deploy()),
        written(&values::deploy()),
        json!({"workflows": []}),
        json!({"workflows": [{"document": document}], "manifests": []}),
        json!({"workflows": [{"document": {}}], "manifests": [{}]}),
        json!({"workflows": [stated, stated]}),
    ];

    for body in bodies {
        let read = serde_json::from_value::<Deploy>(body.clone());
        assert!(read.is_ok(), "{body}: {read:?}");
        assert_eq!(
            read.map(|read| written(&read)).ok(),
            Some(body.clone()),
            "{body}"
        );
    }
}

/// The body of `deployment` is read from an object of its number alone, and a number written with a zero fraction is that number (types §2.6).
///
/// Scenario: bodies of `deployment` are read: `number` 1, 4,294,967,295 and 2.0; 0, 4,294,967,296, 1.5, a text, no number, and a number with a second member.
///
/// Expected behavior:
/// - the first three are read as 1, 4,294,967,295 and 2;
/// - the rest are refused.
#[test]
fn a_deployment_s_number_is_read_as_the_whole_number_that_it_is() {
    let read = |body: Value| serde_json::from_value::<DeploymentBody>(body).ok();

    for (body, number) in [
        (json!({"number": 1}), 1),
        (json!({"number": 4_294_967_295_u32}), 4_294_967_295),
        (json!({"number": 2.0}), 2),
    ] {
        assert_eq!(
            read(body.clone()).map(|body| body.number.get()),
            Some(number),
            "{body}"
        );
    }
    for body in [
        json!({"number": 0}),
        json!({"number": 4_294_967_296_u64}),
        json!({"number": 1.5}),
        json!({"number": "1"}),
        json!({}),
        json!({"number": 1, "workflow": "orders"}),
    ] {
        assert_eq!(read(body.clone()), None, "{body}");
    }
}
