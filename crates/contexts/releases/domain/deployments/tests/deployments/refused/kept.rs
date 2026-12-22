// SPDX-License-Identifier: Apache-2.0
//! A revision stated by its digest, as the texts that were kept under it: what the second stage makes of them where they are not that revision's.

use graphs::WorkflowName;
use kinegraph_deployments::{Given, Kept, Live, Stated, Unmade, deploy};
use serde_json::json;

use super::{astray, by_digest, kept, parsed};
use crate::{pay, paying};

/// Returns what a deployment answers that states a document of `alpha` that the check refuses and then `refunds` by the digest of `found`, given back as `given`.
#[cfg(test)]
fn stated_as(found: &Kept, given: Kept) -> Result<(), Unmade> {
    let stated = Given {
        stated: vec![
            Stated::Document(parsed(&astray("alpha"))),
            by_digest("refunds", found.digest.as_str()),
        ],
        manifests: Vec::new(),
    };
    deploy(&stated, &Live::default(), &[given]).map(|_| ())
}

/// Texts given back under a revision's digest that make another revision make nothing, and are said apart from any refusal: another manifest, another document, or a document of another name.
///
/// Scenario: a revision of `refunds` that names `shop.pay@1` is kept; a deployment states a document of `alpha` that the check refuses, and then the revision by its digest, and is given back, under that digest, the texts with another manifest of `shop.pay@1`, those of another document of `refunds`, and those of a document of `orders`.
///
/// Expected behavior:
/// - each makes nothing, and is `KeptAstray` of `refunds` with the digest stated, and not the refusal of `alpha`.
#[test]
fn texts_that_make_another_revision_make_nothing_and_are_no_refusal() {
    let found = kept(&paying("refunds", &json!(1)), &[pay("Pay an order.")]);
    let other_manifest = Kept {
        manifests: vec![pay("Pay an order, once.").to_string()],
        ..found.clone()
    };
    let other_document = Kept {
        document: paying("refunds", &json!(2)).to_string(),
        ..found.clone()
    };
    let other_name = Kept {
        document: paying("orders", &json!(1)).to_string(),
        ..found.clone()
    };

    for given in [other_manifest, other_document, other_name] {
        assert_eq!(
            stated_as(&found, given.clone()),
            Err(Unmade::KeptAstray {
                workflow: WorkflowName("refunds".to_owned()),
                revision: found.digest.clone(),
            }),
            "{given:?}"
        );
    }
}
