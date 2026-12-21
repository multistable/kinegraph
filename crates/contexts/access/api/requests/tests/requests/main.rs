// SPDX-License-Identifier: Apache-2.0
//! The judge over planted calls, one for each permission, with access's own: the order of API §3 and its laws, A1 and A2 of principals §7, and H1 and H2 of API §10.

extern crate access as kinegraph_access;
extern crate deployed_spaces as kinegraph_deployed_spaces;

#[path = "../../../../ports/deployed-spaces/tests/deployed-spaces/answering.rs"]
mod answering;
mod bodies;
#[path = "../../../../../../formats/access/tests/access/by_name.rs"]
mod by_name;
mod credentials;
mod order;
mod permissions;
mod served;
mod spaces;
mod whoami;
