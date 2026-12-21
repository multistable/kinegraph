// SPDX-License-Identifier: Apache-2.0
//! The error types that the engine makes, against errors §3: each written as the page writes it and read back only from that word, the way back from an open error type, and what each says of another attempt and of a failure.

use kinegraph_graphs::{AnotherAttempt, EngineErrorType, ErrorType};
use serde_json::{Value, json};

/// The 28 words of errors §3's four tables, in their order, written out from the page.
const WORDS: [&str; 28] = [
    "attempt.lost",
    "attempt.timed_out",
    "attempt.no_worker",
    "attempt.no_runner",
    "attempt.crashed",
    "closing.missing",
    "result.violated",
    "failure.violated",
    "secret.not_found",
    "connection.not_found",
    "config.violated",
    "expression.failed",
    "emission.violated",
    "collect.tolerance_exceeded",
    "call.not_live",
    "call.not_callable",
    "call.arguments_violated",
    "call.too_deep",
    "call.not_completed",
    "run.ended",
    "item.upstream_failed",
    "item.skipped",
    "run.unanswered_failure",
    "run.stalled",
    "run.no_output",
    "engine.failed",
    "engine.lost",
    "subscription.no_result",
];

/// Each of the engine's error types is written as the page writes it, and read back from that word.
///
/// Scenario: each of the 28 in the order of `ALL` is written as JSON, as text and as an open error type, and its word is read back.
///
/// Expected behavior:
/// - the words are the page's 28, in the page's order;
/// - each is read back as the error type that wrote it.
#[test]
fn each_error_type_is_written_as_the_page_writes_it_and_read_back() {
    let written: Vec<Value> = EngineErrorType::ALL
        .iter()
        .map(|case| json!(case))
        .collect();
    assert_eq!(written, WORDS.map(Value::from));
    for (case, word) in EngineErrorType::ALL.into_iter().zip(WORDS) {
        assert_eq!(case.to_string(), word);
        assert_eq!(case.error_type(), ErrorType(word.to_owned()));
        let read: EngineErrorType = serde_json::from_value(json!(word)).unwrap();
        assert_eq!(read, case);
    }
}

/// A text that is none of the 28 is refused.
///
/// Scenario: a kind's own error type, a word of the page with another case or another separator, a case's Rust name, an empty text and a number are read as one of the engine's error types.
///
/// Expected behavior:
/// - each is refused.
#[test]
fn a_text_that_is_none_of_them_is_refused() {
    for refused in [
        json!("shop.busy"),
        json!("Attempt.Lost"),
        json!("attempt_lost"),
        json!("AttemptLost"),
        json!(""),
        json!(1),
    ] {
        assert!(
            serde_json::from_value::<EngineErrorType>(refused.clone()).is_err(),
            "{refused}"
        );
    }
}

/// An open error type is one of the engine's where its text is one of the 28 words, and none where it is a kind's own.
///
/// Scenario: each of the 28 words and the kind's own `shop.busy` and `attempt.lost.again` are asked as open error types.
///
/// Expected behavior:
/// - each of the 28 is its case;
/// - the kind's own are none.
#[test]
fn an_open_error_type_is_the_engine_s_only_where_its_word_is() {
    for (case, word) in EngineErrorType::ALL.into_iter().zip(WORDS) {
        assert_eq!(EngineErrorType::of(&ErrorType(word.to_owned())), Some(case));
    }
    for own in ["shop.busy", "attempt.lost.again"] {
        assert_eq!(
            EngineErrorType::of(&ErrorType(own.to_owned())),
            None,
            "{own}"
        );
    }
}

/// What the rule for retries may do after each error type is errors §3.1's last column, and none where the column is empty or the type is not of §3.1.
///
/// Scenario: each of the 28 is asked what another attempt may do, against the rows of the page written out by hand.
///
/// Expected behavior:
/// - `attempt.lost`, `attempt.timed_out`, `attempt.no_worker`, `attempt.crashed` and `result.violated` allow one;
/// - `attempt.no_runner`, `closing.missing`, `secret.not_found`, `connection.not_found` and `config.violated` allow none;
/// - `failure.violated` does as the failure said;
/// - every other is none.
#[test]
fn another_attempt_is_the_last_column_of_the_page() {
    let column = |word: &str| match word {
        "attempt.lost" | "attempt.timed_out" | "attempt.no_worker" | "attempt.crashed"
        | "result.violated" => Some(AnotherAttempt::Allowed),
        "attempt.no_runner"
        | "closing.missing"
        | "secret.not_found"
        | "connection.not_found"
        | "config.violated" => Some(AnotherAttempt::NotAllowed),
        "failure.violated" => Some(AnotherAttempt::AsTheFailureSaid),
        _ => None,
    };
    for (case, word) in EngineErrorType::ALL.into_iter().zip(WORDS) {
        assert_eq!(case.another_attempt(), column(word), "{word}");
    }
}

/// A failure may name four of the engine's error types though the kind states them not: those that a library or a provider makes (errors §4).
///
/// Scenario: each of the 28 is asked whether a failure may name it.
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
    for (case, word) in EngineErrorType::ALL.into_iter().zip(WORDS) {
        assert_eq!(case.in_a_failure(), four.contains(&word), "{word}");
    }
}
