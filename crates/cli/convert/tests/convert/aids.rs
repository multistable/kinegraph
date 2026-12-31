// SPDX-License-Identifier: Apache-2.0
//! What the tests of `convert` share: the leaf run with its words' arguments in a start folder, an old document converted in a folder of its own with what is said of it, and a table of cases, held one after another.

use std::fs;
use std::path::Path;

use kinegraph_cli_convert::{Gave, ran};
use output::{NewFile, ProgramRefusal};
use serde_json::{Map, Value, json};

/// Returns what `convert` gives when it runs with `args`, a JSON object, started in `started`.
pub(crate) fn converted(args: &Value, started: &Path) -> Result<Gave, ProgramRefusal> {
    let args: Map<String, Value> = args.as_object().cloned().unwrap();
    let started = started.to_path_buf();
    ran(&args, &move || Some(started.clone()))
}

/// An old file, converted: the new one, and what was said of it.
pub(crate) struct New {
    /// The new file's text.
    pub(crate) text: String,
    /// The new file, read.
    pub(crate) file: Value,
    /// What the result says of it.
    pub(crate) said: NewFile,
}

impl New {
    /// Returns the changes, each as its word and the text of its pointer, after which stands `@` and the node's id where the change names one.
    pub(crate) fn changes(&self) -> Vec<(String, String)> {
        let changes = self.said.changes.iter().map(|change| {
            let node = change.node.as_ref().map(|node| format!("@{node}"));
            let (change, pointer) = (json!(change.change), json!(change.pointer));
            (text(&change), text(&pointer) + &node.unwrap_or_default())
        });
        changes.collect()
    }

    /// Returns what was left, each as what it is and the text of its pointer.
    pub(crate) fn left(&self) -> Vec<(String, String)> {
        let left = self.said.left.iter();
        let left = left.map(|left| (text(&json!(left.what)), text(&json!(left.pointer))));
        left.collect()
    }
}

/// Returns the text that `value` is, or an empty one where it is none.
fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

/// Returns what `old`, the text of an old file in the folder `at`, becomes when `convert` runs with `more`, a JSON object, beside the file and `--out`; the new file is taken away, so that another may stand there.
pub(crate) fn new_of(old: &str, at: &Path, more: &Value) -> New {
    let from = at.join("old.json");
    fs::write(&from, old).unwrap();
    let mut args = json!({"file": "old.json", "out": "out.json"});
    let more = more.as_object().cloned().unwrap();
    args.as_object_mut().unwrap().extend(more);
    let gave = converted(&args, at).unwrap_or_else(|refusal| panic!("{old}: {refusal:?}"));
    let said = gave.converted.new.unwrap();
    let name = Path::new(&said.to).file_name().unwrap();
    let to = [at.join(name), at.join("new").join(name)];
    let to = to.iter().find(|path| path.exists()).unwrap();
    let text = fs::read_to_string(to).unwrap();
    fs::remove_file(to).unwrap();
    New {
        file: serde_json::from_str(&text).unwrap(),
        text,
        said,
    }
}

/// Holds each case of `table` in the folder `at`: `within` puts its part in an old file, `convert` runs with `more`, and `part` takes what it became from the new one.
///
/// A case is a line of five cells between bars: what it is; a part of an old file, as JSON; what stands in the new file in its place, as JSON; the changes that the result says; and what it says is left. An item of the last two is its word and its place in the old file, after which stands `@` and a node's id where it names one, and a comma stands between two.
pub(crate) fn hold(
    table: &str,
    at: &Path,
    more: &Value,
    within: impl Fn(&str) -> String,
    part: impl Fn(&Value) -> Value,
) {
    let lines = table.lines().map(str::trim);
    for line in lines.filter(|line| !line.is_empty()) {
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        let [name, old, expected, changes, left] = cells[..] else {
            panic!("{line} is of {} cells", cells.len());
        };
        let new = new_of(&within(old), at, more);
        let expected: Value = serde_json::from_str(expected).unwrap();
        assert_eq!(part(&new.file), expected, "{name}");
        assert_eq!(new.changes(), said(changes), "{name}");
        assert_eq!(new.left(), said(left), "{name}");
        let counts = [new.said.changes_count, new.said.left_count];
        let held = [new.said.changes.len(), new.said.left.len()];
        assert_eq!(
            counts.map(|count| usize::try_from(count).unwrap()),
            held,
            "{name}"
        );
    }
}

/// Returns the items that a cell of a table says, each as its word and its place.
fn said(cell: &str) -> Vec<(String, String)> {
    let items = cell.split(", ").filter(|item| !item.is_empty());
    let items = items.map(|item| item.split_once(' ').unwrap_or((item, "")));
    items
        .map(|(word, at)| (word.to_owned(), at.to_owned()))
        .collect()
}

/// Returns an old document of the workflow `refunds` whose one node is `node`, which stands at `/graph/nodes/0`, with no edge.
pub(crate) fn of_node(node: &str) -> String {
    format!(
        r#"{{"agent_spec_version":4,"name":"refunds","graph":{{"nodes":[{node}],"edges":[]}}}}"#
    )
}

/// Returns a document of the workflow `refunds`, which this format has, of the nodes and the edges that `rest` states after those of a start by name, `start`, and that the check passes beside [`LOCK`].
pub(crate) fn current(nodes: &str, edges: &str) -> String {
    format!(
        r#"{{"kinegraph":1,"name":"refunds","nodes":[{{"id":"start","kind":"on_start@1"}}{nodes}],"edges":[{edges}]}}"#
    )
}

/// A lock file that holds the manifest of `shop.refund@1`, an effect whose one field takes an expression, and that of `shop.pack@1`, a mounted process that closes on `completed`, neither with an example.
pub(crate) const LOCK: &str = r#"{"lock":1,"kinds":[{"manifest":1,"kind":"shop.refund","version":"1","shape":"effect","description":"Refund an order.","config":{"type":"object","properties":{"order_id":{"type":"string","x-takes":"expression"}},"required":["order_id"],"additionalProperties":false},"ports":{"main":{"schema":{"type":"object","properties":{"refund_id":{"type":"string"}},"required":["refund_id"]}}},"failures":{"shop.busy":{"description":"The desk is closed."}}},{"manifest":1,"kind":"shop.pack","version":"1","shape":"process","description":"Pack an order.","config":{"type":"object","additionalProperties":false},"ports":{"boxed":{"cap":20,"schema":{"type":"object"}},"completed":{"closes":true,"schema":{"type":"object"}}},"runner":"temporal","timeout_seconds":60}]}"#;

/// The nodes and the edge of [`current`] after its start: a wait of a minute.
pub(crate) const WAIT: [&str; 2] = [
    r#",{"id":"pause","kind":"wait@1","with":{"duration_seconds":60}}"#,
    r#"{"from":"start","to":"pause"}"#,
];

/// The nodes and the edge of [`current`] after its start: a refund, an effect.
pub(crate) const REFUND: [&str; 2] = [
    r#",{"id":"refund","kind":"shop.refund@1","with":{"order_id":"o1"}}"#,
    r#"{"from":"start","to":"refund"}"#,
];

/// The node and the edge of [`current`] after its start: the packing of an order, a mounted process.
pub(crate) const PACK: [&str; 2] = [
    r#",{"id":"pack","kind":"shop.pack@1"}"#,
    r#"{"from":"start","to":"pack"}"#,
];

/// Writes a document of [`current`] as `refunds.workflow.json` in the folder `at`, with [`LOCK`] beside it, and returns the option that names it.
pub(crate) fn beside(at: &Path, [nodes, edges]: [&str; 2]) -> Value {
    fs::write(at.join("refunds.workflow.json"), current(nodes, edges)).unwrap();
    fs::write(at.join("kinds.lock.json"), LOCK).unwrap();
    json!({"document": "refunds.workflow.json"})
}
