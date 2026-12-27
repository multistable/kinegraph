// SPDX-License-Identifier: Apache-2.0
//! The logger once it is the process's: what the `log` facade's macros say reaches it at its level, and its level moves once it is judged.

use kinegraph_cli_log::{Logger, NotInstalled, install};
use log::LevelFilter;

use crate::streams::Kept;

/// The installed logger writes what the facade's macros say of the program at its level, `warn` until it is set, and a second logger is not installed.
///
/// Scenario: a logger is installed; a warning and a note at `info` of a crate of the program's are said, and a warning of `rustls`; then its level is set to `debug`, and a note at `info` and one at `trace` are said; then a second logger is installed.
///
/// Expected behavior:
/// - the first warning is written, and neither the first note nor the warning of `rustls`;
/// - at `debug` the note at `info` is written, and the one at `trace` is not;
/// - the second logger is refused as [`NotInstalled`].
#[test]
fn the_installed_logger_writes_the_records_of_the_facade_at_its_level() {
    let kept = Kept::default();
    let installed = install(Logger::new(
        || "2026-12-27T10:00:00Z".to_owned(),
        kept.clone(),
    ))
    .unwrap();

    log::warn!(target: "kinegraph_cli_log", "a warning");
    log::info!(target: "kinegraph_cli_log", "a first note");
    log::warn!(target: "rustls::conn", "a library's warning");
    installed.set_level(LevelFilter::Debug);
    log::info!(target: "kinegraph_cli_log", "a second note");
    log::trace!(target: "kinegraph_cli_log", "a trace");
    let second = install(Logger::new(String::new, Kept::default()));

    let texts: Vec<String> = (kept.text().lines())
        .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
        .map(|line| line["text"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(texts, ["a warning", "a second note"]);
    assert_eq!(second.err(), Some(NotInstalled));
}
