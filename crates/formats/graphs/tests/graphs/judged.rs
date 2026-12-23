// SPDX-License-Identifier: Apache-2.0
//! The names whose form `written` judges: what each takes and what it refuses, a kind's namespace, what an error type opens with, and the order of names; and the words that `x-takes`, a node's `join`, its `on_error` and a retry's `exhausted` write.

use kinegraph_graphs::{
    ErrorType, Exhausted, Join, KindAndVersion, KindName, KindVersion, Name, OnError, Takes,
    WorkflowName,
};
use serde_json::Value;

use crate::name_texts::{
    Texts, error_types, kind_names, kind_versions, kinds_and_versions, names_in_a_document,
    workflow_names,
};

/// Returns the texts that `written` judges otherwise than their list says: an admitted one that it refuses or gives back changed, and a refused one that it takes.
fn misjudged(texts: &Texts, written: impl Fn(&str) -> Option<String>) -> Vec<String> {
    let admitted = (texts.admitted.iter()).filter(|text| written(text).as_ref() != Some(*text));
    let refused = (texts.refused.iter()).filter(|text| written(text).is_some());
    admitted.chain(refused).cloned().collect()
}

/// `written` gives a name of a text of its form, holding the text as it stands, and none of any other text.
///
/// Scenario: each admitted and each refused text of `name_texts.rs` is given to `written`, of a workflow's name, a name in a document, a kind's name, a kind's version, a kind with its version and an error type.
///
/// Expected behavior:
/// - each admitted text gives the name that holds it;
/// - each refused text gives none.
#[test]
fn written_takes_a_text_of_its_form_and_no_other() {
    let none = Vec::<String>::new();
    let workflows = misjudged(&workflow_names(), |text| {
        WorkflowName::written(text).map(|name| name.as_str().to_owned())
    });
    assert_eq!(workflows, none, "a workflow's name");
    let in_documents = misjudged(&names_in_a_document(), |text| {
        Name::written(text).map(|name| name.0)
    });
    assert_eq!(in_documents, none, "a name in a document");
    let names = misjudged(&kind_names(), |text| {
        KindName::written(text).map(|name| name.0)
    });
    assert_eq!(names, none, "a kind's name");
    let versions = misjudged(&kind_versions(), |text| {
        KindVersion::written(text).map(|version| version.0)
    });
    assert_eq!(versions, none, "a kind's version");
    let both = misjudged(&kinds_and_versions(), |text| {
        KindAndVersion::written(text).map(|both| both.0)
    });
    assert_eq!(both, none, "a kind with its version");
    let errors = misjudged(&error_types(), |text| {
        ErrorType::written(text).map(|error| error.0)
    });
    assert_eq!(errors, none, "an error type");
}

/// A kind's namespace is what stands before its first dot, and one of kinegraph's own has none.
///
/// Scenario: `shop.refund`, `shop.refund.v2` and `transform` are each asked their namespace, and whether they are kinegraph's own.
///
/// Expected behavior:
/// - the first two say `shop`, and are not kinegraph's own;
/// - `transform` says none, and is.
#[test]
fn a_kind_s_namespace_is_what_stands_before_its_first_dot() {
    let asked = ["shop.refund", "shop.refund.v2", "transform"].map(|name| {
        let kind = KindName(name.to_owned());
        (kind.namespace().map(str::to_owned), kind.is_own())
    });
    assert_eq!(
        asked,
        [
            (Some("shop".to_owned()), false),
            (Some("shop".to_owned()), false),
            (None, true)
        ]
    );
}

/// An error type opens with a namespace where its first part is that namespace, whole.
///
/// Scenario: `shop.busy` is asked whether it opens with `shop`, with `sho`, with `shop.busy` and with an empty text; `shopping.busy` whether it opens with `shop`; and `shop`, a text of one part, whether it opens with `shop`.
///
/// Expected behavior:
/// - `shop.busy` opens with `shop`, and with none of the other three;
/// - `shopping.busy` does not open with `shop`;
/// - a text of one part opens with none, its own text included.
#[test]
fn an_error_type_opens_with_a_namespace_that_is_its_first_part() {
    let busy = ErrorType("shop.busy".to_owned());
    let opened = ["shop", "sho", "shop.busy", ""].map(|namespace| busy.opens_with(namespace));
    assert_eq!(opened, [true, false, false, false]);
    assert!(!ErrorType("shopping.busy".to_owned()).opens_with("shop"));
    assert!(!ErrorType("shop".to_owned()).opens_with("shop"));
}

/// A kind's name, a kind's version and a workflow's name are ordered as their texts are, so a kind with its version sorts by the kind and then by the version, each compared as text, as a lock file sorts its manifests (manifest §5).
///
/// Scenario: `shop.refund` at `10`, `shop.refund` at `2`, `Shop` at `1` and `shop.pick` at `1` are sorted as pairs of a name and a version; and the workflows `b` and `a-1` are sorted.
///
/// Expected behavior:
/// - the pairs come as `Shop` at `1`, `shop.pick` at `1`, `shop.refund` at `10`, `shop.refund` at `2`;
/// - the workflows come as `a-1`, `b`.
#[test]
fn names_are_ordered_as_their_texts_are() {
    let pair =
        |kind: &str, version: &str| (KindName(kind.to_owned()), KindVersion(version.to_owned()));
    let mut pairs = [
        pair("shop.refund", "10"),
        pair("shop.refund", "2"),
        pair("Shop", "1"),
        pair("shop.pick", "1"),
    ];
    pairs.sort();
    assert_eq!(
        pairs,
        [
            pair("Shop", "1"),
            pair("shop.pick", "1"),
            pair("shop.refund", "10"),
            pair("shop.refund", "2"),
        ]
    );
    let mut workflows = [
        WorkflowName::written("b").unwrap(),
        WorkflowName::written("a-1").unwrap(),
    ];
    workflows.sort();
    assert_eq!(
        workflows,
        [
            WorkflowName::written("a-1").unwrap(),
            WorkflowName::written("b").unwrap()
        ]
    );
}

/// `x-takes` writes three words, the ones of manifest §2's table in its order, and each is read back as what it says; any other text says nothing.
///
/// Scenario: every case of `Takes` is written as its word, each word is read back, and `literal`, `Expression` and an empty text are read.
///
/// Expected behavior:
/// - the words are `expression`, `template` and `secret`;
/// - each word reads back as its case;
/// - the three other texts read as none.
#[test]
fn x_takes_writes_three_words_and_reads_no_other() {
    let words = Takes::ALL.map(Takes::word);
    assert_eq!(words, ["expression", "template", "secret"]);
    assert_eq!(words.map(Takes::written), Takes::ALL.map(Some));
    let others = ["literal", "Expression", ""].map(Takes::written);
    assert_eq!(others, [None, None, None]);
}

/// A node's `join` is one of six words and its `on_error` one of two, the ones of foundations §2.2's table and of document §2's row, in their order; each is the word that the document writes, and is read back as what it says; any other text says nothing.
///
/// Scenario: every case of `Join` and of `OnError` is written as its word and as JSON, each word is read back, and `one_success`, `All_success`, `continue_run` and an empty text are read.
///
/// Expected behavior:
/// - the joins' words are `all_success`, `none_failed_min_one_success`, `all_done`, `any_success`, `any_failed` and `all_failed`, and those of `on_error` are `fail_run` and `continue`;
/// - each case is written as JSON as its word;
/// - each word reads back as its case;
/// - the four other texts read as none, of either.
#[test]
fn a_join_and_on_error_write_their_pages_words_and_read_no_other() {
    let joins = Join::ALL.map(Join::word);
    assert_eq!(
        joins,
        [
            "all_success",
            "none_failed_min_one_success",
            "all_done",
            "any_success",
            "any_failed",
            "all_failed",
        ]
    );
    assert_eq!(
        Join::ALL.map(|join| serde_json::to_value(join).ok()),
        joins.map(|word| Some(Value::from(word)))
    );
    assert_eq!(joins.map(Join::written), Join::ALL.map(Some));
    let on_error = OnError::ALL.map(OnError::word);
    assert_eq!(on_error, ["fail_run", "continue"]);
    assert_eq!(
        OnError::ALL.map(|on_error| serde_json::to_value(on_error).ok()),
        on_error.map(|word| Some(Value::from(word)))
    );
    assert_eq!(on_error.map(OnError::written), OnError::ALL.map(Some));
    let others = ["one_success", "All_success", "continue_run", ""];
    assert_eq!(others.map(Join::written), [None; 4]);
    assert_eq!(others.map(OnError::written), [None; 4]);
}

/// A retry's `exhausted` is one of two words, the ones of document §2's row, in their order; each is the word that the document writes, and is read back as what it says; any other text says nothing.
///
/// Scenario: both cases of `Exhausted` are written as their words and as JSON, each word is read back, and `retry`, `Fail`, `hold_run` and an empty text are read.
///
/// Expected behavior:
/// - the words are `fail` and `hold`;
/// - each case is written as JSON as its word;
/// - each word reads back as its case;
/// - the four other texts read as none.
#[test]
fn exhausted_writes_its_page_s_words_and_reads_no_other() {
    let words = Exhausted::ALL.map(Exhausted::word);
    assert_eq!(words, ["fail", "hold"]);
    assert_eq!(
        Exhausted::ALL.map(|exhausted| serde_json::to_value(exhausted).ok()),
        words.map(|word| Some(Value::from(word)))
    );
    assert_eq!(words.map(Exhausted::written), Exhausted::ALL.map(Some));
    let others = ["retry", "Fail", "hold_run", ""];
    assert_eq!(others.map(Exhausted::written), [None; 4]);
}
