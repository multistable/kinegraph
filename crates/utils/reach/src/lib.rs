// SPDX-License-Identifier: Apache-2.0
//! What a program is told of what it reaches, and how it tries again until it has reached it, for whoever is told so: a server, by its settings, and a worker, by its variables.
//!
//! It holds four things. The forms of a host and a port that a program is told: [`is_host`], [`is_port`] and [`is_host_and_port`], with [`HOST_AND_PORT`], the sentence of the last. What else a program is told, as a refusal says that a row takes it: [`TEXT`], [`BOOLEAN`] and [`PATH`]. The probe of a file that it is told: [`probed`], what a path names, as a start asks before it takes the path (settings §1, §4.8), over [`resolved`], which reads a relative path from the folder that the program was started in. And [`temporal`], how a program that has not reached Temporal tries again (Temporal runner §1): the waits, the limit of one try, the reading of the key, what tells a certificate that is not verified, and the words of a try that failed.
//!
//! It makes no refusal and no line of a log: it gives words that a caller puts in its own, what a host and a port, a text, a boolean and a path are, why a path is no file, and what a try met. It names no setting, no variable and no type of Temporal's library, connects to nothing, waits for nothing and logs nothing.

mod file;
mod host;
mod takes;
pub mod temporal;

pub use file::{Probed, probed, resolved};
pub use host::{HOST_AND_PORT, is_host, is_host_and_port, is_port};
pub use takes::{BOOLEAN, PATH, TEXT};
