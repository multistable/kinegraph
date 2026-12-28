// SPDX-License-Identifier: Apache-2.0
//! The tests of `dev` through what its crate exports: what it reads of its folder before it makes anything, the word of the kind of the watcher's error, and what a start that cannot watch says.

#[cfg(test)]
mod folders;
#[cfg(test)]
mod reading;
#[cfg(test)]
mod watching;
