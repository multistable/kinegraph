// SPDX-License-Identifier: Apache-2.0
//! The leaf `dev [<folder>]`, which serves a project on this machine while its author works on it (project §5).
//!
//! The program takes the one folder that `dev` is given, by [`folder`], and a folder that it cannot take refuses `dev` before its settings are judged; then it reads `dev`'s settings, as `serve` reads its own but that `production` is refused and that, where no setting names the store's file, it lies in the project's folder; then [`read`] reads the folder before anything is made: the project file, and whether it holds a document. [`watched`] makes the watcher of the folder before the store, so that a watcher that cannot be made leaves nothing behind; then the program makes the store and listens, as `serve` does, and hands [`served`] its server, through [`Server`], and where its events go, through [`Tell`]; `dev`'s log is said through the facade `log`, each error that the system gave by its kind alone (security §4), the watcher's by [`kind`], and a watcher that cannot be made by [`unwatched`].
//!
//! [`served`] brings the server to what the folder states: it makes the lock file, as `kinds lock` does, checks the documents, as `check` does, deploys them to the space `dev`, pruned, with no evidence and no credential, and starts the workers' programs, each in a group of its own, told the server, the space and the variables that the program gives in [`Developing`], by which it serves the runner that the server serves; then it writes `ready`, with its `url` and its `start`. After that it answers each change under the folder with the four, or with the check and the deployment alone, and passes on what the programs write as `said`, until it is told to end, the folder is no longer there, or its server ends by itself. It gives back how it [`Ended`]: the program writes the line of a refusal by which it did not begin, or its `end`, or says on standard error a fault that no reason names, such as a server that ended with no word of how ([`ServerEnded`]).
//!
//! Nothing here builds a line of its own or prints anything: `dev`'s events go through [`Tell`], and what it met to the program.

mod described;
mod events;
#[cfg(test)]
#[path = "../tests/dev/folders.rs"]
mod folders;
mod lines;
mod pass;
mod programs;
mod read;
mod ready;
mod record;
mod served;
mod watched;

pub use described::{PATH, described, form};
pub use read::{Read, folder, read};
pub use served::{Developing, Ended, Refusal, Server, ServerEnded, Tell, served};
pub use watched::{Watched, kind, unwatched, watched};
