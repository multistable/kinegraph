// SPDX-License-Identifier: Apache-2.0
//! What the checks share: the canonical form of a JSON text, as text.

use kinegraph_canonical::canonical;
use serde_json::Value;

/// Returns the canonical form of the value that `text` holds, read by `serde_json`.
pub(crate) fn written(text: &str) -> String {
    let value: Value = serde_json::from_str(text).unwrap();
    String::from_utf8(canonical(&value).unwrap()).unwrap()
}
