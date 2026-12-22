// SPDX-License-Identifier: Apache-2.0
//! The port's suite against adapters that keep to it and adapters that do not.

extern crate access as kinegraph_access;

mod answering;
#[path = "../../../../../../formats/access/tests/access/by_name.rs"]
mod by_name;
mod suite;
