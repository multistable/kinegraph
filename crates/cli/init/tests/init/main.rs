// SPDX-License-Identifier: Apache-2.0
//! The tests of `init`, run as the program runs it in folders of their own: what it writes in each language and the names that it gives, and why it is refused, with what is left on the disk after each refusal.

#[cfg(test)]
mod aids;
#[cfg(test)]
mod refusing;
#[cfg(test)]
#[path = "../../../../utils/sqlite/tests/sqlite/files.rs"]
#[expect(
    dead_code,
    reason = "the file is shared; the tests of `init` give no busy time, and take its folders alone"
)]
mod shared;
#[cfg(test)]
mod writing;
