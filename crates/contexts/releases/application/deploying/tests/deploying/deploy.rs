// SPDX-License-Identifier: Apache-2.0
//! `deploy` keeps the deployment that a body states, judged against what is live, as its space's next, whole, and answers its number and its changes (deployments §1, §3, §5, §7; API §7.2).

use std::collections::BTreeSet;
use std::future::Future;
use std::num::{NonZeroU8, NonZeroU32};
use std::sync::atomic::{AtomicBool, Ordering};

use access::Space;
use at_once::at_once;
use deployments::Kept;
use graphs::{Digest, Instant, WorkflowName};
use kept_deployments::{Deployment, KeptDeployments, LiveKept, NotKept, NotRead};
use kinegraph_deploying::{NotDeployed, deployment, revision, workflows};
use releases::{
    Change, Deploy, DeployReply, DeploymentBody, GivenReason, Refusal, RevisionBody, RevisionReply,
    StatedWorkflow, Workflow, WorkflowsBody,
};
use serde_json::{Value, json};

use crate::keeping::{Fault, Keeping};
use crate::{document, effect, kept, named, object, pay, paying, shop};

/// Returns a workflow stated by `document`.
pub(crate) fn by_document(document: &Value) -> StatedWorkflow {
    StatedWorkflow::Document {
        document: object(document.clone()),
    }
}

/// Returns a workflow `name` stated by the digest `revision`.
pub(crate) fn by_digest(name: &str, revision: &Digest) -> StatedWorkflow {
    StatedWorkflow::Revision {
        name: WorkflowName::written(name).unwrap(),
        revision: revision.as_str().to_owned(),
    }
}

/// Returns the body of `deploy` that states `workflows` with `manifests`, none where it gives none, that does not prune and gives no label and no evidence.
pub(crate) fn body(workflows: Vec<StatedWorkflow>, manifests: &[Value]) -> Deploy {
    Deploy {
        workflows,
        manifests: (!manifests.is_empty()).then(|| manifests.iter().cloned().map(object).collect()),
        prune: None,
        labels: None,
        evidence: None,
    }
}

/// The principal that makes the tests' deployments.
pub(crate) const MADE_BY: &str = "listed:ci";

/// Returns the instant at which the tests' deployments are made.
pub(crate) fn made_at() -> Instant {
    "2026-12-27T09:30:00.25Z".parse().unwrap()
}

/// Returns what `deploy` answers `body` in `shop` of `adapter`, made by [`MADE_BY`] at [`made_at`].
pub(crate) fn deployed(
    adapter: &impl KeptDeployments,
    body: &Deploy,
) -> Result<DeployReply, NotDeployed> {
    at_once(kinegraph_deploying::deploy(
        adapter,
        &shop(),
        body,
        MADE_BY,
        made_at(),
    ))
    .unwrap()
}

/// Returns the deployment numbered `number` in `shop` of `adapter`, read back by `deployment`.
fn read_back(adapter: &impl KeptDeployments, number: u32) -> Option<releases::Deployment> {
    let body = DeploymentBody {
        number: NonZeroU32::new(number).unwrap(),
    };
    at_once(deployment(adapter, &shop(), &body)).unwrap().ok()
}

/// Returns the deployment number `number`.
fn number(number: u32) -> NonZeroU32 {
    NonZeroU32::new(number).unwrap()
}

/// Returns the workflow `name` added with the revision `revision`.
fn added(name: &str, revision: Digest) -> Change {
    Change::Added {
        workflow: WorkflowName::written(name).unwrap(),
        revision,
    }
}

/// Returns each change's workflow and the revision live after it, and whether the workflow was added.
fn made(changes: &[Change]) -> Vec<(String, Digest, bool)> {
    (changes.iter())
        .map(|change| match change {
            Change::Added { workflow, revision } => {
                (workflow.as_str().to_owned(), revision.clone(), true)
            }
            Change::Changed {
                workflow,
                revision,
                differs: _,
            } => (workflow.as_str().to_owned(), revision.clone(), false),
            Change::Retired { workflow } => {
                panic!(
                    "no deployment of these tests retires `{}`",
                    workflow.as_str()
                )
            }
        })
        .collect()
}

/// Returns what is live in `shop` of `adapter`.
pub(crate) fn live(adapter: &impl KeptDeployments) -> LiveKept {
    at_once(adapter.live(&shop())).unwrap().unwrap()
}

/// A first deployment adds each workflow that it states, is numbered 1, and keeps each revision made from a document as the text written of the object stated, and the texts written of the manifests stated of the kinds that it names.
///
/// Scenario: in an empty `shop`, a deployment states a document of `orders`, and one of `refunds` that names `shop.pay@1`, whose transform gives a whole number written as a double, `1.0`, with that kind's manifest; what is live is then read, and `refunds`' revision is asked for.
///
/// Expected behavior:
/// - it is numbered 1, and adds `orders` and then `refunds`, each with the digest of deployments §1 of what states it;
/// - the texts live for each workflow are the text written of the document stated, `refunds`' with `1.0` and all, and not one written again from what the check's parse read, and the text written of the manifest of each kind that it names: none for `orders`, `shop.pay@1`'s for `refunds`;
/// - `refunds`' revision is answered as its document and its manifest, each as the check's parse reads its text, which reads `1.0` as the whole number 1.
#[test]
fn a_first_deployment_adds_each_workflow_and_is_numbered_1() {
    let adapter = Keeping::default();
    let orders = document("orders", &json!(1));
    let refunds = paying("refunds", &json!(1.0));
    let stated = body(
        vec![by_document(&refunds), by_document(&orders)],
        &[pay("Pay an order.")],
    );

    let reply = deployed(&adapter, &stated);

    let refunds_revision = named(&refunds, &[pay("Pay an order.")]);
    assert_eq!(
        reply,
        Ok(DeployReply {
            number: number(1),
            changes: vec![
                added("orders", named(&orders, &[])),
                added("refunds", refunds_revision.clone()),
            ],
        })
    );
    let texts: Vec<(String, String, Vec<String>)> = (live(&adapter).revisions.into_iter())
        .map(|kept| {
            (
                kept.workflow.as_str().to_owned(),
                kept.document,
                kept.manifests,
            )
        })
        .collect();
    let written = |value: &Value| serde_json::to_string(&object(value.clone())).unwrap();
    assert_eq!(
        texts,
        vec![
            ("orders".to_owned(), written(&orders), vec![]),
            (
                "refunds".to_owned(),
                written(&refunds),
                vec![written(&pay("Pay an order."))]
            ),
        ]
    );
    assert!(
        texts
            .iter()
            .any(|(_, text, _)| text.contains(r#""value":1.0"#))
    );
    let asked = RevisionBody {
        workflow: WorkflowName::written("refunds").unwrap(),
        revision: refunds_revision,
    };
    assert_eq!(
        at_once(revision(&adapter, &shop(), &asked)).unwrap(),
        Ok(RevisionReply {
            document: object(paying("refunds", &json!(1))),
            manifests: vec![object(pay("Pay an order."))],
        })
    );
}

/// A deployment changes what it states, leaves the rest live, and is numbered after the last; one that states what is live already changes nothing and is numbered still.
///
/// Scenario: `orders` and `refunds` are deployed in `shop`; then `orders` that gives 2; then `orders` that gives 2 again.
///
/// Expected behavior:
/// - the second is numbered 2 and changes `orders` alone, to the revision that gives 2;
/// - what is live after it is that revision of `orders` and the first of `refunds`;
/// - the third is numbered 3 and changes nothing.
#[test]
fn a_deployment_changes_what_it_states_and_one_of_what_is_live_changes_nothing() {
    let adapter = Keeping::default();
    let refunds = document("refunds", &json!(1));
    let later = document("orders", &json!(2));
    let first = body(
        vec![
            by_document(&document("orders", &json!(1))),
            by_document(&refunds),
        ],
        &[],
    );
    deployed(&adapter, &first).unwrap();

    let second = deployed(&adapter, &body(vec![by_document(&later)], &[])).unwrap();
    let after = live(&adapter);
    let third = deployed(&adapter, &body(vec![by_document(&later)], &[])).unwrap();

    assert_eq!(second.number, number(2));
    assert_eq!(
        made(&second.changes),
        vec![("orders".to_owned(), named(&later, &[]), false)]
    );
    assert_eq!(
        (after.revisions.iter())
            .map(|kept| (kept.workflow.as_str(), kept.digest.clone()))
            .collect::<Vec<_>>(),
        vec![
            ("orders", named(&later, &[])),
            ("refunds", named(&refunds, &[]))
        ]
    );
    assert_eq!(
        third,
        DeployReply {
            number: number(3),
            changes: Vec::new(),
        }
    );
}

/// A revision stated by its digest is made live again as the texts that were kept under it, byte for byte: they are what `deploy` hands on to keep.
///
/// Scenario: over an adapter that keeps the texts given last of a revision made live again, so that what is live is what `deploy` handed on, a revision of `refunds` that names `shop.pay@1` is kept in `shop` with its texts written across lines that end in a carriage return and a line feed; a deployment then states another revision of `refunds` by its document, and the next states the first by its digest.
///
/// Expected behavior:
/// - the last is numbered 3, and changes `refunds` to the first revision;
/// - `refunds`' live revision is the first, as the texts that were kept, byte for byte, their carriage returns among them.
#[test]
fn a_revision_stated_by_its_digest_is_made_live_again_as_it_was_kept() {
    let adapter = Keeping::with(Fault::Replaced);
    let text = |value: &Value| format!("{value:#}").replace('\n', "\r\n");
    let first = kept(
        "refunds",
        &text(&paying("refunds", &json!(1))),
        &[&text(&pay("Pay an order."))],
    );
    adapter.deploy(&shop(), std::slice::from_ref(&first));
    deployed(
        &adapter,
        &body(
            vec![by_document(&paying("refunds", &json!(2)))],
            &[pay("Pay an order.")],
        ),
    )
    .unwrap();

    let reply = deployed(
        &adapter,
        &body(vec![by_digest("refunds", &first.digest)], &[]),
    );

    let reply = reply.unwrap();
    assert_eq!(reply.number, number(3));
    assert_eq!(
        made(&reply.changes),
        vec![("refunds".to_owned(), first.digest.clone(), false)]
    );
    assert_eq!(live(&adapter).revisions, vec![first]);
}

/// A deployment that a stage refuses is said so, with the stage's reasons, and nothing of it is kept.
///
/// Scenario: in an empty `shop`, a deployment states two documents of `orders`; another states a document of `orders` whose edge goes to a node that it does not hold.
///
/// Expected behavior:
/// - the first is refused by the first stage, the second by the second;
/// - nothing is kept in `shop`.
#[test]
fn a_refused_deployment_is_said_so_and_nothing_of_it_is_kept() {
    let adapter = Keeping::default();
    let twice = body(
        vec![
            by_document(&document("orders", &json!(1))),
            by_document(&document("orders", &json!(2))),
        ],
        &[],
    );
    let broken = json!({
        "kinegraph": 1,
        "name": "orders",
        "nodes": [{"id": "start", "kind": "on_start@1"}],
        "edges": [{"from": "start", "to": "nowhere"}]
    });

    let first = deployed(&adapter, &twice);
    let second = deployed(&adapter, &body(vec![by_document(&broken)], &[]));

    assert!(
        matches!(
            first,
            Err(NotDeployed::Refused(Refusal::Given { reasons: _ }))
        ),
        "{first:?}"
    );
    assert!(
        matches!(
            second,
            Err(NotDeployed::Refused(Refusal::Alone { reasons: _ }))
        ),
        "{second:?}"
    );
    assert_eq!(
        live(&adapter),
        LiveKept {
            last: None,
            revisions: Vec::new(),
        }
    );
}

/// An adapter that, at its first keep, first keeps another deployment over the space's last, as one made at once with it would be.
struct Racing {
    /// The adapter that keeps.
    inner: Keeping,
    /// The revision that the other deployment makes live.
    other: Kept,
    /// Whether the other deployment was kept.
    raced: AtomicBool,
}

impl KeptDeployments for Racing {
    fn live(&self, space: &Space) -> impl Future<Output = Result<LiveKept, NotRead>> + Send {
        self.inner.live(space)
    }

    fn revisions(
        &self,
        space: &Space,
        asked: &BTreeSet<(WorkflowName, Digest)>,
    ) -> impl Future<Output = Result<Vec<Kept>, NotRead>> + Send {
        self.inner.revisions(space, asked)
    }

    fn workflows(
        &self,
        space: &Space,
        after: Option<&WorkflowName>,
        limit: NonZeroU8,
    ) -> impl Future<Output = Result<Vec<Workflow>, NotRead>> + Send {
        self.inner.workflows(space, after, limit)
    }

    fn live_of(
        &self,
        space: &Space,
        workflow: &WorkflowName,
    ) -> impl Future<Output = Result<Option<Digest>, NotRead>> + Send {
        self.inner.live_of(space, workflow)
    }

    fn keep(
        &self,
        space: &Space,
        deployment: &Deployment,
    ) -> impl Future<Output = Result<NonZeroU32, NotKept>> + Send {
        if !self.raced.swap(true, Ordering::Relaxed) {
            self.inner.deploy(space, std::slice::from_ref(&self.other));
        }
        self.inner.keep(space, deployment)
    }

    fn deployment(
        &self,
        space: &Space,
        number: NonZeroU32,
    ) -> impl Future<Output = Result<Option<releases::Deployment>, NotRead>> + Send {
        self.inner.deployment(space, number)
    }
}

/// A workflow stated by a digest that names no revision kept for it is refused at `given` as `digest_unknown`, and nothing is kept: a text that is no digest, a digest that names nothing kept, and one that names a revision kept for another workflow.
///
/// Scenario: in `shop`, where a revision of `refunds` is live, three deployments each state `orders` alone: by `not a digest`, by a digest written as deployments §1 writes one that nothing keeps, and by the digest of `refunds`' revision.
///
/// Expected behavior:
/// - each is refused at `given` with `digest_unknown` of `orders`, and nothing else;
/// - what is live after each is as it was before them.
#[test]
fn a_digest_that_names_no_revision_of_its_workflow_is_digest_unknown() {
    let adapter = Keeping::default();
    let refunds = kept("refunds", &document("refunds", &json!(1)).to_string(), &[]);
    adapter.deploy(&shop(), std::slice::from_ref(&refunds));
    let before = live(&adapter);
    let nothing = named(&document("orders", &json!(9)), &[]);
    let stated_by = |revision: &str| {
        body(
            vec![StatedWorkflow::Revision {
                name: WorkflowName::written("orders").unwrap(),
                revision: revision.to_owned(),
            }],
            &[],
        )
    };
    let unknown = Err(NotDeployed::Refused(Refusal::Given {
        reasons: vec![GivenReason::DigestUnknown {
            workflows: vec![WorkflowName::written("orders").unwrap()],
        }],
    }));

    for revision in ["not a digest", nothing.as_str(), refunds.digest.as_str()] {
        assert_eq!(
            deployed(&adapter, &stated_by(revision)),
            unknown,
            "{revision}"
        );
        assert_eq!(live(&adapter), before, "{revision}");
    }
}

/// A deployment that another was kept before is judged again against the space as that one left it, and kept after it.
///
/// Scenario: in an empty `shop`, a deployment states `orders` that gives 2; between its reading of what is live and its keep, another deployment makes `orders` that gives 9 live.
///
/// Expected behavior:
/// - it is numbered 2, and changes `orders`, where it would add it to the empty space, to the revision that gives 2;
/// - `orders`' live revision is the one that gives 2;
/// - it is kept with the instant that it was given, read once before it was first judged, and with the change that it made when judged again.
#[test]
fn a_deployment_that_another_was_kept_before_is_judged_again() {
    let other = document("orders", &json!(9));
    let adapter = Racing {
        inner: Keeping::default(),
        other: kept("orders", &other.to_string(), &[]),
        raced: AtomicBool::new(false),
    };
    let stated = document("orders", &json!(2));

    let reply = deployed(&adapter, &body(vec![by_document(&stated)], &[])).unwrap();

    assert_eq!(reply.number, number(2));
    assert_eq!(
        made(&reply.changes),
        vec![("orders".to_owned(), named(&stated, &[]), false)]
    );
    assert_eq!(
        (live(&adapter).revisions.iter())
            .map(|kept| kept.digest.clone())
            .collect::<Vec<_>>(),
        vec![named(&stated, &[])]
    );
    let kept = read_back(&adapter.inner, 2).unwrap();
    assert_eq!((kept.made_at, kept.changes), (made_at(), reply.changes));
}

/// What keeps the deployments that does not serve a read or a keep, or cannot read what it holds, is said so.
///
/// Scenario: a deployment of `orders` is asked of an adapter that is unavailable at every call, of one that cannot read at every call, of one that is unavailable at a keep alone, and of one that cannot read at a keep alone.
///
/// Expected behavior:
/// - `Unavailable`, `Unreadable`, `Unavailable` and `Unreadable`.
#[test]
fn a_store_that_does_not_serve_the_call_or_cannot_read_is_said_so() {
    let stated = body(vec![by_document(&document("orders", &json!(1)))], &[]);
    let ask = |fault: Fault| deployed(&Keeping::with(fault), &stated);

    assert_eq!(ask(Fault::Unavailable), Err(NotDeployed::Unavailable));
    assert_eq!(ask(Fault::Unreadable), Err(NotDeployed::Unreadable));
    assert_eq!(ask(Fault::KeepUnavailable), Err(NotDeployed::Unavailable));
    assert_eq!(ask(Fault::KeepUnreadable), Err(NotDeployed::Unreadable));
}

/// Texts given back that are not the revision that they were kept as are a fault of the server's own, whether of a live revision that a deployment replaces or of one stated by its digest, a manifest more among them; nothing of the deployment is kept.
///
/// Scenario: in one adapter, `refunds` is live as the texts of a revision of `orders`, and a deployment states another document of `refunds`; in another, `refunds` is live as a revision that names `shop.pay@1` kept with a manifest of `shop.ship@1` beside its own, under the digest of its document and its own manifest, and a deployment states it by that digest.
///
/// Expected behavior:
/// - each is `Unreadable`;
/// - what is live in each is as it was.
#[test]
fn texts_kept_that_are_not_the_revision_make_no_deployment() {
    let orders = kept("orders", &document("orders", &json!(1)).to_string(), &[]);
    let replaced = Kept {
        workflow: WorkflowName::written("refunds").unwrap(),
        ..orders
    };
    let refunds = paying("refunds", &json!(1));
    let own = kept(
        "refunds",
        &refunds.to_string(),
        &[pay("Pay an order.").to_string().as_str()],
    );
    let more = Kept {
        manifests: vec![
            pay("Pay an order.").to_string(),
            effect("shop.ship", "1", "Pay an order.").to_string(),
        ],
        ..own
    };
    let cases = [
        (
            replaced,
            body(vec![by_document(&document("refunds", &json!(2)))], &[]),
        ),
        (
            more.clone(),
            body(vec![by_digest("refunds", &more.digest)], &[]),
        ),
    ];

    for (planted, stated) in cases {
        let adapter = Keeping::default();
        adapter.deploy(&shop(), std::slice::from_ref(&planted));
        let before = live(&adapter);

        assert_eq!(
            deployed(&adapter, &stated),
            Err(NotDeployed::Unreadable),
            "{planted:?}"
        );
        assert_eq!(live(&adapter), before);
    }
}

/// A deployment is kept whole: who made it, when, whether it pruned, its labels, its evidence and its changes, read back by its number; evidence of no member is kept as given, and a deployment given none is kept with none (deployments §5).
///
/// Scenario: in an empty `shop`, a deployment of `orders` is made with the label `commit` and evidence that holds a list of one object, a text past ASCII and a number with a fraction; a second states `orders` again, with evidence of no member; a third, with neither.
///
/// Expected behavior:
/// - the first is read back under 1 as it was made: by `listed:ci`, at the instant given, not pruning, with its label, its evidence equal as a value to what was given, and `orders` added;
/// - the second is read back under 2 with evidence of no member and no change; the third under 3 with no label and no evidence;
/// - no deployment is read back under 4.
#[test]
fn a_deployment_is_kept_with_who_made_it_when_its_labels_evidence_and_changes() {
    let adapter = Keeping::default();
    let orders = document("orders", &json!(1));
    let labels: releases::Labels = serde_json::from_value(json!({"commit": "4fc4313"})).unwrap();
    let evidence = object(
        json!({"scenarios": [{"name": "refund", "passed": true}], "note": "é 𝄞", "seconds": 0.25}),
    );
    let first = Deploy {
        labels: Some(labels.clone()),
        evidence: Some(evidence.clone()),
        ..body(vec![by_document(&orders)], &[])
    };
    let second = Deploy {
        evidence: Some(serde_json::Map::new()),
        ..body(vec![by_document(&orders)], &[])
    };

    let made = deployed(&adapter, &first).unwrap();
    deployed(&adapter, &second).unwrap();
    deployed(&adapter, &body(vec![by_document(&orders)], &[])).unwrap();

    assert_eq!(
        read_back(&adapter, 1),
        Some(releases::Deployment {
            number: number(1),
            made_by: MADE_BY.to_owned(),
            made_at: made_at(),
            prune: false,
            labels,
            evidence: Some(evidence),
            changes: made.changes,
        })
    );
    let second = read_back(&adapter, 2).unwrap();
    assert_eq!(
        (second.evidence, second.changes),
        (Some(serde_json::Map::new()), Vec::new())
    );
    let third = read_back(&adapter, 3).unwrap();
    assert_eq!((third.labels.is_empty(), third.evidence), (true, None));
    assert_eq!(read_back(&adapter, 4), None);
}

/// A pruning deployment retires each live workflow that it does not state: the workflow has no live revision after it, `workflows` lists it with none, and the deployment is kept as one that pruned, with its retired change.
///
/// Scenario: in `shop`, `orders` and `refunds` are deployed; then a pruning deployment states `refunds` alone; then the space's workflows are listed.
///
/// Expected behavior:
/// - the second is numbered 2, and its one change is `orders` retired;
/// - what is live after it is `refunds` alone;
/// - `workflows` lists `orders` with no revision, and `refunds` with its live one;
/// - the second is read back as one that pruned, with that change.
#[test]
fn a_pruning_deployment_retires_what_it_does_not_state_and_workflows_lists_it_with_none() {
    let adapter = Keeping::default();
    let refunds = document("refunds", &json!(1));
    let both = body(
        vec![
            by_document(&document("orders", &json!(1))),
            by_document(&refunds),
        ],
        &[],
    );
    deployed(&adapter, &both).unwrap();
    let pruning = Deploy {
        prune: Some(true),
        ..body(vec![by_document(&refunds)], &[])
    };

    let reply = deployed(&adapter, &pruning).unwrap();

    let retired = Change::Retired {
        workflow: WorkflowName::written("orders").unwrap(),
    };
    assert_eq!(
        reply,
        DeployReply {
            number: number(2),
            changes: vec![retired.clone()],
        }
    );
    assert_eq!(
        (live(&adapter).revisions.iter())
            .map(|kept| kept.workflow.as_str().to_owned())
            .collect::<Vec<_>>(),
        ["refunds"]
    );
    let listed = at_once(workflows(
        &adapter,
        &shop(),
        &WorkflowsBody {
            limit: None,
            after: None,
        },
    ))
    .unwrap()
    .unwrap();
    assert_eq!(
        listed.items,
        vec![
            Workflow {
                name: WorkflowName::written("orders").unwrap(),
                revision: None,
            },
            Workflow {
                name: WorkflowName::written("refunds").unwrap(),
                revision: Some(named(&refunds, &[])),
            },
        ]
    );
    let kept = read_back(&adapter, 2).unwrap();
    assert_eq!((kept.prune, kept.changes), (true, vec![retired]));
}
