// SPDX-License-Identifier: Apache-2.0
//! What `whoami` answers each kind of principal (principals §3, API §7.4).

extern crate access as kinegraph_access;

mod answers;
#[path = "../../../../../../formats/access/tests/access/by_name.rs"]
mod by_name;
