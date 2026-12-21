// SPDX-License-Identifier: Apache-2.0
//! The laws D3 and D5 of deployments §9, over generated documents and manifests.

use std::collections::BTreeMap;

use graphs::KindAndVersion;
use json_strategies::{twins, values};
use kinegraph_deployments::{Live, Revision, make};
use proptest::collection::vec;
use proptest::prelude::{Strategy, prop_oneof};
use proptest::test_runner::TestRunner;
use proptest::{prop_assert, prop_assert_eq, prop_assert_ne};
use releases::{Change, Differs};

use crate::{document, pay, paying, revision, written};

/// Returns the revisions of up to six documents of the workflows `a`, `b` and `c`, each of a transform that gives a value of any form and, beside its manifest, of a node of `shop.pay@1` or not.
fn revisions() -> impl Strategy<Value = Vec<Revision>> {
    vec(
        (
            prop_oneof!["a", "b", "c"],
            values(),
            proptest::option::of("Pay [a-z]{1,6}\\."),
        ),
        0..6,
    )
    .prop_map(|items| {
        (items.into_iter())
            .map(|(name, value, description)| match description {
                Some(description) => revision(&paying(&name, &value), &[pay(&description)]),
                None => revision(&document(&name, &value), &[]),
            })
            .collect()
    })
}

/// D3, a digest is one revision: one document beside the same manifests is one revision however it is written, and a change to a manifest alone gives another, which differs in that kind alone.
///
/// Scenario: generated pairs of values, equal by construction though written apart (a whole number as `1` or `1.0`, an object's keys in reverse), each given by the transform of a document beside the manifest of `shop.pay@1`; the second also beside a manifest of another description.
///
/// Expected behavior:
/// - the two documents beside one manifest are one revision, of one digest, and the second made over the first is no change;
/// - beside the other manifest, the revision is another, and made over the first it is changed, with `shop.pay@1` alone differing.
#[test]
fn a_digest_is_one_revision() {
    TestRunner::default()
        .run(
            &(twins(), "Pay [a-z]{1,6}\\.", "Pay [a-z]{1,6}\\."),
            |((one, other), described, again)| {
                let manifest = pay(&described);
                let first = revision(&paying("refunds", &one), std::slice::from_ref(&manifest));
                let second = written(&paying("refunds", &other).to_string(), &[manifest]);
                prop_assert_eq!(first.digest(), second.digest());
                prop_assert!(
                    make(&Live::new([first.clone()]), [second])
                        .changes()
                        .is_empty()
                );
                if described != again {
                    let changed = revision(&paying("refunds", &other), &[pay(&again)]);
                    prop_assert_ne!(first.digest(), changed.digest());
                    let made = make(&Live::new([first]), [changed]);
                    let kinds = match made.changes() {
                        [
                            Change::Changed {
                                workflow: _,
                                revision: _,
                                differs,
                            },
                        ] => Some(differs.clone()),
                        []
                        | [
                            Change::Added {
                                workflow: _,
                                revision: _,
                            },
                            ..,
                        ]
                        | [
                            Change::Changed {
                                workflow: _,
                                revision: _,
                                differs: _,
                            },
                            _,
                            ..,
                        ] => None,
                    };
                    prop_assert_eq!(
                        kinds,
                        Some(Differs {
                            nodes: Vec::new(),
                            fields: Vec::new(),
                            kinds: vec![KindAndVersion("shop.pay@1".to_owned())],
                        })
                    );
                }
                Ok(())
            },
        )
        .unwrap();
}

/// D5, twice is once: a deployment made again over the space that it left makes no change, and leaves what is live as it was.
///
/// Scenario: generated spaces of what is live, and generated deployments that each state some of the workflows `a`, `b` and `c`; each deployment is made over its space, then made again over what it left.
///
/// Expected behavior:
/// - made again, it makes no change and makes nothing live;
/// - what is live after it is what was live after the first;
/// - each revision stated is live after the first, by its workflow.
#[test]
fn twice_is_once() {
    TestRunner::default()
        .run(&(revisions(), revisions()), |(space, stated)| {
            let made = make(&Live::new(space), stated.clone());
            let again = make(made.live(), stated.clone());
            prop_assert!(again.changes().is_empty());
            prop_assert!(again.revisions().is_empty());
            prop_assert_eq!(again.live(), made.live());
            let last: BTreeMap<String, &Revision> = (stated.iter())
                .map(|revision| (revision.workflow().0.clone(), revision))
                .collect();
            for (name, revision) in last {
                let live = made.live().revision(revision.workflow());
                prop_assert_eq!(
                    live.map(Revision::digest),
                    Some(revision.digest()),
                    "{}",
                    name
                );
            }
            Ok(())
        })
        .unwrap();
}
