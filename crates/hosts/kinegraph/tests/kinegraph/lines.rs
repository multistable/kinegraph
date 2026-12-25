// SPDX-License-Identifier: Apache-2.0
//! What the tests read of the program's lines: the parts of a refusal's line, and what they are to be for a refusal of a leaf's own (command line §2, §5).

use std::process::Output;

use output::ProgramRefusal;
use serde_json::{Value, json};

/// Returns what the line of `refusal`, a refusal of the leaf of `path`'s own, says that these tests read: `ok`, its command, its reason, its details, its fix, and the commands of its next actions, the leaf's description and then the program's.
pub(crate) fn said(path: &str, refusal: &ProgramRefusal) -> Value {
    let reason = refusal.reason();
    json!({
        "ok": false,
        "command": format!("kinegraph {path}"),
        "reason": reason.name(),
        "details": refusal.details(),
        "fix": reason.fix(),
        "next": [format!("kinegraph describe {path}"), "kinegraph describe"],
    })
}

/// Returns the parts of the line `line` that [`said`] gives.
pub(crate) fn parts(line: &str) -> Value {
    let line: Value = serde_json::from_str(line).unwrap();
    let next: Vec<&Value> = (line["next_actions"].as_array().unwrap().iter())
        .map(|action| &action["command"])
        .collect();
    json!({
        "ok": line["ok"],
        "command": line["command"],
        "reason": line["error"]["reason"],
        "details": line["error"]["details"],
        "fix": line["fix"],
        "next": next,
    })
}

/// Returns the parts of the one line that `ran` wrote that [`parts`] reads, where it wrote nothing on standard error; it fails the test otherwise.
pub(crate) fn line(ran: &Output) -> Value {
    let (out, err) = (
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr),
    );
    assert_eq!((out.lines().count(), err.as_ref()), (1, ""), "{out}");
    parts(&out)
}
