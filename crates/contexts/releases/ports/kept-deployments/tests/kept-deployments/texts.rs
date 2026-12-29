// SPDX-License-Identifier: Apache-2.0
//! What a store keeps as texts: a digest, read back from its text, and the lists of what differs, each by its name.

use kinegraph_graphs::{Digest, KindAndVersion, Name};
use kinegraph_kept_deployments::{NotRead, digest_of, listed};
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

/// What differs is three lists, of the nodes, of the fields and of the kinds, each by its name, with its texts in their order, and an empty list is there too.
///
/// Scenario: what differs in two nodes, a field and a kind, and what differs in nothing, are each listed.
///
/// Expected behavior:
/// - the first is `nodes` with the two in their order, `fields` with the field and `kinds` with the kind and its version;
/// - the second is the same three names, each with no text.
#[test]
fn what_differs_is_listed_by_name() {
    let differs = Differs {
        nodes: ["refund", "charge"].map(|id| Name(id.to_owned())).to_vec(),
        fields: vec!["edges".to_owned()],
        kinds: vec![KindAndVersion("shop.pay@2".to_owned())],
    };
    let nothing = Differs {
        nodes: Vec::new(),
        fields: Vec::new(),
        kinds: Vec::new(),
    };

    assert_eq!(
        listed(&differs),
        [
            ("nodes", vec!["refund", "charge"]),
            ("fields", vec!["edges"]),
            ("kinds", vec!["shop.pay@2"]),
        ]
    );
    assert_eq!(
        listed(&nothing),
        [("nodes", vec![]), ("fields", vec![]), ("kinds", vec![])]
    );
}
