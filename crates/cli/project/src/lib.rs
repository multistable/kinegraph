// SPDX-License-Identifier: Apache-2.0
//! What the leaves that work on a project share (project §2, §4, §5): the project file, read strictly into the workers that it names, and a worker's program, started, timed, ended and heard.
//!
//! [`project`] reads the project file of a folder, `kinegraph.toml`, into a [`Project`], or refuses it in project §2's order: `no_file`, `read_refused` or `file_unreadable`, then `project_refused`, with the one violation that describes the file as a value.
//!
//! [`heard`] starts a worker's program with no shell, in the project's folder, with the words that its `command` gives and those that the leaf adds after them, takes what it writes on standard output as far as a bound that the leaf gives, [`OUT_BYTES`] for a lock file, and one byte more, and keeps the last lines that it writes on standard error, each cut as a line carries a text that the caller gave, beside how many it wrote. A [`Patience`] is the time that the programs which a leaf starts share, counted from the first one's start: a program that has not ended when it is up is ended outright, and has given nothing. A program that the program started itself is not reached. [`Patience::give_up`] ends the program that is running outright, as the time's end does, for a leaf that is told to end.
//!
//! [`program`] is what starts a worker's program so, for a leaf that hears it otherwise: `dev`, which starts the workers' programs to work (project §5).
//!
//! None builds a line or prints anything: the leaf says what it met.

mod file;
mod program;
mod said;

pub use file::{PROJECT_FILE, Project, Worker, project};
pub use program::{Ended, Heard, OUT_BYTES, Patience, heard, program};
pub use said::Said;
