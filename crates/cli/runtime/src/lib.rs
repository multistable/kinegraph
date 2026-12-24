// SPDX-License-Identifier: Apache-2.0
//! The [`Tree`] of a build's leaves, the reader of an invocation's words against it, [`read`], and the writer of a line with its exit class, [`print()`] (command line §1, §5).
//!
//! [`read`] reads the words after the program's name against the tree, as command line §5 says, and gives what they ask for, an [`Invocation`], or why they are refused, a [`Misread`]. It refuses in the page's order: `invalid_word`, then `unknown_leaf`, then `unknown_option`. It reads no variable, so `invalid_variable`, which the page judges next, is the caller's to judge before it answers `--help`; and `invalid_argument`, which the page judges after `--help`, is held until the caller asks for it: in [`Asked::Run`], for a leaf's arguments, or as [`Asked::Refused`], for a switch given a value where no leaf is named. The arguments of [`Asked::Run`] hold each value whole, as the leaf runs with it. A refusal's next actions are made from the tree alone, never from a word as the caller wrote it (command line §10), and a text that the caller gave is carried no longer than its first 128 characters.
//!
//! [`print()`] writes a line on the stream that it is handed, with its one line feed, and gives the exit class that the program ends with: the line's, even where the system refuses the write (command line §4). It writes to no stream of its own: the stream is the caller's.
//!
//! # Examples
//!
//! ```
//! use std::collections::BTreeSet;
//! use std::ffi::OsString;
//!
//! use kinegraph_cli_runtime::{Asked, Tree, read};
//! use output::{Asks, Effect, EventName, Lasting, Leaf, LeafDescription};
//!
//! let serve = LeafDescription::new(Leaf {
//!     path: "serve".to_owned(),
//!     description: "Start a server.".to_owned(),
//!     template: "kinegraph serve [--listen <address>]".to_owned(),
//!     parameters: serde_json::from_str(r#"{"type":"object","properties":{"listen":{"type":"string"}}}"#)?,
//!     examples: vec!["kinegraph serve".to_owned()],
//!     effect: Effect::Write,
//!     untrusted: false,
//!     asks: Asks::NoServer,
//!     lasting: Lasting::Stays { events: BTreeSet::from([EventName::Ready, EventName::End]) },
//!     errors: Vec::new(),
//! })?;
//! let tree = Tree::new(vec![serve]);
//!
//! let words: Vec<OsString> = ["serve", "--listen=[::1]:5463"].map(OsString::from).into();
//! let invocation = read(&tree, &words).map_err(|misread| misread.command().to_owned())?;
//! let Asked::Run { leaf, args } = invocation.asked() else { return Err("serve runs".into()) };
//! assert_eq!(leaf.leaf().path, "serve");
//! assert_eq!(args.as_ref().ok(), serde_json::json!({"listen": "[::1]:5463"}).as_object());
//!
//! let refused = read(&tree, &["serv".into()]).err().ok_or("serv names no leaf")?;
//! assert_eq!(refused.refusal().reason().name(), "unknown_leaf");
//! assert_eq!(refused.next_actions()[0].command, "kinegraph describe serve");
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

mod cut;
mod misread;
mod nearest;
mod parameters;
mod tree;
mod words;
mod write;

pub use misread::Misread;
pub use tree::Tree;
pub use words::{Asked, Invocation, PROGRAM, read};
pub use write::{Printed, print};
