// SPDX-License-Identifier: Apache-2.0
//! The lines that the logger writes: one JSON object of `at`, `level` and `text` for each record of the program's own at its level or above, on one line (security §4).

use kinegraph_cli_log::Logger;
use log::{Level, LevelFilter, Log, Record};

use crate::streams::{Kept, RefusedOnce};

/// The instant that the tests hand the logger.
const AT: &str = "2026-12-27T10:00:00.5Z";

/// The target of a record of one of the program's crates.
const OWN: &str = "kinegraph_runner_local::limits";

/// Returns a logger at `level` that writes on what it returns, at [`AT`].
fn logger(level: LevelFilter) -> (Logger, Kept) {
    let kept = Kept::default();
    let logger = Logger::new(|| AT.to_owned(), kept.clone());
    logger.set_level(level);
    (logger, kept)
}

/// Has `logger` log `text` at `level`, as a record of `target`.
fn said(logger: &Logger, level: Level, target: &str, text: &str) {
    logger.log(
        &Record::builder()
            .args(format_args!("{text}"))
            .level(level)
            .target(target)
            .build(),
    );
}

/// A record is written as one line: an object of `at`, the instant handed to the logger, `level`, its word, and `text`, in that order, and a line feed.
///
/// Scenario: a logger at `warn`, handed a fixed instant, logs a warning of one of the program's crates.
///
/// Expected behavior:
/// - what it writes is exactly the object of the three members in the page's order, and one line feed.
#[test]
fn a_record_is_one_line_of_at_level_and_text_in_that_order() {
    let (logger, kept) = logger(LevelFilter::Warn);

    said(
        &logger,
        Level::Warn,
        OWN,
        "the timers of the store are not read",
    );

    assert_eq!(
        kept.text(),
        format!(
            "{{\"at\":\"{AT}\",\"level\":\"warn\",\"text\":\"the timers of the store are not read\"}}\n"
        )
    );
}

/// A text that holds a line feed, or a character that could end a line or steer a terminal, is written with each as its escape, and the line stays one line.
///
/// Scenario: a logger logs a text that holds U+202E, U+2028, U+0085 and a line feed between letters.
///
/// Expected behavior:
/// - the line holds `\u202e`, `\u2028`, `\u0085` and `\n`, and none of the four as itself;
/// - it is one line, and its `text` reads back as the text.
#[test]
fn a_text_that_could_end_a_line_or_steer_a_terminal_stays_one_line() {
    let (logger, kept) = logger(LevelFilter::Warn);
    let text = "a\u{202e}b\u{2028}c\u{85}d\ne";

    said(&logger, Level::Error, OWN, text);

    let written = kept.text();
    for escape in [r"\u202e", r"\u2028", r"\u0085", r"\n"] {
        assert!(written.contains(escape), "{escape}: {written}");
    }
    for character in ['\u{202e}', '\u{2028}', '\u{85}'] {
        assert!(!written.contains(character), "{character:?}");
    }
    assert_eq!(written.matches('\n').count(), 1);
    assert!(written.ends_with('\n'));
    let line: serde_json::Value = serde_json::from_str(&written).unwrap();
    assert_eq!(line["text"], text);
}

/// A record below the logger's level is not written, and one at its level or above is, each by its own word.
///
/// Scenario: for each of the four levels, a logger at it logs a record at `error`, `warn`, `info`, `debug` and `trace`.
///
/// Expected behavior:
/// - it writes the records at its level and above, in order, each with its level's word;
/// - it never writes a record at `trace`.
#[test]
fn a_record_below_the_level_is_not_written_and_one_at_it_or_above_is() {
    let words = ["error", "warn", "info", "debug"];
    let filters = [
        LevelFilter::Error,
        LevelFilter::Warn,
        LevelFilter::Info,
        LevelFilter::Debug,
    ];
    for (count, filter) in filters.into_iter().enumerate() {
        let (logger, kept) = logger(filter);
        for level in [
            Level::Error,
            Level::Warn,
            Level::Info,
            Level::Debug,
            Level::Trace,
        ] {
            said(&logger, level, OWN, "a record");
        }

        let levels: Vec<String> = (kept.text().lines())
            .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
            .map(|line| line["level"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(levels, words[..=count], "{filter}");
    }
}

/// The log holds the program's own records alone: a record whose target is no crate of the program's is not written, whatever its level.
///
/// Scenario: a logger at `debug` logs a warning of the targets `rustls::client::hs`, `tokio`, `kinegraphs`, `kinegraph`, `kinegraph::serve` and `kinegraph_cli_runtime`.
///
/// Expected behavior:
/// - the last three are written, and the first three are not.
#[test]
fn a_record_of_a_library_is_not_written() {
    let (logger, kept) = logger(LevelFilter::Debug);
    let targets = [
        "rustls::client::hs",
        "tokio",
        "kinegraphs",
        "kinegraph",
        "kinegraph::serve",
        "kinegraph_cli_runtime",
    ];
    for target in targets {
        said(&logger, Level::Warn, target, target);
    }

    let written: Vec<String> = (kept.text().lines())
        .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
        .map(|line| line["text"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(
        written,
        ["kinegraph", "kinegraph::serve", "kinegraph_cli_runtime"]
    );
}

/// A write that the stream refuses is dropped, and the next record is written as if it had not been.
///
/// Scenario: a logger whose stream refuses its first write logs two warnings.
///
/// Expected behavior:
/// - nothing panics;
/// - the stream holds the second line alone.
#[test]
fn a_write_that_the_stream_refuses_is_dropped_and_the_next_is_written() {
    let kept = Kept::default();
    let logger = Logger::new(|| AT.to_owned(), RefusedOnce::new(kept.clone()));

    said(&logger, Level::Warn, OWN, "first");
    said(&logger, Level::Warn, OWN, "second");
    logger.flush();

    let line: serde_json::Value = serde_json::from_str(&kept.text()).unwrap();
    assert_eq!(kept.text().lines().count(), 1);
    assert_eq!(line["text"], "second");
}
