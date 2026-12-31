// SPDX-License-Identifier: Apache-2.0
//! The tests of `convert`, run as the program runs it in folders of their own: what each field of an old document and of an old scenario becomes, by the tables of the converting page; what is said of a file and what is left; where the new file is written, and why the leaf is refused; and, over generated files, that nothing of the old file goes unsaid and that one invocation gives one result.

#[cfg(test)]
mod aids;
#[cfg(test)]
mod fields;
#[cfg(test)]
mod generated;
#[cfg(test)]
mod judged_after;
#[cfg(test)]
mod nodes;
#[cfg(test)]
mod placing;
#[cfg(test)]
mod properties;
#[cfg(test)]
mod refusing;
#[cfg(test)]
mod said;
#[cfg(test)]
mod scenarios;
#[cfg(test)]
#[path = "../../../../utils/sqlite/tests/sqlite/files.rs"]
#[expect(
    dead_code,
    reason = "the file is shared; the tests of `convert` give no busy time, and take its folders alone"
)]
mod shared;
#[cfg(test)]
mod triggers;
#[cfg(test)]
mod values;
