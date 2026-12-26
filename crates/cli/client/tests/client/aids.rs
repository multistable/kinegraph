// SPDX-License-Identifier: Apache-2.0
//! What the client's tests share: the library's test server, `desk.rs`, its replies and what its tests share beside it, `given.rs`, the variables that a test gives among them, read here by their paths, so that there is one of each; and the client that a leaf is told by its options.

#[expect(
    dead_code,
    unused_imports,
    reason = "the test server serves the library's tests too, which read what these do not"
)]
#[path = "../../../../sdk/sdk/tests/sdk/aids/desk.rs"]
pub(crate) mod desk;
#[expect(
    dead_code,
    reason = "what the library's tests share serves them too, which read what these do not"
)]
#[path = "../../../../sdk/sdk/tests/sdk/aids/given.rs"]
pub(crate) mod given;
#[expect(
    dead_code,
    reason = "the replies of the test server serve the library's tests too, which read what these do not"
)]
#[path = "../../../../sdk/sdk/tests/sdk/aids/replies.rs"]
mod replies;

use std::collections::HashMap;
use std::ffi::OsString;

use kinegraph_cli_client::{Client, Options, Variables};

pub(crate) use given::told;

/// Returns the client that a leaf is told by `--server` and `--space`, with no variable but `variables`.
pub(crate) fn client(server: &str, space: &str, variables: &HashMap<OsString, OsString>) -> Client {
    let mut options = Options::default();
    options.take("server", server).unwrap().unwrap();
    options.take("space", space).unwrap().unwrap();
    let judged = Variables::judged(variables, |member| member == "server" || member == "space");
    Client::told(judged.unwrap(), options, variables).unwrap()
}
