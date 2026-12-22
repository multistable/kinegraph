// SPDX-License-Identifier: Apache-2.0
//! The error types that the engine makes, against the four tables of errors §3, read from the page: each written as the page writes it and reached back only from that word, by no serializer, and what each says of another attempt; against errors §4, which of them a failure may name; and against errors §5, which error types an attempt can fail with.

use std::collections::BTreeMap;

use kinegraph_graphs::{
    AnotherAttempt, ConnectionField, EngineErrorType, ErrorType, StatedFailure,
};

use crate::tables::{quoted, table};

/// The page of errors.
const PAGE: &str = include_str!("../../../../../docs/spec/errors.md");

/// The headings of errors §3's four tables, in their order. Each table opens with the same header, so each is read from its own heading on.
const SECTIONS: [&str; 4] = [
    "### 3.1 Of a firing",
    "### 3.2 Of an item",
    "### 3.3 Of a run",
    "### 3.4 Of a subscription",
];

/// Returns each word of errors §3's four tables, in their order, with the text of §3.1's last column, "Another attempt", in its row, and none for the other three tables; or none where a heading, a table or a cell is not where the page puts it.
fn page() -> Option<Vec<(String, Option<String>)>> {
    let mut words = Vec::new();
    for (index, heading) in SECTIONS.into_iter().enumerate() {
        let section = PAGE.get(PAGE.find(heading)?..)?;
        for cells in table(section, "| `type` | Made where")?.into_iter().skip(1) {
            let last = if index == 0 {
                Some(cells.get(4)?.clone())
            } else {
                None
            };
            for word in quoted(cells.get(1)?) {
                words.push((word, last.clone()));
            }
        }
    }
    Some(words)
}

/// Returns what §3.1's last column says, as the closed set says it: none where the cell is empty, or where the type is of another table; or the cell's text where it is none of the column's four.
fn column(cell: Option<&str>) -> Result<Option<AnotherAttempt>, String> {
    match cell {
        Some("allowed") => Ok(Some(AnotherAttempt::Allowed)),
        Some("not allowed") => Ok(Some(AnotherAttempt::NotAllowed)),
        Some("as the failure said") => Ok(Some(AnotherAttempt::AsTheFailureSaid)),
        Some("") | None => Ok(None),
        Some(other) => Err(other.to_owned()),
    }
}

/// Each of the engine's error types is written as the page writes it, and reached back from that word.
///
/// Scenario: the words of errors §3's four tables are read from the page in their order, and the cases of `ALL` are written as text and as open error types, in theirs.
///
/// Expected behavior:
/// - the cases' words are the page's, in the page's order, and no more;
/// - each case's open error type is its word, and is reached back as the case.
#[test]
fn each_error_type_is_written_as_the_page_writes_it_and_read_back() {
    let words: Vec<String> = page()
        .expect("errors §3 has its four tables")
        .into_iter()
        .map(|(word, _)| word)
        .collect();
    let written: Vec<String> = EngineErrorType::ALL
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(written, words);
    for case in EngineErrorType::ALL {
        assert_eq!(case.error_type(), ErrorType(case.to_string()));
        assert_eq!(EngineErrorType::of(&case.error_type()), Some(case));
    }
}

/// An open error type is one of the engine's where its text is one of the page's words, and none where it is anything else, a kind's own or a near-word.
///
/// Scenario: each word of errors §3's tables is asked as an open error type; then the kind's own `shop.busy` and `attempt.lost.again`, and the near-words `Attempt.Lost`, ` attempt.lost`, `attempt.lost `, `attempt_lost`, `AttemptLost` and the empty text.
///
/// Expected behavior:
/// - each of the page's words is the case that writes it;
/// - the kind's own are none;
/// - each near-word is none: a word is not reached in another case, with a space around it, with another separator, as a case's Rust name, or from nothing.
#[test]
fn an_open_error_type_is_the_engine_s_only_where_its_word_is() {
    for (word, _) in page().expect("errors §3 has its four tables") {
        let case = EngineErrorType::of(&ErrorType(word.clone()));
        assert_eq!(
            case.map(|case| case.to_string()),
            Some(word.clone()),
            "{word}"
        );
    }
    for other in [
        "shop.busy",
        "attempt.lost.again",
        "Attempt.Lost",
        " attempt.lost",
        "attempt.lost ",
        "attempt_lost",
        "AttemptLost",
        "",
    ] {
        assert_eq!(
            EngineErrorType::of(&ErrorType(other.to_owned())),
            None,
            "{other:?}"
        );
    }
}

/// What the rule for retries may do after each error type is errors §3.1's last column, and none where the column is empty or the type is of another table.
///
/// Scenario: each word of errors §3's tables is read from the page with its row's last column of §3.1, and its case is asked what another attempt may do.
///
/// Expected behavior:
/// - "allowed" is `Allowed`, "not allowed" is `NotAllowed` and "as the failure said" is `AsTheFailureSaid`;
/// - an empty cell, and every type of §3.2, §3.3 and §3.4, is none.
#[test]
fn another_attempt_is_the_last_column_of_the_page() {
    for (word, cell) in page().expect("errors §3 has its four tables") {
        let case =
            EngineErrorType::of(&ErrorType(word.clone())).expect("the page's word is a case");
        assert_eq!(
            case.another_attempt(),
            column(cell.as_deref()).expect("§3.1's last column holds one of its four texts"),
            "{word}"
        );
    }
}

/// A failure may name four of the engine's error types though the kind states them not: those that a library or a provider makes (errors §4).
///
/// Scenario: each of the cases is asked whether a failure may name it, against the four that errors §4 names in a sentence, written out here by hand.
///
/// Expected behavior:
/// - `attempt.crashed`, `secret.not_found`, `connection.not_found` and `config.violated` may be named;
/// - no other may.
#[test]
fn a_failure_may_name_the_four_that_a_library_makes() {
    let four = [
        "attempt.crashed",
        "secret.not_found",
        "connection.not_found",
        "config.violated",
    ];
    for case in EngineErrorType::ALL {
        let word = case.to_string();
        assert_eq!(case.in_a_failure(), four.contains(&word.as_str()), "{word}");
    }
}

/// An attempt can fail with the error types that its kind states, and with those of errors §3.1 whose last column is not empty, but for the two of a mounted process alone, and `connection.not_found` only where the kind takes a connection (errors §5).
///
/// Scenario: each word of errors §3's tables is read from the page with its row's last column of §3.1, and asked whether an attempt can fail with it, for a kind that states `shop.busy` and takes no connection, and for one that states nothing and may or must name a connection; and `shop.busy` and `shop.closed` are asked of both kinds.
///
/// Expected behavior:
/// - a word whose last column is empty, or of another table, is never one;
/// - `attempt.no_runner` and `closing.missing` are never one;
/// - `connection.not_found` is one where the kind takes a connection, under either word, and not where it takes none;
/// - every other word of a last column that is not empty is one, for each kind;
/// - `shop.busy` is one for the kind that states it alone, and `shop.closed` for neither.
#[test]
fn an_attempt_fails_with_its_kind_s_types_and_the_rows_that_settle_one() {
    let busy = ErrorType("shop.busy".to_owned());
    let stated = BTreeMap::from([(
        busy.clone(),
        StatedFailure {
            description: "The desk is closed.".to_owned(),
            details: None,
        },
    )]);
    let kinds = [
        (Some(&stated), None),
        (None, Some(ConnectionField::Optional)),
        (None, Some(ConnectionField::Required)),
    ];
    for (word, cell) in page().expect("errors §3 has its four tables") {
        let error_type = ErrorType(word.clone());
        for (failures, connection) in kinds {
            let expected = match word.as_str() {
                "attempt.no_runner" | "closing.missing" => false,
                "connection.not_found" => connection.is_some(),
                _ => !cell.as_deref().unwrap_or("").is_empty(),
            };
            assert_eq!(
                error_type.fails_an_attempt(failures, connection),
                expected,
                "{word} for {connection:?}"
            );
        }
    }
    let closed = ErrorType("shop.closed".to_owned());
    assert!(busy.fails_an_attempt(Some(&stated), None));
    assert!(!busy.fails_an_attempt(None, Some(ConnectionField::Optional)));
    assert!(!closed.fails_an_attempt(Some(&stated), None));
    assert!(!closed.fails_an_attempt(None, Some(ConnectionField::Required)));
}
