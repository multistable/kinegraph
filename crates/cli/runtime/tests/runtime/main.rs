// SPDX-License-Identifier: Apache-2.0
//! The tests of the runtime: the reader of an invocation's words, what the tree answers itself, what `describe` answers for a name of each kind, what a leaf that ran says, and one that works on a project, and one that asks a server, the next action that serves a project's folder with `dev`, the reader of a file that the caller names, and the one writer of the line and of events, over a tree planted for them and on the streams of `streams`.

#[cfg(test)]
mod answering;
#[cfg(test)]
mod fitted;
#[cfg(test)]
mod given;
#[cfg(test)]
mod naming;
#[cfg(test)]
mod passed;
#[cfg(test)]
mod planted;
#[cfg(test)]
mod ran;
#[cfg(test)]
mod reading;
#[cfg(test)]
mod refusing;
#[cfg(test)]
mod serving;
#[cfg(test)]
mod streams;
#[cfg(test)]
mod writing;
