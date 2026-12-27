// SPDX-License-Identifier: Apache-2.0
//! The tests of what the leaves that work on a project share: the project file read, and a worker's program heard, each over a folder of its own test, with `/bin/sh` standing in for a worker's program.

#[cfg(test)]
mod hearing;
#[cfg(test)]
mod reading;
#[cfg(test)]
#[path = "../../../../utils/sqlite/tests/sqlite/files.rs"]
#[expect(
    dead_code,
    reason = "the file is shared; these tests give no busy time, and take its folders alone"
)]
mod shared;
#[cfg(test)]
mod timing;
