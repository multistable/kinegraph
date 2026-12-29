// SPDX-License-Identifier: Apache-2.0
//! The tests of `kinegraph-sdk-temporal`, one file for each behaviour: what a worker is told (`told.rs`), with the forms of Temporal's address (`told_address.rs`) and the files (`told_files.rs`), each over what `given.rs` gives; and a worker that serves its queue of Temporal's development server (`served.rs`), which the files of the Temporal runner's tests start, with each test's limit, which says the step where it passed. What each part of the serving does is tested beside it, over what stands in for Temporal's library.

#[cfg(test)]
#[path = "../../../../contexts/runs/processes/runner-temporal/tests/runner-temporal/dev/process.rs"]
#[expect(
    dead_code,
    reason = "these tests find the server ready by a client of Temporal's, and wait on no connection alone"
)]
mod dev_process;
#[cfg(test)]
#[path = "../../../../contexts/runs/processes/runner-temporal/tests/runner-temporal/dev/server.rs"]
#[expect(
    dead_code,
    reason = "these tests start no server on a port of their own"
)]
mod dev_server;
#[cfg(test)]
mod given;
#[cfg(test)]
#[path = "../../../../contexts/runs/processes/runner-temporal/tests/runner-temporal/dev/limits.rs"]
mod limits;
#[cfg(test)]
mod served;
#[cfg(test)]
mod told;
#[cfg(test)]
mod told_address;
#[cfg(test)]
mod told_files;
