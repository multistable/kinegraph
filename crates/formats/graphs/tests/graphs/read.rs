// SPDX-License-Identifier: Apache-2.0
//! The four names of graphs that are read back from JSON as they are written, the two that are read back only where their `written` takes the text, the two ports that the format names, whether a kind's name is kinegraph's own, and a kind and its version joined and read apart.

use kinegraph_graphs::{ErrorType, KindAndVersion, KindName, KindVersion, Name, WorkflowName};
use serde_json::json;

/// A name in a document, a kind's name and its version, and an error type are read back as they are written.
///
/// Scenario: `refund`, `shop.refund`, `1` and `shop.busy` are read from JSON, each as its name.
///
/// Expected behavior:
/// - each holds the text that was written, and writes it again.
#[test]
fn each_name_is_read_back_as_it_is_written() {
    let name: Name = serde_json::from_value(json!("refund")).unwrap();
    let kind: KindName = serde_json::from_value(json!("shop.refund")).unwrap();
    let version: KindVersion = serde_json::from_value(json!("1")).unwrap();
    let error: ErrorType = serde_json::from_value(json!("shop.busy")).unwrap();
    assert_eq!(
        (
            name.0.as_str(),
            kind.0.as_str(),
            version.0.as_str(),
            error.0.as_str()
        ),
        ("refund", "shop.refund", "1", "shop.busy")
    );
    let written = [json!(name), json!(kind), json!(version), json!(error)];
    assert_eq!(
        written,
        [
            json!("refund"),
            json!("shop.refund"),
            json!("1"),
            json!("shop.busy")
        ]
    );
}

/// A workflow's name and a kind with its version are read back from JSON only where their `written` takes the text, and are refused where it does not.
///
/// Scenario: `refund-2` and `shop.refund@1` are read from JSON, each as its name; then `refund--2`, `Refund`, `shop.refund` with no version, `shop.refund@` and `@1`, and a number in place of either.
///
/// Expected behavior:
/// - the first two are read, each as `written` gives it, and write the text again;
/// - each of the others is refused.
#[test]
fn a_workflow_s_name_and_a_kind_with_its_version_are_read_only_as_written_takes_them() {
    let workflow: WorkflowName = serde_json::from_value(json!("refund-2")).unwrap();
    let kind: KindAndVersion = serde_json::from_value(json!("shop.refund@1")).unwrap();
    assert_eq!(
        (Some(&workflow), Some(&kind)),
        (
            WorkflowName::written("refund-2").as_ref(),
            KindAndVersion::written("shop.refund@1").as_ref()
        )
    );
    assert_eq!(
        (json!(workflow), json!(kind)),
        (json!("refund-2"), json!("shop.refund@1"))
    );

    let workflows = [json!("refund--2"), json!("Refund"), json!(2)];
    let kinds = [
        json!("shop.refund"),
        json!("shop.refund@"),
        json!("@1"),
        json!(1),
    ];
    let read_workflows: Vec<bool> = (workflows.into_iter())
        .map(|text| serde_json::from_value::<WorkflowName>(text).is_ok())
        .collect();
    let read_kinds: Vec<bool> = (kinds.into_iter())
        .map(|text| serde_json::from_value::<KindAndVersion>(text).is_ok())
        .collect();
    assert_eq!(
        (read_workflows, read_kinds),
        (vec![false; 3], vec![false; 4])
    );
}

/// The format names the two ports that the engine writes: `main` and `error`, each written as any other name is.
///
/// Scenario: `Name::main()` and `Name::error()` are written as JSON.
///
/// Expected behavior:
/// - they are written `"main"` and `"error"`, and are two names.
#[test]
fn the_format_names_the_ports_main_and_error() {
    assert_eq!(serde_json::to_value(Name::main()).unwrap(), json!("main"));
    assert_eq!(serde_json::to_value(Name::error()).unwrap(), json!("error"));
    assert_ne!(Name::main(), Name::error());
}

/// A kind's name is one of kinegraph's own where it has no namespace, and only there.
///
/// Scenario: `transform`, `on-start_2`, `shop.refund` and `shop.refund.v2` are each asked whether they are kinegraph's own.
///
/// Expected behavior:
/// - the two with no dot are its own;
/// - the two with a namespace and a dot are not.
#[test]
fn a_kind_s_name_is_kinegraph_s_own_where_it_has_no_namespace() {
    let own = ["transform", "on-start_2", "shop.refund", "shop.refund.v2"]
        .map(|name| KindName(name.to_owned()).is_own());
    assert_eq!(own, [true, true, false, false]);
}

/// A kind and its version are joined as a document writes them, and read apart again at the first `@`.
///
/// Scenario: `shop.refund.v2` at `1`, and `shop.refund` at `1.0-rc`, are each joined; the joined text is read apart; and the text `shop.refund`, which holds no `@`, is read apart.
///
/// Expected behavior:
/// - each is joined `name@version`, and gives back its kind's name and its version, dots and the hyphen kept;
/// - the text with no `@` gives the whole text as the name and an empty version.
#[test]
fn a_kind_and_its_version_are_joined_and_read_apart() {
    for (name, version, written) in [
        ("shop.refund.v2", "1", "shop.refund.v2@1"),
        ("shop.refund", "1.0-rc", "shop.refund@1.0-rc"),
    ] {
        let (name, version) = (KindName(name.to_owned()), KindVersion(version.to_owned()));
        let joined = KindAndVersion::of(&name, &version);
        assert_eq!(joined, KindAndVersion(written.to_owned()));
        assert_eq!((joined.kind(), joined.version()), (name, version));
    }
    let unjoined = KindAndVersion("shop.refund".to_owned());
    assert_eq!(
        (unjoined.kind(), unjoined.version()),
        (
            KindName("shop.refund".to_owned()),
            KindVersion(String::new())
        )
    );
}
