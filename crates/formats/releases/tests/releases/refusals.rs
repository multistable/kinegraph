// SPDX-License-Identifier: Apache-2.0
//! A refusal of each reason of deployments §8, under its own stage, which the tests of releases write and those of the problem's schema validate.

use graphs::{Finding, KindAndVersion, Rule, WorkflowName};
use kinegraph_releases::{AloneReason, GivenReason, Refusal, TogetherReason};
use pointer::Pointer;

/// Returns a refusal of each of the eleven reasons of deployments §8, each under its own stage and in the page's order, with every member that it may carry; then `manifest_refused` with no kind, and `document_refused` with no workflow, each after the case that it leaves something out of.
pub(crate) fn refusals() -> Vec<Refusal> {
    let workflows = |names: &[&str]| {
        names
            .iter()
            .map(|name| WorkflowName::written(name).unwrap())
            .collect()
    };
    let finding = || Finding {
        at: Pointer::root().key("nodes"),
        location: None,
        rule: Rule::WrongForm,
        message: "Give `nodes` a list of nodes.".to_owned(),
    };
    let kind = || KindAndVersion("shop.refund@1".to_owned());
    let given = |reason| Refusal::Given {
        reasons: vec![reason],
    };
    let alone = |reason| Refusal::Alone {
        reasons: vec![reason],
    };
    let together = |reason| Refusal::Together {
        reasons: vec![reason],
    };
    let two = || workflows(&["caller", "callee"]);
    vec![
        given(GivenReason::NameTwice {
            workflows: workflows(&["refund"]),
        }),
        given(GivenReason::DigestUnknown {
            workflows: workflows(&["refund"]),
        }),
        given(GivenReason::ManifestUnasked {
            workflows: Vec::new(),
            kind: kind(),
        }),
        given(GivenReason::ManifestRefused {
            workflows: Vec::new(),
            kind: Some(kind()),
            finding: finding(),
        }),
        given(GivenReason::ManifestRefused {
            workflows: Vec::new(),
            kind: None,
            finding: finding(),
        }),
        alone(AloneReason::DocumentRefused {
            workflows: workflows(&["refund"]),
            finding: finding(),
        }),
        alone(AloneReason::DocumentRefused {
            workflows: Vec::new(),
            finding: finding(),
        }),
        alone(AloneReason::Placeholder {
            workflows: workflows(&["refund"]),
        }),
        together(TogetherReason::CalleeNotLive { workflows: two() }),
        together(TogetherReason::CallerUnfit { workflows: two() }),
        together(TogetherReason::CallPortCap {
            workflows: workflows(&["caller"]),
        }),
        together(TogetherReason::CallCycle { workflows: two() }),
        together(TogetherReason::SlugTwice { workflows: two() }),
    ]
}
