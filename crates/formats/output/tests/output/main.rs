// SPDX-License-Identifier: Apache-2.0
//! The published language against what it must agree with: the map of the workspace, the committed files, the pages' examples, and the faults that its schemas refuse.

extern crate graphs as kinegraph_graphs;

mod contexts;
mod files;
mod pages;
mod problems;
mod reasons;
mod refused;
mod schemas;
#[path = "../../../graphs/tests/graphs/values.rs"]
mod values;
mod whoami;
mod written;
