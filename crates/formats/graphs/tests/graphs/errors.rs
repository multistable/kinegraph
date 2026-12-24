// SPDX-License-Identifier: Apache-2.0
//! The error types that the engine makes, against the four tables of errors §3, read from the page: each written as the page writes it and reached back only from that word, by no serializer, and what each says of another attempt; against errors §4, which of them a failure may name, and against machine §2, which a failure that the engine made may name; and against errors §5, of which kinds an attempt can fail with each error type.

use kinegraph_graphs::{AnotherAttempt, EngineErrorType, ErrorType, FailsAnAttempt};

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

/// What a failure of an error type says in `retryable`, as its row says it, is read from errors §3.1's last column: true where another attempt is allowed, false where none is, and none where the row leaves it to the failure.
///
/// Scenario: each word of errors §3's tables is read from the page with its row's last column of §3.1, and its row, where it has one, is asked what a failure of it says in `retryable`.
///
/// Expected behavior:
/// - "allowed" says true, "not allowed" says false, and "as the failure said" says none;
/// - an empty cell, and every type of §3.2, §3.3 and §3.4, has no row to ask.
#[test]
fn a_row_says_in_retryable_what_its_last_column_says() {
    for (word, cell) in page().expect("errors §3 has its four tables") {
        let expected = column(cell.as_deref())
            .expect("§3.1's last column holds one of its four texts")
            .map(|another| match another {
                AnotherAttempt::Allowed => Some(true),
                AnotherAttempt::NotAllowed => Some(false),
                AnotherAttempt::AsTheFailureSaid => None,
            });
        let case =
            EngineErrorType::of(&ErrorType(word.clone())).expect("the page's word is a case");
        assert_eq!(
            case.another_attempt().map(AnotherAttempt::retryable),
            expected,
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

/// A failure that the engine made of an attempt may name six of the engine's error types: the three of worker §4, `attempt.no_runner` and the two `violated` of a result and a failure (machine §2).
///
/// Scenario: each of the cases is asked whether a made failure may name it, against the six that machine §2 names in a sentence, written out here by hand; and each is asked what its row says of another attempt and whether a failure may name it.
///
/// Expected behavior:
/// - `attempt.lost`, `attempt.timed_out`, `attempt.no_worker`, `attempt.no_runner`, `result.violated` and `failure.violated` may be named, and no other;
/// - each of the six settles an attempt, its row's last column not empty, and is none of the four that a failure may name;
/// - of the cases that settle an attempt, `closing.missing` alone is named by neither a failure nor a made failure.
#[test]
fn a_made_failure_may_name_the_six_with_which_the_engine_or_a_runner_fails_an_attempt() {
    let six = [
        "attempt.lost",
        "attempt.timed_out",
        "attempt.no_worker",
        "attempt.no_runner",
        "result.violated",
        "failure.violated",
    ];
    for case in EngineErrorType::ALL {
        let word = case.to_string();
        assert_eq!(
            case.in_a_made_failure(),
            six.contains(&word.as_str()),
            "{word}"
        );
        if case.in_a_made_failure() {
            assert!(case.another_attempt().is_some(), "{word}");
            assert!(!case.in_a_failure(), "{word}");
        }
    }
    let named_by_neither: Vec<String> = EngineErrorType::ALL
        .into_iter()
        .filter(|case| {
            case.another_attempt().is_some() && !case.in_a_failure() && !case.in_a_made_failure()
        })
        .map(|case| case.to_string())
        .collect();
    assert_eq!(named_by_neither, ["closing.missing"]);
}

/// Of which kinds an attempt can fail with an error type is errors §5's: of every kind, a type of errors §3.1 whose last column is not empty; of a kind that takes a connection, `connection.not_found`; of no kind, the two of a mounted process and every other type that the engine makes; and of a kind that states it, a type that the engine does not make.
///
/// Scenario: each word of errors §3's tables is read from the page with its line's last column of §3.1, and asked of which kinds an attempt can fail with it; and `shop.busy`, a kind's own type, is asked.
///
/// Expected behavior:
/// - `attempt.no_runner` and `closing.missing` are of no kind;
/// - `connection.not_found` is of a kind that takes a connection;
/// - every other word whose last column is not empty is of every kind;
/// - every word whose last column is empty, or that another table holds, is of no kind;
/// - `shop.busy` is of a kind that states it.
#[test]
fn an_attempt_fails_with_a_type_of_the_kinds_that_errors_5_says() {
    for (word, cell) in page().expect("errors §3 has its four tables") {
        let expected = match word.as_str() {
            "attempt.no_runner" | "closing.missing" => FailsAnAttempt::OfNoKind,
            "connection.not_found" => FailsAnAttempt::OfAKindThatTakesAConnection,
            _ if cell.as_deref().is_some_and(|cell| !cell.is_empty()) => {
                FailsAnAttempt::OfEveryKind
            }
            _ => FailsAnAttempt::OfNoKind,
        };
        assert_eq!(
            ErrorType(word.clone()).fails_an_attempt(),
            expected,
            "{word}"
        );
    }
    assert_eq!(
        ErrorType("shop.busy".to_owned()).fails_an_attempt(),
        FailsAnAttempt::OfAKindThatStatesIt
    );
}
