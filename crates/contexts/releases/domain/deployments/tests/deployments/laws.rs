// SPDX-License-Identifier: Apache-2.0
//! The laws D3 and D5 of deployments §9, over generated documents and manifests.

use std::collections::BTreeMap;

use graphs::KindAndVersion;
use json_strategies::{twins, values};
use kinegraph_deployments::{Live, Prune, Revision, make};
use proptest::collection::vec;
use proptest::prelude::{Just, Strategy, any, prop_oneof};
use proptest::sample::Index;
use proptest::test_runner::TestRunner;
use proptest::{prop_assert, prop_assert_eq, prop_assert_ne};
use releases::{Change, Differs};
use serde_json::Value;

use crate::{effect, naming, pay, paying, revision, written};

/// A revision to be made: its workflow's name, the value that its transform gives, each kind that it names with its version, and the description of their manifests.
type Spec = (String, Value, Vec<(&'static str, &'static str)>, String);

/// Returns up to four revisions to be made, of the workflows `a`, `b` and `c`, each of a transform that gives a value of any form, and naming no kind, `shop.pay@1`, two versions of `shop.pay`, or `shop.pay@1` and `shop.ship@1`, each beside a manifest of one generated description.
fn specs() -> impl Strategy<Value = Vec<Spec>> {
    let kinds = prop_oneof![
        Just(vec![]),
        Just(vec![("shop.pay", "1")]),
        Just(vec![("shop.pay", "1"), ("shop.pay", "2")]),
        Just(vec![("shop.pay", "1"), ("shop.ship", "1")]),
    ];
    vec(
        (
            prop_oneof!["a", "b", "c"],
            values(),
            kinds,
            "Pay [a-z]{1,6}\\.",
        ),
        0..5,
    )
}

/// Returns the revisions of `specs`, each checked anew from its document and its manifests.
fn built(specs: &[Spec]) -> Vec<Revision> {
    (specs.iter())
        .map(|(name, value, kinds, description)| {
            let manifests: Vec<Value> = (kinds.iter())
                .map(|(kind, version)| effect(kind, version, description))
                .collect();
            revision(&naming(name, value, kinds), &manifests)
        })
        .collect()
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
                    make(&Live::new([first.clone()]), [second], Prune::Leave)
                        .unwrap()
                        .changes()
                        .is_empty()
                );
                if described != again {
                    let changed = revision(&paying("refunds", &other), &[pay(&again)]);
                    prop_assert_ne!(first.digest(), changed.digest());
                    let made = make(&Live::new([first]), [changed], Prune::Leave).unwrap();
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
                        | [Change::Retired { workflow: _ }, ..]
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
/// Scenario: generated spaces of what is live, and generated deployments that each state some of the workflows `a`, `b` and `c`, among them at times a revision of the space again, and that prune or do not; a revision names no kind, one, two kinds, or two versions of one. Each deployment is made over its space, then made again over what it left, its revisions checked anew from the same documents and manifests.
///
/// Expected behavior:
/// - made again, it makes no change and makes nothing live;
/// - what is live after it is what was live after the first, revision by revision, by their digests;
/// - each revision stated is live after the first, by its workflow, of the last stated of each;
/// - where it prunes, nothing that it does not state is live after the first.
#[test]
fn twice_is_once() {
    TestRunner::default()
        .run(
            &(specs(), specs(), vec(any::<Index>(), 0..3), any::<bool>()),
            |(space, mut stated, again, prunes)| {
                let prune = if prunes { Prune::Retire } else { Prune::Leave };
                if !space.is_empty() {
                    for index in again {
                        stated.push(space[index.index(space.len())].clone());
                    }
                }
                let made = make(&Live::new(built(&space)), built(&stated), prune).unwrap();
                let twice = make(made.live(), built(&stated), prune).unwrap();
                prop_assert!(twice.changes().is_empty());
                prop_assert!(twice.revisions().is_empty());
                let digests = |live: &Live| -> Vec<(String, String)> {
                    (live.revisions())
                        .map(|(workflow, digest)| {
                            (workflow.as_str().to_owned(), digest.to_string())
                        })
                        .collect()
                };
                prop_assert_eq!(digests(twice.live()), digests(made.live()));
                let last: BTreeMap<String, Revision> = (built(&stated).into_iter())
                    .map(|revision| (revision.workflow().as_str().to_owned(), revision))
                    .collect();
                if prunes {
                    let live: Vec<String> = (made.live().revisions())
                        .map(|(workflow, _)| workflow.as_str().to_owned())
                        .collect();
                    prop_assert_eq!(live, last.keys().cloned().collect::<Vec<_>>());
                }
                for (name, revision) in last {
                    prop_assert_eq!(
                        made.live().digest(revision.workflow()),
                        Some(revision.digest()),
                        "{}",
                        name
                    );
                }
                Ok(())
            },
        )
        .unwrap();
}
