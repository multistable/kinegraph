// SPDX-License-Identifier: Apache-2.0
//! What a store keeps as texts: a digest and a workflow's name, each read back from its text, and the lists of what differs, each by its name, and read back by it.

use kinegraph_graphs::{Digest, KindAndVersion, Name, WorkflowName};
use kinegraph_kept_deployments::{NotRead, digest_of, listed, read_list, workflow_of};
use kinegraph_releases::Differs;

/// A digest is read back from the text that writes it, and a text that is not written as one cannot be read back.
///
/// Scenario: a digest's own text is read; so are that text with no `sha256:`, with a digit less, and with a letter in the upper case, and an empty text.
///
/// Expected behavior:
/// - the digest's text is that digest;
/// - each other text is `Unreadable`.
#[test]
fn a_digest_is_read_back_from_its_text_alone() {
    let digits = "0a".repeat(32);
    let written = format!("sha256:{digits}");
    let digest: Digest = written.parse().unwrap();

    assert_eq!(digest_of(&written), Ok(digest));
    for text in [
        digits.as_str(),
        written.strip_suffix('a').unwrap(),
        &format!("sha256:{}", "0A".repeat(32)),
        "",
    ] {
        assert_eq!(digest_of(text), Err(NotRead::Unreadable), "{text}");
    }
}

/// A workflow's name is read back from the text that writes it, and a text that is not written as one cannot be read back.
///
/// Scenario: `orders` is read, and `Orders Two!` and an empty text.
///
/// Expected behavior:
/// - `orders` is that name;
/// - each other text is `Unreadable`.
#[test]
fn a_workflow_s_name_is_read_back_from_its_text_alone() {
    assert_eq!(
        workflow_of("orders"),
        Ok(WorkflowName::written("orders").unwrap())
    );
    for text in ["Orders Two!", ""] {
        assert_eq!(workflow_of(text), Err(NotRead::Unreadable), "{text}");
    }
}

/// What differs, for the tests of its lists: two nodes, a field and a kind.
fn differing() -> Differs {
    Differs {
        nodes: ["refund", "charge"].map(|id| Name(id.to_owned())).to_vec(),
        fields: vec!["edges".to_owned()],
        kinds: vec![KindAndVersion("shop.pay@2".to_owned())],
    }
}

/// What differs in nothing: three empty lists.
const fn nothing() -> Differs {
    Differs {
        nodes: Vec::new(),
        fields: Vec::new(),
        kinds: Vec::new(),
    }
}

/// What differs is three lists, of the nodes, of the fields and of the kinds, each by its name, with its texts in their order, and an empty list is there too.
///
/// Scenario: what differs in two nodes, a field and a kind, and what differs in nothing, are each listed.
///
/// Expected behavior:
/// - the first is `nodes` with the two in their order, `fields` with the field and `kinds` with the kind and its version;
/// - the second is the same three names, each with no text.
#[test]
fn what_differs_is_listed_by_name() {
    assert_eq!(
        listed(&differing()),
        [
            ("nodes", vec!["refund", "charge"]),
            ("fields", vec!["edges"]),
            ("kinds", vec!["shop.pay@2"]),
        ]
    );
    assert_eq!(
        listed(&nothing()),
        [("nodes", vec![]), ("fields", vec![]), ("kinds", vec![])]
    );
}

/// The lists of what differs, each read back by its name, make what they were listed from.
///
/// Scenario: what differs in two nodes, a field and a kind is listed, and each list is read back by its name into what differs in nothing.
///
/// Expected behavior:
/// - each list is read;
/// - what they make is what was listed, its nodes in their order.
#[test]
fn what_differs_is_read_back_from_its_lists() {
    let differs = differing();
    let mut read = nothing();

    for (list, names) in listed(&differs) {
        let names = names.into_iter().map(str::to_owned).collect();
        assert_eq!(read_list(&mut read, list, names), Ok(()), "{list}");
    }

    assert_eq!(read, differs);
}

/// A list that has none of the three names, or that holds a text that is no node's id or no kind with its version, cannot be read back.
///
/// Scenario: `edges` is read by the name `edges`, `Refund It!` by the name `nodes`, and `shop.pay`, with no version, by the name `kinds`.
///
/// Expected behavior:
/// - each is `Unreadable`.
#[test]
fn a_list_of_another_name_or_of_other_texts_cannot_be_read_back() {
    for (list, text) in [
        ("edges", "edges"),
        ("nodes", "Refund It!"),
        ("kinds", "shop.pay"),
    ] {
        assert_eq!(
            read_list(&mut nothing(), list, vec![text.to_owned()]),
            Err(NotRead::Unreadable),
            "{list}"
        );
    }
}
