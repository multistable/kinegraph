// SPDX-License-Identifier: Apache-2.0
//! What the leaves' tests share beside their server, `answering.rs`: a leaf's description with a time of the test's own, and what the program hands a leaf.

use std::collections::HashMap;
use std::ffi::OsString;
use std::num::NonZeroU32;

use cli_client::{Asking, Client, Files, Options, Variables};
use kinegraph_cli_runs::Leaf;
use output::{Lasting, Leaf as Fields, LeafDescription};
use serde_json::{Map, Value};

/// Returns the line, as JSON, that the program makes of `leaf`, described by `description`, run with `args`, with no variable and no standard input.
pub(crate) fn line_of(leaf: Leaf, description: &LeafDescription, args: &Value) -> Value {
    let variables = HashMap::new();
    let args = args.as_object().unwrap();
    let asking = Asking {
        judged: Variables::judged(&variables, |member| args.contains_key(member)).unwrap(),
        variables: &variables,
        files: Files {
            folder: &|| None,
            input: None,
        },
    };
    let line = cli_client::line(&leaf, description, args, asking).unwrap();
    serde_json::from_str(&line.text().unwrap()).unwrap()
}

/// Returns the client that the program makes for a leaf told `server`, about the space `shop`.
pub(crate) fn client(server: &str) -> Client {
    let variables: HashMap<OsString, OsString> = HashMap::new();
    let mut options = Options::default();
    options.take("server", server).unwrap().unwrap();
    options.take("space", "shop").unwrap().unwrap();
    let judged = Variables::judged(&variables, |_| true).unwrap();
    Client::told(judged, options, &variables).unwrap()
}

/// Returns `value`, a JSON object, as the members of one.
pub(crate) fn members(value: &Value) -> Map<String, Value> {
    value.as_object().unwrap().clone()
}

/// Returns `leaf`'s description, with its time `seconds` in place of the time that it states.
pub(crate) fn timed(leaf: Leaf, seconds: NonZeroU32) -> LeafDescription {
    let mut fields: Fields = leaf.description().unwrap().leaf().clone();
    if let Lasting::Finishes {
        result: _,
        timeout_seconds,
    } = &mut fields.lasting
    {
        *timeout_seconds = seconds;
    }
    LeafDescription::new(fields).unwrap()
}
