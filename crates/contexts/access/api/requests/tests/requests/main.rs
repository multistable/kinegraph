// SPDX-License-Identifier: Apache-2.0
//! The judge over planted calls, one for each permission, with access's own: the order of API §3 and its laws, A1 and A2 of principals §7, and H1 and H2 of API §10; and what a call takes of a body that the judge admitted, held to its call's definition and read by its type.

extern crate access as kinegraph_access;
extern crate deployed_spaces as kinegraph_deployed_spaces;
extern crate identity_provider_keys as kinegraph_identity_provider_keys;
extern crate kinegraph_requests as requests;
extern crate principals as kinegraph_principals;

#[path = "../../../../ports/deployed-spaces/tests/deployed-spaces/answering.rs"]
mod answering;
mod bodies;
#[path = "../../../../../../formats/access/tests/access/by_name.rs"]
mod by_name;
#[cfg(test)]
mod credentials;
#[path = "../../../../domain/principals/tests/principals/jws.rs"]
mod jws;
#[path = "../../../../ports/identity-provider-keys/tests/identity-provider-keys/answering.rs"]
mod keys;
mod order;
mod permissions;
#[cfg(test)]
#[expect(
    dead_code,
    reason = "the suites judge their own planted calls over their own credentials, of `north` and of every space, answer them as their own program does, and read a reply's problem by `problem_of`"
)]
mod replied;
#[cfg(test)]
mod served;
mod spaces;
mod taken;
mod whoami;
