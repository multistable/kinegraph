// SPDX-License-Identifier: Apache-2.0
//! What the published language of graphs writes, the digest and the names that it reads back, and the error types that the engine makes.

mod digests;
mod errors;
mod read;
#[path = "../../../access/tests/access/tables.rs"]
mod tables;
mod values;
mod written;
