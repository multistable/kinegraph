// SPDX-License-Identifier: Apache-2.0
//! The tests of `kinegraph-sdk-temporal`, one file for each behaviour: what a worker is told (`told.rs`), with the forms of Temporal's address (`told_address.rs`) and the files (`told_files.rs`), each over what `given.rs` gives.

#[cfg(test)]
mod given;
#[cfg(test)]
mod told;
#[cfg(test)]
mod told_address;
#[cfg(test)]
mod told_files;
