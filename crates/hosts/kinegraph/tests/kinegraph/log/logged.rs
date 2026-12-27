// SPDX-License-Identifier: Apache-2.0
//! What the tests read of the program's log: each line's level and text, once the line is shown to be of the form that security §4 gives it.

use serde_json::{Map, Value};

/// Returns the level and the text of each line of `stderr`, the program's log, once each is shown to be one JSON object of `at`, `level` and `text`, in that order, whose `at` is an instant as the engine writes one (types §2.6).
pub(crate) fn logged(stderr: &[u8]) -> Vec<(String, String)> {
    let log = String::from_utf8(stderr.to_vec()).unwrap();
    (log.lines())
        .map(|line| {
            let read: Map<String, Value> = serde_json::from_str(line).unwrap();
            let members: Vec<&str> = read.keys().map(String::as_str).collect();
            assert_eq!(members, ["at", "level", "text"], "{line}");
            let at = read["at"].as_str().unwrap_or_default();
            assert!(at.parse::<runs::Instant>().is_ok(), "{line}");
            let text = |member: &str| read[member].as_str().unwrap().to_owned();
            (text("level"), text("text"))
        })
        .collect()
}
